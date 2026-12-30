import type { StreamRequest } from '$lib/ipc';

import type { Run } from './run.svelte';

/** Finished runs that stay in the panel. */
const KEEP = 20;

/** Commands whose output is shown in the Output panel. */
class Runs {
  list = $state.raw<Run[]>([]);
  #current = $state<number>();

  readonly current = $derived(
    this.list.find((run) => run.key === this.#current) ?? this.list.at(-1),
  );
  readonly active = $derived(this.list.filter((run) => run.state === 'running').length);

  async start(server: string, title: string, request: StreamRequest): Promise<Run> {
    // Loaded with the first command; the app starts faster without it.
    const { Run } = await import('./run.svelte');
    const run = new Run(server, title, request);
    const old = this.list.filter((entry) => entry.state !== 'running').slice(0, -KEEP);
    for (const entry of old) entry.forget();
    this.list = [...this.list.filter((entry) => !old.includes(entry)), run];
    this.#current = run.key;
    return run;
  }

  show(run: Run): void {
    this.#current = run.key;
  }

  remove(run: Run): void {
    run.forget();
    this.list = this.list.filter((entry) => entry !== run);
  }
}

export const runs = new Runs();
