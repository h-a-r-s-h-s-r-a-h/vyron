import '@xterm/xterm/css/xterm.css';

import { FitAddon } from '@xterm/addon-fit';
import { SearchAddon } from '@xterm/addon-search';
import { Unicode11Addon } from '@xterm/addon-unicode11';
import { WebLinksAddon } from '@xterm/addon-web-links';
import { WebglAddon } from '@xterm/addon-webgl';
import { type ITheme, Terminal } from '@xterm/xterm';

import { isMac } from '$lib/design';
import { HERE, openLink, Stream, type StreamEnd, toIpcError } from '$lib/ipc';

import { servers } from './servers.svelte';
import { preferences } from './settings.svelte';

/** What to open: the request of the core without the size. */
export interface TerminalRequest {
  kind: string;
  folder?: string;
  [field: string]: unknown;
}

/** What the owner of a terminal is told. */
export interface TerminalEvents {
  /** Typed text; returns true when it was handled elsewhere (typing into several terminals). */
  input: (text: string) => boolean;
  output: () => void;
  bell: () => void;
  /** The shell ended by itself. */
  ended: () => void;
  key: (event: KeyboardEvent) => boolean;
}

/** A shell that ends sooner than this with an error keeps its message on the screen. */
const TOO_SHORT_MS = 3000;
const CONNECT_LIMIT_MS = 60_000;

export const css = (name: string) =>
  getComputedStyle(document.documentElement).getPropertyValue(name).trim();

export function terminalTheme(): ITheme {
  const [black, red, green, yellow, blue, magenta, cyan, white] = [
    'black',
    'red',
    'green',
    'yellow',
    'blue',
    'magenta',
    'cyan',
    'white',
  ].map((name) => [css(`--ansi-${name}`), css(`--ansi-bright-${name}`)]) as [string, string][];
  const pair = (name: string, colors: [string, string] | undefined) => ({
    [name]: colors?.[0],
    [`bright${name.charAt(0).toUpperCase()}${name.slice(1)}`]: colors?.[1],
  });
  return {
    background: css('--bg-0'),
    foreground: css('--text-0'),
    cursor: css('--focus'),
    cursorAccent: css('--bg-0'),
    selectionBackground: css('--line-strong'),
    ...pair('black', black),
    ...pair('red', red),
    ...pair('green', green),
    ...pair('yellow', yellow),
    ...pair('blue', blue),
    ...pair('magenta', magenta),
    ...pair('cyan', cyan),
    ...pair('white', white),
  };
}

let count = 0;

/**
 * One terminal. The screen lives here and not in a component, so it survives when views change,
 * the dock is folded, or the app is locked.
 */
export class TerminalSession {
  readonly key = (count += 1);
  /** Given by the user. */
  name = $state('');
  /** Set by the program that runs. */
  title = $state('');
  state = $state<'opening' | 'open' | 'ended'>('opening');
  unseen = $state(false);
  rang = $state(false);
  /** Takes part in typing into several terminals. */
  joined = $state(false);
  folder: string | undefined;

  readonly term: Terminal;
  readonly search = new SearchAddon();
  readonly #fit = new FitAddon();
  readonly #screen = document.createElement('div');
  #webgl: WebglAddon | undefined;
  #stream: Stream | undefined;
  /** Typed while the shell was opening. */
  #early = '';
  #started = 0;
  #closed = false;

