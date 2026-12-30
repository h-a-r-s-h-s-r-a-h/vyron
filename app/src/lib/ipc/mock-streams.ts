// A pretend shell: it echoes, knows a few commands, and can be disturbed by tests.
import type { Channel } from '@tauri-apps/api/core';

import { mockAreas } from './mock-core';
import type { StreamEnd } from './stream';

interface Shell {
  send: (text: string) => void;
  end: (end: Partial<StreamEnd>) => void;
  folder: string;
  line: string;
  /** Everything that was typed. */
  typed: string;
  size: string;
}

type Output = Pick<Shell, 'send' | 'end'>;
type Command = (server: string, request: Record<string, unknown>, output: Output) => () => void;

/** Features add commands that are not terminals here, by the kind of their request. */
export const mockCommands: Record<string, Command> = {};
const commands = new Map<number, () => void>();
const shells = new Map<number, Shell>();
let count = 0;

const prompt = (shell: Shell) =>
  shell.send(`\x1b]633;P;Cwd=${shell.folder}\x07\x1b[32mdeploy@web\x1b[0m:${shell.folder}$ `);

function run(id: number, shell: Shell): void {
  const line = shell.line.trim();
  shell.line = '';
  shell.send('\r\n');
  const word = line.replace(/^cd (-- )?/, '').replace(/^'(.*)'$/, '$1');
  if (line === 'exit') {
    shells.delete(id);
    shell.end({ exit: 0 });
    return;
  }
  if (line.startsWith('cd ')) shell.folder = word;
  else if (line === 'pwd') shell.send(`${shell.folder}\r\n`);
  else if (line === 'size') shell.send(`${shell.size}\r\n`);
  else if (line === 'colors')
    shell.send(
      `${Array.from({ length: 16 }, (_, n) => `\x1b[${n < 8 ? 30 + n : 82 + n}mcolor ${n}\x1b[0m`).join(' ')}\r\n`,
    );
  else if (line === 'bell') Object.assign(window, { ringBell: () => shell.send('\x07ding\r\n') });
  else if (line) shell.send(`ran ${line}\r\n`);
  prompt(shell);
}

export const mockStreams: Record<string, (args: Record<string, unknown>) => unknown> = {
  stream_open: ({ server, channel, request }) => {
    const other = mockCommands[(request as { kind: string }).kind];
    if (other) {
      count += 1;
      const { onmessage } = channel as Channel<unknown>;
      const id = count;
      const stop = other(server as string, request as Record<string, unknown>, {
        send: (text) => onmessage(new TextEncoder().encode(text).buffer),
        end: (end) => {
          if (!commands.delete(id)) return;
          onmessage({ exit: null, signal: null, error: null, ...end });
        },
      });
      commands.set(id, stop);
      return id;
    }
    const { folder, columns, rows } = request as { folder?: string; columns: number; rows: number };
    const { onmessage } = channel as Channel<unknown>;
    count += 1;
    const shell: Shell = {
      send: (text) => onmessage(new TextEncoder().encode(text).buffer),
      end: (end) => onmessage({ exit: null, signal: null, error: null, ...end }),
      folder: folder ?? '/home/deploy',
      line: '',
      typed: '',
      size: `${columns}x${rows}`,
    };
    shells.set(count, shell);
    setTimeout(() => prompt(shell));
    return count;
  },
  stream_input: ({ id, text }) => {
    const shell = shells.get(id as number);
    if (!shell) return;
    shell.typed += text as string;
    for (const letter of text as string) {
      if (letter === '\r') run(id as number, shell);
      else {
        shell.line += letter;
        shell.send(letter);
      }
    }
  },
  stream_resize: ({ id, columns, rows }) => {
    const shell = shells.get(id as number);
    if (shell) shell.size = `${String(columns)}x${String(rows)}`;
  },
  stream_shown: () => null,
  stream_close: ({ id }) => {
    commands.get(id as number)?.();
    shells.delete(id as number);
  },
};

mockAreas['terminals'] = {
  sessions: () => [{ tool: 'tmux', name: 'work', note: 'free' }],
  cd: ({ id, path }) => mockStreams['stream_input']?.({ id, text: `cd -- '${path as string}'\r` }),
};

/** For tests: what was typed into each shell, and a lost connection. */
Object.assign(window, {
  typedInto: () => [...shells.values()].map((shell) => shell.typed),
  shellFolders: () => [...shells.values()].map((shell) => shell.folder),
  loseTerminals: () => {
    for (const shell of shells.values())
      shell.end({ error: { code: 'disconnected', message: 'The connection was lost.' } });
    shells.clear();
  },
});
