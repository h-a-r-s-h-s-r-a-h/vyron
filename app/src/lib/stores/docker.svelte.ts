import { containerProblem } from '$lib/docker';
import {
  type Container,
  type IpcError,
  onCoreEvent,
  type Probe,
  serverCall,
  type Stack,
  toIpcError,
} from '$lib/ipc';

import { layout } from './layout.svelte';
import { logs } from './logs.svelte';
import type { Run } from './run.svelte';
import { runs } from './runs.svelte';
import { report, servers } from './servers.svelte';
import { session } from './session.svelte';
import { terminals } from './terminals.svelte';

/** Containers are looked at this often while their tab is closed, for “Needs attention”. */
const BACKGROUND_MS = 30_000;

export interface Place {
  podman: boolean;
  root: boolean;
}

interface Listed {
  containers: Container[];
  stacks: Stack[];
}

export type StackTask =
  | 'up'
  | 'down'
  | 'down_with_volumes'
  | 'stop'
  | 'restart'
  | 'pull'
  | 'build'
  | 'rebuild'
  | 'recreate'
  | 'update'
  | 'logs';

/** Containers of the connected servers. */
class Docker {
  #lists = $state.raw<Record<string, Listed>>({});
  #errors = $state.raw<Record<string, IpcError>>({});
  /** Chosen by the user, until the app is closed. */
  #places = $state.raw<Record<string, Partial<Place>>>({});
  #asked = new Map<string, number>();

  list = (server: string) => this.#lists[server];
  error = (server: string) => this.#errors[server];

  place(server: string): Place {
    const chosen = this.#places[server];
    const tools = servers.probe(server)?.tools ?? [];
    return {
      podman: chosen?.podman ?? !tools.includes('docker'),
      root: chosen?.root ?? false,
    };
  }

  choose(server: string, place: Partial<Place>): Promise<void> {
    this.#places = { ...this.#places, [server]: { ...this.#places[server], ...place } };
    this.#lists = Object.fromEntries(Object.entries(this.#lists).filter(([id]) => id !== server));
    return this.read(server);
  }

  problems(server: string): string[] {
    return (this.#lists[server]?.containers ?? []).flatMap(
      (container) => containerProblem(container) ?? [],
    );
  }

  start(): () => void {
    const timer = setInterval(() => {
      if (document.hidden || session.status !== 'open') return;
      for (const { id } of servers.connected) {
        const probe = servers.probe(id);
        const last = this.#asked.get(id) ?? 0;
        if (probe && this.#usable(id, probe) && Date.now() - last >= BACKGROUND_MS)
          void this.read(id);
      }
    }, 5000);
    const stop = onCoreEvent((event) => {
      if (event.event === 'status' && event.status.state !== 'connected')
        this.#asked.delete(event.server);
    });
    return () => {
      clearInterval(timer);
      stop();
    };
  }

  /** Nothing asks for a password by itself. */
  #usable(server: string, probe: Probe): boolean {
    if (this.#lists[server]) return true;
    return probe.tools.includes('docker') ? probe.docker_direct : probe.tools.includes('podman');
  }

  async read(server: string): Promise<void> {
    this.#asked.set(server, Date.now());
    const place = this.place(server);
    try {
      const list = await serverCall<Listed>(server, 'docker', { do: 'list', ...place });
      // The user may have chosen another place meanwhile.
      if (JSON.stringify(place) !== JSON.stringify(this.place(server))) return;
      this.#lists = { ...this.#lists, [server]: list };
      this.#errors = Object.fromEntries(
        Object.entries(this.#errors).filter(([id]) => id !== server),
      );
    } catch (thrown) {
      this.#errors = { ...this.#errors, [server]: toIpcError(thrown) };
    }
  }

  /** Asks something about containers. */
  call<T>(server: string, request: { do: string; [field: string]: unknown }): Promise<T> {
    return serverCall<T>(server, 'docker', { ...request, ...this.place(server) });
  }

  /** Changes something. Returns whether it worked. */
  async change(
    server: string,
    request: { do: string; [field: string]: unknown },
  ): Promise<boolean> {
    try {
      await this.call(server, request);
      return true;
    } catch (thrown) {
      report(thrown);
      return false;
    } finally {
      await this.read(server);
    }
  }

  logs(server: string, container: Container): void {
    logs.open({
      server,
      title: container.name,
      request: { kind: 'docker', what: 'logs', id: container.name, ...this.place(server) },
      times: true,
      timestamps: true,
      save: {
        area: 'docker',
        request: { do: 'save_logs', id: container.name, ...this.place(server) },
      },
    });
  }

  shell(server: string, container: Container): void {
    void terminals.open(
      server,
      { kind: 'container_shell', id: container.name, ...this.place(server) },
      { name: container.name },
    );
  }

  events(server: string): void {
    logs.open({
      server,
      title: 'Container events',
      request: { kind: 'docker', what: 'events', ...this.place(server) },
    });
  }

  stackRequest(server: string, stack: Stack, task: StackTask, services: string[]) {
    const { name, folder, files, env_files } = stack;
    return {
      kind: 'docker',
      what: 'stack',
      task,
      services,
      stack: { name, files, env_files, ...(folder ? { folder } : {}) },
      ...this.place(server),
    };
  }

  /** Runs a task of a stack with its output in the dock. */
  async runStack(
    server: string,
    stack: Stack,
    task: StackTask,
    title: string,
    services: string[] = [],
  ): Promise<void> {
    const request = this.stackRequest(server, stack, task, services);
    if (task === 'logs')
      logs.open({
        server,
        title: services[0] ?? stack.name,
        request,
        times: true,
        timestamps: true,
      });
    else await this.#watch(server, await runs.start(server, title, request));
  }

  async pull(server: string, image: string): Promise<void> {
    const request = { kind: 'docker', what: 'pull', image, ...this.place(server) };
    await this.#watch(server, await runs.start(server, `Pull ${image}`, request));
  }

  async #watch(server: string, run: Run): Promise<void> {
    layout.openDock('output');
    await run.over;
    await this.read(server);
  }
}

export const docker = new Docker();
