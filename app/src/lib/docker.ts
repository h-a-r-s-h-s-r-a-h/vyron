// What containers look like to people.
import type { Container } from './ipc';

export const shortId = (id: string) => id.slice(0, 12);

/** “Running, healthy”, “Stopped (0)”, “Restarting” */
export function containerState(container: Container): string {
  const { state, health, exit } = container;
  if (state === 'running') return health ? `Running, ${health}` : 'Running';
  if (state === 'exited')
    return container.out_of_memory ? 'Stopped: out of memory' : `Stopped (${exit})`;
  return state.charAt(0).toUpperCase() + state.slice(1);
}

export type Tone = 'ok' | 'warn' | 'danger' | 'off';

export function containerTone(container: Container): Tone {
  const { state, health, exit } = container;
  if (state === 'running')
    return health === 'unhealthy' ? 'danger' : health === 'starting' ? 'warn' : 'ok';
  if (state === 'restarting' || state === 'dead' || container.out_of_memory) return 'danger';
  if (state === 'paused') return 'warn';
  // 137 and 143 are what `docker stop` leaves behind.
  return state === 'exited' && ![0, 137, 143].includes(exit) ? 'warn' : 'off';
}

/** Why somebody should look at a container; undefined when all is well. */
export function containerProblem(container: Container): string | undefined {
  const { name, state } = container;
  if (container.out_of_memory && state !== 'running') return `Container ${name} ran out of memory`;
  if (state === 'restarting') return `Container ${name} keeps restarting`;
  if (state === 'running' && container.health === 'unhealthy')
    return `Container ${name} is unhealthy`;
  return undefined;
}

export function portText(port: Container['ports'][number]): string {
  const everywhere = port.address === '0.0.0.0' || port.address === '::' || !port.address;
  return `${everywhere ? '' : `${port.address}:`}${port.port} → ${port.inside.replace('/tcp', '')}`;
}

/** Splits `KEY=value`; the value may contain more of them. */
export function variables(env: string[]): { name: string; value: string }[] {
  return env.map((entry) => {
    const at = entry.indexOf('=');
    return at < 0
      ? { name: entry, value: '' }
      : { name: entry.slice(0, at), value: entry.slice(at + 1) };
  });
}

/** Compose files by their usual names. */
export const isComposeFile = (path: string) =>
  /(^|\/)(docker-)?compose(\.[\w.-]+)?\.ya?ml$/.test(path);
