import { describe, expect, it } from 'vitest';

import { highlight, levelOf, LineReader, matcher } from './log-lines';

const bytes = (text: string) => new TextEncoder().encode(text);

describe('reading lines', () => {
  it('joins what arrives in pieces, also inside a letter', () => {
    const reader = new LineReader();
    const all = bytes('grün\nzwei\ndrei');
    const got = [...all].flatMap((byte) => reader.read(new Uint8Array([byte])));
    expect(got.map((line) => line.text)).toEqual(['grün', 'zwei']);
    expect(reader.end().map((line) => line.text)).toEqual(['drei']);
    expect(reader.end()).toEqual([]);
  });

  it('removes colours and keeps the last state of a progress line', () => {
    const reader = new LineReader();
    expect(reader.read(bytes('\x1b[31mred\x1b[0m\r\n10%\r20%\n')).map((line) => line.text)).toEqual(
      ['red', '20%'],
    );
  });

  it('cuts lines without end', () => {
    expect(new LineReader().read(bytes(`${'x'.repeat(9000)}\n`))[0]?.text).toHaveLength(4001);
  });
});

describe('levels', () => {
  it.each([
    ['2026-12-30 ERROR no database', 'error'],
    ['[warn] slow', 'warn'],
    ['level=debug msg=x', 'debug'],
    ['10.0.0.1 - - [x] "GET /error HTTP/1.1" 200 12', undefined],
    ['10.0.0.1 - - [x] "GET / HTTP/1.1" 502 12', 'error'],
    ['terror in the mirror', undefined],
  ])('%s', (text, level) => {
    expect(levelOf(text)).toBe(level);
  });
});

describe('search', () => {
  it('marks every match', () => {
    const pattern = matcher('a.b', false);
    expect(pattern && highlight('A.B axb a.b', pattern)).toEqual([
      { text: 'A.B', hit: true },
      { text: ' axb ', hit: false },
      { text: 'a.b', hit: true },
    ]);
  });
  it('survives expressions that are wrong or match nothing', () => {
    expect(matcher('(', true)).toBeUndefined();
    const empty = matcher('x*', true);
    expect(empty && highlight('ab', empty)).toEqual([{ text: 'ab', hit: false }]);
  });
});
