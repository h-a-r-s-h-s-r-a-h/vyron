// The part of the pretend backend that stands for the core: saved servers and one connected
// server. Tests choose the starting point: ?servers=none|demo|many
import { mockFail } from './mock-fail';
import { mockFileAreas, mockTransfers } from './mock-files';
import type {
  Activity,
  CoreEvent,
  GitAccount,
  GitChoice,
  Identity,
  Probe,
  Project,
  ProjectRun,
  Server,
  Snippet,
  Status,
} from './types';

type Request = { do: string; [field: string]: unknown };

const listeners: number[] = [];

export function mockListen(args: Record<string, unknown>): number {
  if (args['event'] === 'core-event') listeners.push(args['handler'] as number);
  return listeners.length;
}

export function emit(event: CoreEvent): void {
  for (const id of listeners) {
    const callback = (window as unknown as Record<string, unknown>)[`_${id}`];
    if (typeof callback === 'function') callback({ event: 'core-event', id, payload: event });
    else
      (
        window as unknown as {
          __TAURI_INTERNALS__: { runCallback: (id: number, data: unknown) => void };
        }
      ).__TAURI_INTERNALS__.runCallback(id, { event: 'core-event', id, payload: event });
  }
}

const server = (fields: Partial<Server>): Server => ({
  id: 'web',
  name: 'web-eu',
  host: 'web.example.com',
  port: 22,
  login: { kind: 'own', username: 'deploy', auth: { kind: 'password', password: true } },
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
  ...fields,
});

const start = new URLSearchParams(location.search).get('servers') ?? 'none';
let servers: Server[] =
  start === 'none'
    ? []
    : [
        server({ tags: ['web', 'eu'], notes: 'Renew the <b>contract</b> in May.' }),
        server({ id: 'db', name: 'db-prod', host: '10.0.0.5', group: 'Data', production: true }),
        ...(start === 'many'
          ? Array.from({ length: 60 }, (_, n) =>
              server({
                id: `s${n}`,
                name: `node-${n}-with-a-rather-long-name.internal`,
                host: `10.1.0.${n}`,
                group: `Cluster ${n % 3}`,
              }),
            )
          : []),
      ];
let identities: Identity[] = [];
const gitAccount = (id: string, label: string, host: string): GitAccount => ({
  id,
  label,
  host,
  username: label.toLowerCase().replace(/\W+/g, '-'),
  auth: { kind: 'token', token: true },
  login: null,
  avatar: null,
});
let gitAccounts: GitAccount[] =
  start === 'none'
    ? []
    : [
        gitAccount('g1', 'Work', 'github.com'),
        gitAccount('g2', 'Private', 'github.com'),
        gitAccount('g3', 'Client', 'gitlab.example.com'),
      ];
const gitChoices: GitChoice[] = [];
export const rememberChoice = (choice: GitChoice) => void gitChoices.unshift(choice);

/** Filled by `mock-projects`. */
export const mockSnippets = { saved: [] as Snippet[] };

export const mockProjects = {
  saved: [] as Project[],
  last: (): ProjectRun[] => [],
};

const states: Record<string, Status> = {};
const trusted = new Set<string>();

const probe: Probe = {
  system: 'Linux',
  kernel: '6.12.0',
  arch: 'x86_64',
  os: 'Debian GNU/Linux 13 (trixie)',
  os_id: 'debian',
  hostname: 'web-eu',
  cpus: 4,
  cpu_model: 'Example CPU',
  user: 'deploy',
  uid: 1000,
  home: '/home/deploy',
  shell: '/bin/bash',
  tools: [
    'git',
    'docker',
    'docker-compose-plugin',
    'systemd',
    'systemctl',
    'journalctl',
    'pm2',
    'supervisorctl',
    'crontab',
    'ufw',
    'certbot',
    'openssl',
    'nginx',
    'ss',
    'tar',
    'tmux',
    'bash',
  ],
  docker_direct: true,
  sudo_passwordless: false,
};

function setStatus(id: string, status: Partial<Status> & Pick<Status, 'state'>): void {
  states[id] = { error: null, host_key: null, retry_in: null, ...status };
  emit({ event: 'status', server: id, status: states[id] });
}

