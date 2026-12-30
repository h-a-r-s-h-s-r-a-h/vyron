import {
  type IpcErrorShape,
  pickSavePath,
  serverCall,
  Stream,
  type StreamRequest,
  toIpcError,
} from '$lib/ipc';
import { LineReader, type LogLine } from '$lib/log-lines';
import { toasts } from '$lib/design';

import { layout } from './layout.svelte';
import { report } from './servers.svelte';

/** Lines a view keeps; older ones make room. */
export const KEEP_LINES = 5000;

export interface LogSource {
  server: string;
  title: string;
  /** The stream without the options below. */
  request: StreamRequest;
  /** Options this source knows. */
  times?: boolean;
  timestamps?: boolean;
  /** The same can be read as root. */
  sudo?: boolean;
  /** Writes the whole log to a file of this computer. */
  save?: { area: string; request: { do: string; [field: string]: unknown } };
}

let count = 0;

/** One followed log. */
export class Log {
  readonly key = (count += 1);
  lines = $state.raw<LogLine[]>([]);
  state = $state<'following' | 'ended'>('following');
  error = $state.raw<IpcErrorShape>();
  paused = $state(false);
  /** Lines that arrived while it was paused. */
  held = $state(0);
  /** Lines that were dropped to make room. */
  dropped = $state(0);
  tail = $state(500);
  since = $state('');
  until = $state('');
  timestamps = $state(false);
  root = $state(false);

  #stream: Stream | undefined;
  #turn = 0;
  #waiting: LogLine[] = [];
  #frame: number | undefined;

  constructor(readonly source: LogSource) {
    this.root = source.request['root'] === true;
    void this.follow();
  }

  /** Starts again from the options. */
  async follow(): Promise<void> {
    this.#stream?.close();
    this.#stream = undefined;
    this.#turn += 1;
    const turn = this.#turn;
    this.lines = [];
    this.#waiting = [];
    this.held = this.dropped = 0;
    this.paused = false;
    this.error = undefined;
    this.state = 'following';
    const reader = new LineReader();
    const over = (error?: IpcErrorShape) => {
      if (turn !== this.#turn) return;
      this.#add(reader.end());
      this.error = error;
      this.state = 'ended';
    };
    try {
      const stream = await Stream.open(
        this.source.server,
        {
          ...this.source.request,
          tail: this.tail,
          follow: !this.until,
          ...(this.since ? { since: this.since } : {}),
          ...(this.until ? { until: this.until } : {}),
          ...(this.root ? { root: true } : {}),
          ...(this.timestamps ? { timestamps: true } : {}),
        },
        (bytes) => {
          this.#stream?.shown(bytes.length);
          if (turn === this.#turn) this.#add(reader.read(bytes));
        },
        (end) => over(end.error ?? undefined),
      );
      if (turn === this.#turn) this.#stream = stream;
      else stream.close();
    } catch (thrown) {
      over(toIpcError(thrown));
    }
  }

  /** This user may not read it, or sees only a part. */
  get refused(): boolean {
    if (!this.source.sudo || this.root) return false;
    return this.lines
      .slice(0, 20)
      .some(({ text }) =>
        /permission denied|not seeing messages from other users|insufficient permissions/i.test(
          text,
        ),
      );
  }

  useSudo(): void {
    this.root = true;
    void this.follow();
  }

  #add(lines: LogLine[]): void {
    if (!lines.length) return;
    this.#waiting.push(...lines);
    if (this.#waiting.length > KEEP_LINES) {
      this.dropped += this.#waiting.length - KEEP_LINES;
      this.#waiting = this.#waiting.slice(-KEEP_LINES);
    }
    if (this.paused) this.held = this.#waiting.length;
    // At most ten times a second, however fast the log grows; timers also run in the background.
    else this.#frame ??= window.setTimeout(() => this.#show(), 100);
  }

  #show(): void {
    this.#frame = undefined;
    if (this.paused) {
      this.held = this.#waiting.length;
      return;
    }
    const all = [...this.lines, ...this.#waiting];
    this.#waiting = [];
    this.held = 0;
    this.dropped += Math.max(0, all.length - KEEP_LINES);
    this.lines = all.slice(-KEEP_LINES);
  }

  pause(on: boolean): void {
    this.paused = on;
    if (!on) this.#show();
  }

  clear(): void {
    this.lines = [];
    this.#waiting = [];
    this.held = this.dropped = 0;
  }

  stop(): void {
    this.#turn += 1;
    this.#stream?.close();
    clearTimeout(this.#frame);
  }

  async save(): Promise<void> {
    const { source, root } = this;
    const { save, server, title } = source;
    if (!save) return;
    const name = `${title.replace(/[^\w.-]+/g, '-')}.log`;
    try {
      const to = await pickSavePath('Save the whole log', name);
      if (!to) return;
      await serverCall(server, save.area, {
        ...save.request,
        ...(save.area === 'logs' ? { log: { ...source.request, root } } : {}),
        to,
      });
      toasts.ok('The log was saved.');
    } catch (thrown) {
      report(thrown);
    }
  }
}

/** The logs in the dock. */
class Logs {
  list = $state.raw<Log[]>([]);
  #current = $state<number>();
  readonly current = $derived(this.list.find((log) => log.key === this.#current) ?? this.list[0]);

  /** Follows a log, or shows it when it is already open. */
  open(source: LogSource): Log {
    layout.openDock('logs');
    const same = this.list.find(
      (log) =>
        log.source.server === source.server &&
        JSON.stringify(log.source.request) === JSON.stringify(source.request),
    );
    if (same) {
      this.#current = same.key;
      if (same.state === 'ended') void same.follow();
      return same;
    }
    const log = new Log(source);
    this.list = [...this.list, log];
    this.#current = log.key;
    return log;
  }

  /** Follows files. Several of them are mixed, each part with its name. */
  file(server: string, paths: string[], title = paths[0] ?? '', root = false): void {
    this.#open(server, title, { what: 'file', paths, ...(root ? { root } : {}) });
  }

  journal(
    server: string,
    title: string,
    choice: { unit?: string; level?: string; boot?: boolean } = {},
    root = false,
  ): void {
    this.#open(server, title, { what: 'journal', ...choice, ...(root ? { root } : {}) }, true);
  }

  kernel = (server: string) => this.#open(server, 'Kernel', { what: 'kernel' }, true);

  /** A program of Supervisor. */
  program = (server: string, name: string, root: boolean) =>
    this.#open(server, name, { what: 'supervisor', name, ...(root ? { root } : {}) });

  /** Looks through a file and its older versions. */
  older(server: string, path: string, words: string, root = false): void {
    this.open({
      server,
      title: `“${words}” in ${path.split('/').pop() ?? path}`,
      request: { kind: 'log', what: 'search', path, words, ...(root ? { root } : {}) },
      sudo: true,
    });
  }

  #open(server: string, title: string, what: Record<string, unknown>, times = false): void {
    this.open({
      server,
      title,
      request: { kind: 'log', ...what },
      sudo: true,
      times,
      save: { area: 'logs', request: { do: 'save' } },
    });
  }

  show(log: Log): void {
    this.#current = log.key;
  }

  close(log: Log): void {
    log.stop();
    this.list = this.list.filter((entry) => entry !== log);
  }
}

export const logs = new Logs();
