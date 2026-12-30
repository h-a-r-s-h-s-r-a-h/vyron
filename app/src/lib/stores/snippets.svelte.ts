import type { Server, Snippet, StreamRequest } from '$lib/ipc';
import { placeholders } from '$lib/snippets';

import { layout } from './layout.svelte';
import type { Run } from './run.svelte';
import { runs } from './runs.svelte';

/** What the dialog for running starts with. */
export interface Asked {
  snippet?: Snippet;
  server?: string;
  files?: string[];
}

export interface Results {
  name: string;
  runs: Run[];
}

class Snippets {
  /** Dialogs that can be opened from anywhere. */
  asking = $state.raw<Asked>();
  editing = $state.raw<Snippet>();
  /** The last run on several servers. */
  results = $state.raw<Results>();

  ask(asked: Asked): void {
    this.asking = asked;
  }

  create(server: string | null = null): void {
    this.editing = {
      id: '',
      name: '',
      script: '',
      description: '',
      server,
      folder: '',
      root: false,
    };
  }

  /** On one server into the Output panel, on several side by side. */
  async run(
    snippet: Snippet,
    list: Server[],
    values: Record<string, string>,
    files: string[],
  ): Promise<void> {
    // What a server has of its own is only replaced by something typed.
    const asked = placeholders(snippet.script).map((entry) => entry.name);
    const given = Object.fromEntries(
      Object.entries(values).filter(([name, value]) => asked.includes(name) && value !== ''),
    );
    const request: StreamRequest = { kind: 'snippet', snippet, values: given, files };
    const [only] = list;
    if (only && list.length === 1) {
      await runs.start(only.id, snippet.name, request);
      layout.openDock('output');
      return;
    }
    const { Run } = await import('./run.svelte');
    this.clear();
    this.results = {
      name: snippet.name,
      runs: list.map((server) => new Run(server.id, snippet.name, request)),
    };
    layout.show('snippets');
  }

  clear(): void {
    for (const run of this.results?.runs ?? []) run.forget();
    this.results = undefined;
  }
}

export const snippets = new Snippets();
