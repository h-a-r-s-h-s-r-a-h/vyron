import { describe, expect, it } from 'vitest';

import {
  containerProblem,
  containerState,
  containerTone,
  isComposeFile,
  portText,
  variables,
} from './docker';
import type { Container } from './ipc';

const container = (change: Partial<Container>): Container => ({
  id: 'a',
  name: 'web',
  image: 'nginx',
  image_id: 'b',
  created: '',
  state: 'running',
  health: null,
  exit: 0,
  out_of_memory: false,
  error: '',
  started: '',
  finished: '',
  restarts: 0,
  ports: [],
  networks: [],
  mounts: [],
  stack: null,
  service: null,
  restart_policy: 'no',
  memory_limit: 0,
  cpu_limit: 0,
  ...change,
});

describe('containers', () => {
  it.each([
    [{}, 'Running', 'ok', undefined],
    [{ health: 'unhealthy' }, 'Running, unhealthy', 'danger', 'Container web is unhealthy'],
    [{ state: 'exited' }, 'Stopped (0)', 'off', undefined],
    [{ state: 'exited', exit: 143 }, 'Stopped (143)', 'off', undefined],
    [{ state: 'exited', exit: 1 }, 'Stopped (1)', 'warn', undefined],
    [
      { state: 'exited', exit: 137, out_of_memory: true },
      'Stopped: out of memory',
      'danger',
      'Container web ran out of memory',
    ],
    [{ state: 'restarting' }, 'Restarting', 'danger', 'Container web keeps restarting'],
  ] as const)('%j', (change, state, tone, problem) => {
    const it = container(change);
    expect([containerState(it), containerTone(it), containerProblem(it)]).toEqual([
      state,
      tone,
      problem,
    ]);
  });

  it('shows ports and variables', () => {
    expect(portText({ inside: '80/tcp', address: '0.0.0.0', port: 8080 })).toBe('8080 → 80');
    expect(portText({ inside: '53/udp', address: '127.0.0.1', port: 53 })).toBe(
      '127.0.0.1:53 → 53/udp',
    );
    expect(variables(['A=b=c', 'EMPTY'])).toEqual([
      { name: 'A', value: 'b=c' },
      { name: 'EMPTY', value: '' },
    ]);
  });

  it('knows compose files', () => {
    for (const path of ['/a/compose.yaml', '/a/docker-compose.prod.yml', 'compose.yml'])
      expect(isComposeFile(path)).toBe(true);
    for (const path of ['/a/composer.json', '/a/my-compose.yaml', '/compose/x.yml'])
      expect(isComposeFile(path)).toBe(false);
  });
});
