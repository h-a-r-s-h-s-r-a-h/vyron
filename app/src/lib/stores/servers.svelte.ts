import { toasts } from '$lib/design';
import {
  appCall,
  type CoreEvent,
  type GitAccount,
  type GitChoice,
  type Identity,
  onCoreEvent,
  type Overview,
  type Probe,
  type Project,
  type ProjectRun,
  type Question,
  type Server,
  type Snippet,
  type Spike,
  serverCall,
  type Status,
  toIpcError,
} from '$lib/ipc';

const OFFLINE: Status = { state: 'disconnected', error: null, host_key: null, retry_in: null };

export type ServerDraft = Server;

export const newServer = (): ServerDraft => ({
  id: '',
  name: '',
  host: '',
  port: 22,
  login: { kind: 'own', username: '', auth: { kind: 'password', password: null } },
  group: '',
  tags: [],
  color: '',
  production: false,
  read_only: false,
  mute_alerts: false,
  start_folder: '',
  jump: null,
  sudo: { kind: 'ask' },
  shell: '',
  terminal_command: '',
  container_command: '',
  keepalive_seconds: 15,
  legacy_algorithms: false,
  notes: '',
  bookmarks: [],
  variables: [],
});

/** Shows a failed action. `what` starts the sentence when the core gave no better one. */
export function report(thrown: unknown): void {
  const error = toIpcError(thrown);
  if (error.code === 'cancelled') return;
  toasts.error(error.message, error.hint ? { hint: error.hint } : {});
}

/** Saved servers and the live state of their connections. */
class Servers {
  list = $state<Server[]>([]);
  identities = $state<Identity[]>([]);
  gitAccounts = $state<GitAccount[]>([]);
  gitChoices = $state<GitChoice[]>([]);
  projects = $state.raw<Project[]>([]);
  snippets = $state.raw<Snippet[]>([]);
  /** The newest run of each project, also while it runs. */
  runs = $state.raw<Record<string, ProjectRun>>({});
  /** What is overloaded now. */
  spikes = $state.raw<Spike[]>([]);
  loaded = $state(false);
  #states = $state<Record<string, Status>>({});
  #probes = $state<Record<string, Probe>>({});
  questions = $state<Question[]>([]);

  /** Dialogs that can be opened from anywhere. */
  editing = $state<ServerDraft>();
  importing = $state(false);
  managingLogins = $state(false);
  /** A changed or unknown host key the user closed without deciding. */
  dismissedKeys = $state<Record<string, boolean>>({});

  readonly connected = $derived(this.list.filter((s) => this.status(s.id).state === 'connected'));
  readonly groups = $derived.by(() => {
    const groups: { name: string; servers: Server[] }[] = [];
    for (const server of this.list) {
      const group = groups.find((entry) => entry.name === server.group);
      if (group) group.servers.push(server);
      else groups.push({ name: server.group, servers: [server] });
    }
    // Servers without a group come first, under no heading.
    return groups.sort((a, b) => Number(a.name !== '') - Number(b.name !== ''));
  });

  get(id: string): Server | undefined {
    return this.list.find((server) => server.id === id);
  }

  status(id: string): Status {
    return this.#states[id] ?? OFFLINE;
  }

  probe(id: string): Probe | undefined {
    return this.status(id).state === 'connected' ? this.#probes[id] : undefined;
  }

  async load(): Promise<void> {
    try {
      const overview = await appCall<Overview>({ do: 'overview' });
      this.list = overview.servers;
      this.identities = overview.identities;
      this.gitAccounts = overview.git_accounts;
      this.gitChoices = overview.git_choices;
      this.projects = overview.projects;
      this.snippets = overview.snippets;
      const running = Object.values(this.runs).filter((run) => run.state === 'running');
      this.runs = Object.fromEntries(
        [...overview.last_runs, ...running].map((run) => [run.project, run]),
      );
      this.spikes = overview.spikes;
      this.#states = overview.states;
      this.loaded = true;
      // After unlocking, connections may be open whose probe event was missed.
      for (const [id, status] of Object.entries(overview.states)) {
        if (status.state === 'connected' && !this.#probes[id]) void this.#loadProbe(id);
      }
    } catch (thrown) {
      report(thrown);
    }
  }

  async #loadProbe(id: string): Promise<void> {
    try {
      this.#probes[id] = await serverCall<Probe>(id, 'server', { do: 'probe' });
    } catch {
      // The connection state already says what is wrong.
    }
  }

  start(): () => void {
    void this.load();
    return onCoreEvent((event) => this.#handle(event));
  }

  #handle(event: CoreEvent): void {
    switch (event.event) {
      case 'status':
        this.#states[event.server] = event.status;
        break;
      case 'probe':
        this.#probes[event.server] = event.probe;
        break;
      case 'question':
        this.questions = [...this.questions, event];
        break;
      case 'question_closed':
        this.questions = this.questions.filter((question) => question.id !== event.id);
        break;
      case 'run':
        this.runs = { ...this.runs, [event.run.project]: event.run };
        break;
      case 'spike': {
        const { spike } = event;
        const others = this.spikes.filter((entry) => entry.id !== spike.id);
        this.spikes = spike.seconds === null ? [spike, ...others] : others;
        break;
      }
      case 'servers_changed':
        void this.load();
        break;
    }
  }

  async connect(id: string): Promise<void> {
    this.dismissedKeys[id] = false;
    try {
      await serverCall(id, 'server', { do: 'connect' });
    } catch (thrown) {
      report(thrown);
    }
  }

  async disconnect(id: string): Promise<void> {
    try {
      await serverCall(id, 'server', { do: 'disconnect' });
    } catch (thrown) {
      report(thrown);
    }
  }

  async duplicate(id: string): Promise<void> {
    try {
      const copy = await appCall<string>({ do: 'duplicate_server', id });
      await this.load();
      const server = this.get(copy);
      if (server) this.edit(server);
    } catch (thrown) {
      report(thrown);
    }
  }

  /** Moves a server before or after its neighbour in the same group. */
  async move(id: string, step: -1 | 1): Promise<void> {
    const group = this.groups.find((entry) => entry.servers.some((server) => server.id === id));
    const from = group?.servers.findIndex((server) => server.id === id) ?? -1;
    const other = group?.servers[from + step];
    if (!other) return;
    const list = [...this.list];
    const [a, b] = [list.findIndex((s) => s.id === id), list.findIndex((s) => s.id === other.id)];
    const [first, second] = [list[a], list[b]];
    if (!first || !second) return;
    [list[a], list[b]] = [second, first];
    this.list = list;
    try {
      await appCall({ do: 'reorder_servers', ids: list.map((server) => server.id) });
    } catch (thrown) {
      report(thrown);
      await this.load();
    }
  }

  add(): void {
    this.editing = newServer();
  }

  edit(server: Server): void {
    this.editing = $state.snapshot(server) as Server;
  }
}

export const servers = new Servers();
