// Pretend services and logs of a server.
import { mockAreas } from './mock-core';
import { mockFail } from './mock-fail';
import { mockCommands } from './mock-streams';
import type { LogFile, Service, ServiceAction, ServiceManager, Timer } from './types';

const requests: Record<string, unknown>[] = [];

const service = (name: string, change: Partial<Service> = {}): Service => ({
  id: `${name}.service`,
  name,
  description: '',
  state: 'running',
  said: 'running',
  enabled: true,
  fixed: false,
  memory: 24_000_000,
  cpu: null,
  restarts: 0,
  age: 340_000,
  pid: 800,
  logs: [],
  ...change,
});
const off = { memory: null, age: null, pid: null };

const lists: Record<ServiceManager, Service[]> = {
  systemd: [
    service('nginx', { description: 'A high performance web server and a reverse proxy server' }),
    service('ssh', { description: 'OpenBSD Secure Shell server' }),
    service('backup', {
      description: 'Backup of the shop',
      state: 'failed',
      said: 'failed',
      enabled: null,
      fixed: true,
      ...off,
    }),
    service('php8.4-fpm', { description: 'The PHP 8.4 FastCGI Process Manager', restarts: 1 }),
    service('apache2', {
      description: 'The Apache HTTP Server',
      state: 'stopped',
      said: 'dead',
      enabled: false,
      ...off,
    }),
    service('systemd-tmpfiles-setup', {
      state: 'done',
      said: 'exited',
      enabled: null,
      fixed: true,
      ...off,
    }),
  ],
  openrc: [],
  sysv: [],
  supervisor: [service('queue:queue_00', { id: 'queue:queue_00', enabled: null, memory: null })],
  pm2: [
    service('api', {
      id: '0',
      enabled: null,
      cpu: 1.2,
      restarts: 3,
      logs: ['/home/deploy/.pm2/logs/api-out.log', '/home/deploy/.pm2/logs/api-error.log'],
    }),
  ],
};
const timers: Timer[] = [
  {
    id: 'certbot.timer',
    description: 'Run certbot twice daily',
    active: true,
    enabled: true,
    unit: 'certbot.service',
    when: '*-*-* 00,12:00:00',
    next: 'Thu 2026-12-31 00:42:11 UTC',
    last: 'Wed 2026-12-30 12:20:41 UTC',
  },
  {
    id: 'backup.timer',
    description: 'Backup every night',
    active: false,
    enabled: false,
    unit: 'backup.service',
    when: '*-*-* 03:00:00',
    next: '',
    last: '',
  },
];

const NEXT: Partial<Record<ServiceAction, Partial<Service>>> = {
  start: { state: 'running', said: 'running', age: 1, memory: 9_000_000 },
  restart: { state: 'running', said: 'running', age: 1, memory: 9_000_000 },
  stop: { state: 'stopped', said: 'dead', ...off },
  enable: { enabled: true },
  disable: { enabled: false },
  reset: { state: 'stopped', said: 'dead' },
};

mockAreas['services'] = {
  managers: () => ['systemd', 'supervisor', 'pm2'],
  list: ({ manager, root }) =>
    manager === 'supervisor' && !root
      ? mockFail('permission_denied', 'List services failed.', 'Try again with sudo.')
      : structuredClone(lists[manager as ServiceManager]),
  timers: () => timers,
  detail: ({ name }) => ({
    status: `● ${String(name)} - A service\n     Active: active (running)`,
    files: [
      { path: `/lib/systemd/system/${String(name)}`, text: '[Service]\nExecStart=/usr/sbin/app' },
      {
        path: `/etc/systemd/system/${String(name)}.d/limits.conf`,
        text: '[Service]\nLimitNOFILE=4096',
      },
    ],
  }),
  act: (request) => {
    requests.push(request);
    const { manager, action, names } = request as unknown as {
      manager: ServiceManager;
      action: ServiceAction;
      names: string[];
    };
    lists[manager] = lists[manager]
      .filter((entry) => action !== 'delete' || !names.includes(entry.id))
      .map((entry) => (names.includes(entry.id) ? { ...entry, ...NEXT[action] } : entry));
  },
};

const now = Date.now() / 1000;
let files: LogFile[] = [
  { path: '/var/log/nginx/access.log', size: 8_200_000, changed: now - 4, readable: false },
  { path: '/var/log/nginx/error.log', size: 18_000, changed: now - 7000, readable: false },
  { path: '/var/log/dpkg.log', size: 240_000, changed: now - 90_000, readable: true },
];

mockAreas['logs'] = {
  common: () => files,
  save: (request) => void requests.push(request),
  empty: (request) => {
    requests.push(request);
    files = files.map((file) => (file.path === request['path'] ? { ...file, size: 0 } : file));
  },
};

mockCommands['log'] = (_, request, { send, end }) => {
  requests.push(request);
  setTimeout(() => {
    if (request['what'] === 'search') {
      send('==> /var/log/nginx/access.log.2.gz <==\nGET /old 500\n');
      end({ exit: 0 });
    } else if (request['what'] === 'journal' && !request['root'])
      send('Hint: You are currently not seeing messages from other users and the system.\n');
    else
      send('2026-12-30T10:00:00+00:00 web app[1]: started\n2026-12-30T10:00:01 error: no disk\n');
  });
  return () => end({ exit: 130 });
};

Object.assign(window, { serviceRequests: requests });
