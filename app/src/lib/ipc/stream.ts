import { Channel } from '@tauri-apps/api/core';

import { call } from './call';
import type { IpcErrorShape } from './errors';

/** How a stream ended; see `core/stream.rs`. */
export interface StreamEnd {
  exit: number | null;
  signal: string | null;
  error: IpcErrorShape | null;
}

export interface StreamRequest {
  kind: string;
  columns?: number;
  rows?: number;
  [field: string]: unknown;
}

/** The place of a server for terminals of this computer; see `core/local.rs`. */
export const HERE = 'here';

/** Confirming every batch would double the messages; the core waits only after megabytes. */
const CONFIRM_AFTER = 256 * 1024;

/** A running terminal (or another program that talks both ways) on a server. */
export class Stream {
  #waiting = '';
  #sending = false;
  #shown = 0;

  private constructor(readonly id: number) {}

  static async open(
    server: string,
    request: StreamRequest,
    onoutput: (bytes: Uint8Array) => void,
    onend: (end: StreamEnd) => void,
  ): Promise<Stream> {
    const channel = new Channel<ArrayBuffer | StreamEnd>();
    channel.onmessage = (message) => {
      if (message instanceof ArrayBuffer) onoutput(new Uint8Array(message));
      else onend(message);
    };
    return new Stream(await call<number>('stream_open', { server, request, channel }));
  }

  /** Types. One message at a time, so that nothing overtakes; what is typed meanwhile waits. */
  write(text: string): void {
    this.#waiting += text;
    if (!this.#sending) void this.#send();
  }

  async #send(): Promise<void> {
    this.#sending = true;
    try {
      while (this.#waiting) {
        const text = this.#waiting;
        this.#waiting = '';
        await call('stream_input', { id: this.id, text });
      }
    } catch {
      // Refused while the app is locked; what was typed must not run later.
      this.#waiting = '';
    } finally {
      this.#sending = false;
    }
  }

  resize(columns: number, rows: number): void {
    void call('stream_resize', { id: this.id, columns, rows });
  }

  shown(bytes: number): void {
    this.#shown += bytes;
    if (this.#shown < CONFIRM_AFTER) return;
    void call('stream_shown', { id: this.id, bytes: this.#shown });
    this.#shown = 0;
  }

  close(): void {
    void call('stream_close', { id: this.id });
  }
}
