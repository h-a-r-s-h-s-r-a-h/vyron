import {
  type Database,
  type DatabaseInfo,
  type DatabaseList,
  type IpcError,
  onCoreEvent,
  openAdminer,
  serverCall,
  toIpcError,
} from '$lib/ipc';

import { docker } from './docker.svelte';
import { layout } from './layout.svelte';
import { runs } from './runs.svelte';
import { report, servers } from './servers.svelte';

/** Databases of the connected servers. */
class Databases {
  #lists = $state.raw<Record<string, DatabaseList>>({});
  #errors = $state.raw<Record<string, IpcError | undefined>>({});

  list = (server: string) => this.#lists[server];
  error = (server: string) => this.#errors[server];

  start(): () => void {
    return onCoreEvent((event) => {
      if (event.event === 'adminer_closed')
        this.#lists = Object.fromEntries(
          Object.entries(this.#lists).map(([id, list]) => [
            id,
            { ...list, open: list.open.filter((window) => window.id !== event.id) },
          ]),
        );
    });
  }

  async read(server: string): Promise<void> {
    const tools = servers.probe(server)?.tools ?? [];
    const containers = tools.includes('docker') || tools.includes('podman');
    try {
      const list = await serverCall<DatabaseList>(server, 'databases', {
        do: 'list',
        containers,
        ...docker.place(server),
      });
      this.#lists = { ...this.#lists, [server]: list };
      this.#errors = { ...this.#errors, [server]: undefined };
    } catch (thrown) {
      this.#errors = { ...this.#errors, [server]: toIpcError(thrown) };
    }
  }

  info = (server: string, database: Database) =>
    serverCall<DatabaseInfo>(server, 'databases', {
      do: 'info',
      database,
      ...docker.place(server),
    });

  async save(server: string, database: Database): Promise<void> {
    await serverCall<string>(server, 'databases', { do: 'save', database });
    await this.read(server);
  }

  async forget(server: string, id: string): Promise<void> {
    try {
      await serverCall(server, 'databases', { do: 'forget', id });
    } catch (thrown) {
      report(thrown);
    }
    await this.read(server);
  }

  /** Starts Adminer on the server and shows it, logged in. False when it needs another login. */
  async open(server: string, database: Database): Promise<boolean> {
    let started: number | undefined;
    try {
      const { id } = await serverCall<{ id: number }>(server, 'databases', {
        do: 'open',
        database,
        ...docker.place(server),
      });
      started = id;
      await openAdminer(server, id);
    } catch (thrown) {
      if (toIpcError(thrown).code === 'auth_failed') return false;
      report(thrown);
      // Nobody could close it without its window.
      if (started !== undefined) await this.close(server, started);
    }
    await this.read(server);
    return true;
  }

  async close(server: string, id: number): Promise<void> {
    try {
      await serverCall(server, 'databases', { do: 'close', id });
    } catch (thrown) {
      report(thrown);
    }
  }

  /** Makes or restores a backup, with its progress in the dock. */
  async work(
    server: string,
    database: Database,
    name: string,
    task: { task: 'backup'; to: string } | { task: 'restore'; from: string },
  ): Promise<boolean> {
    const title = `${task.task === 'backup' ? 'Back up' : 'Restore'} ${name}`;
    const request = { kind: 'database', database, name, ...task, ...docker.place(server) };
    const run = await runs.start(server, title, request);
    layout.openDock('output');
    await run.over;
    return run.state === 'done';
  }
}

export const databases = new Databases();
