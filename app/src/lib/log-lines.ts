// Turning a stream of text into the lines of a log.
import { plainText } from './ansi';

export type Level = 'error' | 'warn' | 'debug';

export interface LogLine {
  key: number;
  text: string;
  level: Level | undefined;
}

/** Longer lines are cut on screen; saving the log keeps them whole. */
const MAX_LENGTH = 4000;

const ERROR = /\b(error|err|fatal|critical|crit|alert|emerg|panic|exception|traceback)\b/i;
const WARN = /\b(warn|warning)\b/i;
const DEBUG = /\b(debug|trace|verbose)\b/i;

/** Only the beginning counts: a later “error” is more often part of a sentence or an address. */
export function levelOf(text: string): Level | undefined {
  const start = text.slice(0, 120);
  // Access logs of web servers: `"GET /x HTTP/1.1" 502 …`
  const status = /" ([1-5])\d\d /.exec(text)?.[1];
  if (status) return status === '5' ? 'error' : status === '4' ? 'warn' : undefined;
  if (ERROR.test(start)) return 'error';
  if (WARN.test(start)) return 'warn';
  return DEBUG.test(start) ? 'debug' : undefined;
}

/** Collects bytes and gives whole lines. */
export class LineReader {
  #decoder = new TextDecoder();
  #rest = '';
  #count = 0;

  #line(text: string): LogLine {
    this.#count += 1;
    // eslint-disable-next-line no-control-regex
    const plain = /[\x1b\r]/.test(text) ? plainText(text) : text;
    const cut = plain.length > MAX_LENGTH ? `${plain.slice(0, MAX_LENGTH)}…` : plain;
    return { key: this.#count, text: cut, level: levelOf(cut) };
  }

  read(bytes: Uint8Array): LogLine[] {
    const parts = (this.#rest + this.#decoder.decode(bytes, { stream: true })).split('\n');
    this.#rest = parts.pop() ?? '';
    return parts.map((part) => this.#line(part));
  }

  /** What came after the last line break. */
  end(): LogLine[] {
    const rest = this.#rest + this.#decoder.decode();
    this.#rest = '';
    return rest ? [this.#line(rest)] : [];
  }
}

/** The search of a log: a text, or a regular expression. Undefined when it is not a valid one. */
export function matcher(search: string, regex: boolean): RegExp | undefined {
  try {
    return new RegExp(regex ? search : search.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'), 'gi');
  } catch {
    return undefined;
  }
}

/** Splits a line into parts that match and parts that do not. */
export function highlight(text: string, pattern: RegExp): { text: string; hit: boolean }[] {
  const parts: { text: string; hit: boolean }[] = [];
  let from = 0;
  // `matchAll` starts where the last `test` ended.
  pattern.lastIndex = 0;
  for (const match of text.matchAll(pattern)) {
    if (!match[0]) continue;
    if (match.index > from) parts.push({ text: text.slice(from, match.index), hit: false });
    parts.push({ text: match[0], hit: true });
    from = match.index + match[0].length;
  }
  if (from < text.length) parts.push({ text: text.slice(from), hit: false });
  return parts;
}