  constructor(
    readonly server: string,
    readonly request: TerminalRequest,
    readonly events: TerminalEvents,
  ) {
    this.folder = request.folder;
    this.#screen.className = 'terminal-screen';
    this.term = new Terminal({
      allowProposedApi: true,
      cursorBlink: true,
      macOptionIsMeta: true,
      theme: terminalTheme(),
    });
    this.applyPreferences(0);
    this.term.loadAddon(this.#fit);
    this.term.loadAddon(this.search);
    this.term.loadAddon(new Unicode11Addon());
    this.term.unicode.activeVersion = '11';
    this.term.loadAddon(
      new WebLinksAddon((event, address) => {
        // A plain click selects text; opening a page has to be meant.
        if (isMac() ? event.metaKey : event.ctrlKey) void openLink(address);
      }),
    );
    this.term.onData((text) => {
      if (!this.events.input(text)) this.type(text);
    });
    this.term.onBinary((text) => this.type(text));
    this.term.onResize(({ cols, rows }) => this.#stream?.resize(cols, rows));
    this.term.onTitleChange((title) => (this.title = title));
    this.term.onBell(() => this.events.bell());
    this.term.attachCustomKeyEventHandler((event) => this.events.key(event));
    // The folder, as reported by bash (633) and other shells (7).
    this.term.parser.registerOscHandler(633, (text) => {
      if (text.startsWith('P;Cwd=')) this.folder = text.slice(6);
      return true;
    });
    this.term.parser.registerOscHandler(7, (text) => {
      const path = /^file:\/\/[^/]*(\/.*)$/.exec(text)?.[1];
      try {
        if (path) this.folder = decodeURIComponent(path);
      } catch {
        // Not a valid address; the last known folder stays.
      }
      return true;
    });
  }

  /** `zoom` is added to the font size of the settings. */
  applyPreferences(zoom: number): void {
    const settings = preferences.current;
    const font = settings?.terminal_font ?? 'JetBrains Mono';
    this.term.options.fontFamily = `"${font}", ${css('--font-mono')}`;
    this.term.options.fontSize = Math.max(6, (settings?.terminal_font_size ?? 13) + zoom);
    this.term.options.scrollback = settings?.scrollback ?? 10_000;
    this.fit();
  }

  /** Shows the terminal inside `host`. Returns the function that takes it away again. */
  show(host: HTMLElement): () => void {
    host.append(this.#screen);
    void this.#start();
    const observer = new ResizeObserver(() => this.fit());
    observer.observe(host);
    return () => {
      observer.disconnect();
      // Browsers allow only a few of these at a time.
      this.#webgl?.dispose();
      this.#webgl = undefined;
      this.#screen.remove();
    };
  }

  async #start(): Promise<void> {
    if (!this.term.element) {
      // The size of a character is measured once, so the font has to be there.
      await document.fonts.load(`13px ${css('--font-mono')}`).catch(() => undefined);
      if (!this.#screen.isConnected || this.term.element) return;
      this.term.open(this.#screen);
      this.term.focus();
      this.fit();
      void this.#open();
    }
    this.#accelerate();
    this.fit();
  }

  #accelerate(): void {
    if (this.#webgl) return;
    try {
      const webgl = new WebglAddon();
      webgl.onContextLoss(() => {
        webgl.dispose();
        this.#webgl = undefined;
      });
      this.term.loadAddon(webgl);
      this.#webgl = webgl;
    } catch {
      // Without a graphics driver the normal drawing is used.
    }
  }

  fit(): void {
    if (this.#screen.clientWidth > 0 && this.#screen.clientHeight > 0) this.#fit.fit();
  }

  async #open(): Promise<void> {
    this.state = 'opening';
    this.#started = Date.now();
    try {
      if (this.server !== HERE && servers.status(this.server).state !== 'connected')
        await this.#connect();
      // Output is read a moment after it arrives, and it may still name the folder.
      await new Promise<void>((resolve) => this.term.write('', resolve));
      const stream = await Stream.open(
        this.server,
        {
          ...this.request,
          ...(this.folder === undefined ? {} : { folder: this.folder }),
          columns: this.term.cols,
          rows: this.term.rows,
        },
        (bytes) => {
          this.term.write(bytes, () => this.#stream?.shown(bytes.length));
          this.events.output();
        },
        (end) => this.#ended(end),
      );
      if (this.#closed) {
        stream.close();
        return;
      }
      this.#stream = stream;
      this.state = 'open';
      // The size may have changed while it opened.
      stream.resize(this.term.cols, this.term.rows);
      if (this.#early) stream.write(this.#early);
      this.#early = '';
    } catch (thrown) {
      const { message, hint } = toIpcError(thrown);
      this.#stop([message, hint].filter(Boolean).join(' '));
    }
  }

  async #connect(): Promise<void> {
    this.#note('Connecting…');
    await servers.connect(this.server);
    const until = Date.now() + CONNECT_LIMIT_MS;
    for (;;) {
      const { state, error } = servers.status(this.server);
      if (state === 'connected') return;
      if (state === 'failed' || state === 'disconnected' || Date.now() > until || this.#closed)
        throw error ?? { code: 'disconnected', message: 'The server is not connected.' };
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
  }

  #note(text: string): void {
    this.term.write(`\r\n\x1b[0m\x1b[90m${text}\x1b[0m\r\n`);
  }

  #stop(message: string): void {
    this.#stream = undefined;
    this.#early = '';
    this.state = 'ended';
    // Leaves a full-screen program and its mouse reports, which nobody ends now.
    this.term.write('\x1b[?1049l\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1006l\x1b[?2004l\x1b[?25h');
    this.#note(`${message} Press Enter to open it again.`);
  }

  #ended(end: StreamEnd): void {
    if (this.#closed) return;
    if (end.error?.code === 'disconnected') this.#stop('Disconnected.');
    else if (end.error) this.#stop(end.error.message);
    else if (end.exit !== 0 && Date.now() - this.#started < TOO_SHORT_MS)
      this.#stop(`Ended with status ${end.exit ?? end.signal ?? 'unknown'}.`);
    else this.events.ended();
  }

  /** Sends text as if it were typed. */
  type(text: string): void {
    if (this.state === 'open') this.#stream?.write(text);
    else if (this.state === 'opening') this.#early += text;
    else if (this.state === 'ended' && text.includes('\r')) void this.#open();
  }

  /** Pastes; the shell is told that it is a paste when it wants to know. */
  paste(text: string): void {
    this.term.paste(text);
  }

  /** The number of the running stream, for requests about it. */
  get streamId(): number | undefined {
    return this.#stream?.id;
  }

  get fullScreen(): boolean {
    return this.term.buffer.active.type === 'alternate';
  }

  close(): void {
    this.#closed = true;
    this.#stream?.close();
    this.term.dispose();
    this.#screen.remove();
  }
}