export const appRequests: Record<string, (request: Request) => unknown> = {
  overview: () =>
    structuredClone({
      servers,
      identities,
      states,
      git_accounts: gitAccounts,
      git_choices: gitChoices,
      projects: mockProjects.saved,
      snippets: mockSnippets.saved,
      last_runs: mockProjects.last(),
      spikes: [],
    }),
  save_git_account: ({ account, check }) => {
    const edited = account as GitAccount;
    if (edited.auth.kind === 'token' && edited.auth.token === 'expired' && check)
      mockFail(
        'git_auth',
        'The host does not accept this token.',
        'Check that it was copied completely and has not expired.',
      );
    const saved = {
      ...edited,
      id: edited.id || `g${gitAccounts.length + 1}`,
      label: edited.label || edited.username || edited.host,
      auth: {
        ...edited.auth,
        ...(edited.auth.kind === 'token' ? { token: true } : { private_key: true }),
      } as GitAccount['auth'],
      login: check ? edited.username : null,
    };
    gitAccounts = [...gitAccounts.filter((entry) => entry.id !== saved.id), saved];
    return saved.id;
  },
  delete_git_account: ({ id }) => {
    gitAccounts = gitAccounts.filter((entry) => entry.id !== id);
  },
  save_server: (request) => {
    const edited = request['server'] as Server;
    if (!edited.host) mockFail('invalid_input', 'The host is not a valid name or address.');
    if (edited.id) servers = servers.map((entry) => (entry.id === edited.id ? edited : entry));
    else servers = [...servers, { ...edited, id: `new${servers.length}` }];
    return edited.id || servers.at(-1)?.id;
  },
  duplicate_server: ({ id }) => {
    const original = servers.find((entry) => entry.id === id);
    if (!original) return mockFail('not_found', 'This server no longer exists.');
    servers = [...servers, { ...original, id: `${original.id}2`, name: `${original.name} copy` }];
    return `${original.id}2`;
  },
  delete_server: ({ id }) => {
    servers = servers.filter((entry) => entry.id !== id);
  },
  reorder_servers: ({ ids }) => {
    const order = ids as string[];
    servers = [...servers].sort((a, b) => order.indexOf(a.id) - order.indexOf(b.id));
  },
  save_identity: ({ identity }) => {
    const edited = identity as Identity;
    identities = [
      ...identities.filter((entry) => entry.id !== edited.id),
      { ...edited, id: edited.id || `i${identities.length}` },
    ];
    return 'i';
  },
  delete_identity: ({ id }) => {
    identities = identities.filter((entry) => entry.id !== id);
  },
  trust_key: ({ host }) => void trusted.add(host as string),
  answer: ({ id }) => emit({ event: 'question_closed', id: id as number }),
  preview_ssh_config: () => [
    {
      alias: 'web',
      host: 'web.example.com',
      port: 22,
      user: 'deploy',
      key_file: null,
      jump: null,
      duplicate: 'same',
    },
    {
      alias: 'cache',
      host: '10.0.0.9',
      port: 2222,
      user: 'root',
      key_file: null,
      jump: null,
      duplicate: null,
    },
  ],
  import_ssh_config: ({ aliases }) => (aliases as string[]).length,
  activity: ({ text }) => {
    const entries: Activity[] = [
      {
        id: 2,
        time: 1798600000,
        server: 'web',
        name: 'web-eu',
        action: 'Look at the server',
        command: 'uname -s',
        exit: 0,
        millis: 41,
      },
      {
        id: 1,
        time: 1798590000,
        server: 'web',
        name: 'web-eu',
        action: 'Pull',
        command: 'git pull --ff-only',
        exit: 1,
        millis: 912,
      },
    ];
    return entries.filter((entry) =>
      entry.action.toLowerCase().includes((text as string).toLowerCase()),
    );
  },
  clear_activity: () => undefined,
  ...mockTransfers(emit),
};

type ServerRequest = (request: Request, server: Server) => unknown;

/** Features add their own area here. */
export const mockAreas: Record<string, Record<string, ServerRequest>> = {
  server: {
    connect: (_, { id, host, port }) => {
      setStatus(id, { state: 'connecting' });
      setTimeout(() => {
        if (host === 'unreachable') {
          const error = {
            code: 'unreachable',
            message: 'The server could not be reached.',
            hint: 'Check the host, the port, your network and the firewall of the server.',
          };
          setStatus(id, { state: 'failed', error });
        } else if (!trusted.has(host)) {
          setStatus(id, {
            state: 'failed',
            host_key: {
              host,
              port,
              algorithm: 'ssh-ed25519',
              fingerprint: 'SHA256:N0tARealFingerprintJustForTheInterfaceTests0',
              key: 'ssh-ed25519 AAAA',
              trusted_fingerprint: null,
            },
          });
        } else {
          setStatus(id, { state: 'connected' });
          emit({ event: 'probe', server: id, probe });
        }
      }, 30);
    },
    disconnect: (_, { id }) => setStatus(id, { state: 'disconnected' }),
    probe: () => probe,
    diagnostics: () => 'VYRON on linux\nLast stage reached: tcp',
    use_key: () => undefined,
  },
};

Object.assign(mockAreas, mockFileAreas(emit));

export function mockCore(area: string, id: string | null, request: Request): unknown {
  const missing = () =>
    mockFail('internal', `The pretend backend has no answer for "${area}.${request.do}".`);
  if (area === 'app') return (appRequests[request.do] ?? missing)(request);
  const target = servers.find((entry) => entry.id === id);
  if (!target) return mockFail('not_found', 'This server no longer exists.');
  return (mockAreas[area]?.[request.do] ?? missing)(request, target);
}
