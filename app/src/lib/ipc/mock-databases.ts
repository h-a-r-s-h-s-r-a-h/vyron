// Pretend tunnels and databases of a server.
import { emit, mockAreas } from './mock-core';
import { mockFail } from './mock-fail';
import { mockCommands } from './mock-streams';
import type { Database, DatabaseList, Tunnel, TunnelView } from './types';

const requests: Record<string, unknown>[] = [];
let count = 40_000;

/** The shell would show a window. */
export const mockAdminer = (id: number) => void requests.push({ do: 'window', id });

const live = (port: number, connections = 0): TunnelView['running'] => ({
  port,
  waiting: false,
  connections,
  total: connections,
  error: null,
});
let tunnels: TunnelView[] = [
  {
    id: 't1',
    server: 'web',
    name: 'Shop admin',
    route: { kind: 'local', local_port: 8081, host: '127.0.0.1', port: 8080 },
    auto_start: true,
    web: true,
    saved: true,
    running: live(8081, 3),
  },
  {
    id: 't2',
    server: 'web',
    name: 'Webhook for testing',
    route: { kind: 'remote', remote_port: 9000, everywhere: false, host: '127.0.0.1', port: 3000 },
    auto_start: false,
    web: false,
    saved: true,
    running: null,
  },
  {
    id: 't3',
    server: 'web',
    name: 'Office network',
    route: { kind: 'socks', local_port: 1080 },
    auto_start: false,
    web: false,
    saved: true,
    running: null,
  },
];

mockAreas['tunnels'] = {
  list: () => tunnels,
  save: (request) => {
    requests.push(request);
    const tunnel = request['tunnel'] as Tunnel;
    const id = tunnel.id || `t${(count += 1)}`;
    const next = { ...tunnel, id, saved: true, running: null };
    tunnels = tunnel.id ? tunnels.map((old) => (old.id === id ? next : old)) : [...tunnels, next];
    return id;
  },
  delete: ({ id }) => void (tunnels = tunnels.filter((tunnel) => tunnel.id !== id)),
  start: ({ id }) => {
    const target = tunnels.find((tunnel) => tunnel.id === id);
    if (target?.route.kind === 'local' && target.route.local_port === 80)
      mockFail('local_io', 'Port 80 of this computer is already used.', 'Choose another port.');
    tunnels = tunnels.map((tunnel) =>
      tunnel.id === id
        ? {
            ...tunnel,
            running: live(
              (tunnel.route.kind === 'remote'
                ? tunnel.route.remote_port
                : tunnel.route.local_port) || (count += 1),
            ),
          }
        : tunnel,
    );
  },
  stop: ({ id }) =>
    void (tunnels = tunnels.map((tunnel) =>
      tunnel.id === id ? { ...tunnel, running: null } : tunnel,
    )),
  open: (request) => {
    requests.push(request);
    return (count += 1);
  },
};

const databases: DatabaseList = {
  found: [
    { engine: 'mysql', container: '', image: '', host: '127.0.0.1', port: 3306 },
    {
      engine: 'postgres',
      container: 'shop-db-1',
      image: 'postgres:18',
      host: '172.18.0.2',
      port: 5432,
    },
    { engine: 'redis', container: 'old-cache', image: 'redis:8', host: '172.18.0.3', port: 6379 },
  ],
  refused: null,
  saved: [],
  open: [],
};

mockAreas['databases'] = {
  list: () => structuredClone(databases),
  save: ({ database }) => {
    const next = structuredClone(database) as Database;
    if (next.login.kind === 'password' && next.login.password) next.login.password = true;
    const old = databases.saved.findIndex((entry) => entry.id === next.id);
    if (old >= 0) databases.saved[old] = next;
    else databases.saved.push({ ...next, id: `d${(count += 1)}` });
    return next.id;
  },
  forget: ({ id }) =>
    void (databases.saved = databases.saved.filter((database) => database.id !== id)),
  info: ({ database }) => {
    const { login, engine } = database as Database;
    if (login.kind === 'password' && login.password === 'wrong')
      mockFail(
        'auth_failed',
        'The database did not accept the login.',
        'Check the user and the password under "Login".',
      );
    return {
      version: engine === 'mysql' ? '11.8.3-MariaDB' : '18.1',
      uptime: 777_600,
      connections: 7,
      most_connections: 100,
      databases:
        engine === 'redis'
          ? [{ name: 'db0, 214 keys', bytes: null }]
          : [
              { name: 'shop', bytes: 48_500_000 },
              { name: 'blog', bytes: 2_300_000 },
              { name: 'private', bytes: null },
            ],
    };
  },
  open: (request) => {
    requests.push(request);
    const { login } = request['database'] as Database;
    if (login.kind === 'password' && !login.password)
      mockFail('auth_failed', 'The database did not accept the login.');
    const id = (count += 1);
    const title = `${(request['database'] as Database).name} on web-eu`;
    databases.open.push({ id, title });
    return { id, title };
  },
  close: ({ id }) => {
    requests.push({ do: 'close', id });
    databases.open = databases.open.filter((window) => window.id !== id);
    emit({ event: 'adminer_closed', id: id as number });
  },
};

mockCommands['database'] = (_, request, { send, end }) => {
  requests.push(request);
  send('\r12.4 MB received');
  const timer = setTimeout(() => {
    send(request['task'] === 'backup' ? '\r48.5 MB saved.\n' : '\rRestored.\n');
    end({ exit: 0 });
  }, 60);
  return () => {
    clearTimeout(timer);
    end({ exit: null });
  };
};

Object.assign(window, {
  databaseRequests: requests,
  refuseDatabaseContainers: () => {
    databases.refused = 'permission denied';
    databases.found = databases.found.filter((entry) => !entry.container);
  },
});
