import '@xterm/xterm/css/xterm.css';

import { FitAddon } from '@xterm/addon-fit';
import { SearchAddon } from '@xterm/addon-search';
import { Terminal } from '@xterm/xterm';

import { type IpcErrorShape, Stream, type StreamRequest, toIpcError } from '$lib/ipc';

import { preferences } from './settings.svelte';
import { css, terminalTheme } from './terminal-session.svelte';

export type RunState = 'running' | 'done' | 'failed' | 'cancelled';

let count = 0;

/** A command with its output. It starts at once, also when nobody looks at it. */
export class Run {
  readonly key = (count += 1);
  readonly started = Date.now();
  state = $state<RunState>('running');
  ended = $state<number>();
  exit = $state<number | null>(null);
  error = $state.raw<IpcErrorShape>();
  /** Fulfilled when the command is over; the state says how. */
  readonly over: Promise<void>;

  readonly term: Terminal;
  readonly search = new SearchAddon();
  readonly #fit = new FitAddon();
  readonly #screen = document.createElement('div');
  #stream: Stream | undefined;
  #cancelled = false;
  #finish: () => void = () => undefined;

  constructor(
    readonly server: string,
    readonly title: string,
    request: StreamRequest,
  ) {
    this.over = new Promise((resolve) => (this.#finish = resolve));
    this.#screen.className = 'terminal-screen';
    this.term = new Terminal({
      allowProposedApi: true,
      // Without a terminal on the server, lines end with a line feed only.
      convertEol: true,
      fontFamily: `"${preferences.current?.terminal_font ?? 'JetBrains Mono'}", ${css('--font-mono')}`,
      fontSize: preferences.current?.terminal_font_size ?? 13,
      scrollback: preferences.current?.scrollback ?? 10_000,
      theme: terminalTheme(),
    });
    this.term.loadAddon(this.#fit);
    this.term.loadAddon(this.search);
    this.term.onData((text) => this.#stream?.write(text));
    this.term.onResize(({ cols, rows }) => this.#stream?.resize(cols, rows));
    void this.#start(request);
  }

  async #start(request: StreamRequest): Promise<void> {
    try {
      this.#stream = await Stream.open(
        this.server,
        { columns: this.term.cols, rows: this.term.rows, ...request },
        (bytes) => this.term.write(bytes, () => this.#stream?.shown(bytes.length)),
        (end) => this.#end(end.exit, end.error ?? undefined, end.signal),
      );
      if (this.#cancelled) this.#stream.close();
    } catch (thrown) {
      this.#end(null, toIpcError(thrown), null);
    }
  }

  #end(exit: number | null, error: IpcErrorShape | undefined, signal: string | null): void {
    this.exit = exit;
    this.error = error;
    this.ended = Date.now();
    if (this.#cancelled || error?.code === 'cancelled') this.state = 'cancelled';
    else this.state = exit === 0 ? 'done' : 'failed';
    const said = {
      running: '',
      done: 'Finished.',
      cancelled: 'Cancelled.',
      failed: error?.message ?? `Ended with status ${String(exit ?? signal ?? 'unknown')}.`,
    }[this.state];
    const color = this.state === 'done' ? 32 : 31;
    this.term.write(`\r\n\x1b[0m\x1b[${color}m${said}\x1b[0m\x1b[?25l`);
    this.#finish();
  }

  /** Shows the output inside `host`. Returns the function that takes it away again. */
  show(host: HTMLElement): () => void {
    host.append(this.#screen);
    const fit = () => {
      if (this.#screen.clientWidth > 0 && this.#screen.clientHeight > 0) this.#fit.fit();
    };
    if (this.term.element) fit();
    // The size of a character is measured once, so the font has to be there.
    else
      void document.fonts
        .load(`13px ${css('--font-mono')}`)
        .catch(() => undefined)
        .then(() => {
          if (!this.#screen.isConnected || this.term.element) return;
          this.term.open(this.#screen);
          fit();
        });
    const observer = new ResizeObserver(fit);
    observer.observe(host);
    return () => {
      observer.disconnect();
      this.#screen.remove();
    };
  }

  cancel(): void {
    if (this.state !== 'running') return;
    this.#cancelled = true;
    this.#stream?.close();
  }

  forget(): void {
    this.cancel();
    this.term.dispose();
    this.#screen.remove();
  }
}
