// Pretend network, disks, users, check-up, host settings and copies to other servers.
import { mockAreas } from './mock-core';
import { mockFail } from './mock-fail';
import { mockCommands } from './mock-streams';
import type { Account, Disks, Finding, HostInfo, LoginKey, LogSummary, UserSession } from './types';

const requests: Record<string, unknown>[] = [];
const GB = 1024 ** 3;

mockAreas['network'] = {
  look: () => ({
    addresses: ['eth0    UP    203.0.113.10/24 2001:db8:10:20:30:40:50:60/64'],
    routes: ['default via 203.0.113.1 dev eth0'],
    resolvers: ['nameserver 127.0.0.53', 'search example.com'],
  }),
};
mockCommands['network'] = (_, request, output) => {
  requests.push(request);
  const timer = setTimeout(() => {
    output.send(`${String(request['tool'])} to ${String(request['host'] ?? request['url'])}\r\n`);
    output.end({ exit: request['port'] === 1 ? 1 : 0 });
  }, 30);
  return () => clearTimeout(timer);
};

let packages = 0.8 * GB;
const disks = (root: boolean): Disks => ({
  mounts: [
    { device: '/dev/sda1', kind: 'ext4', folder: '/', size: 80 * GB, used: 74 * GB, options: 'rw' },
    {
      device: '/dev/mapper/storage-backups_of_everything',
      kind: 'xfs',
      folder: '/mnt/backups',
      size: 500 * GB,
      used: 120 * GB,
      options: 'ro,noatime',
    },
  ],
  swap: [{ name: '/swapfile', size: 2 * GB, used: 0.4 * GB }],
  held: root
    ? [{ pid: 812, program: 'nginx', path: '/var/log/nginx/access.log.1', size: 3 * GB }]
    : [],
  devices: 'NAME   SIZE TYPE FSTYPE MOUNTPOINT\nsda     80G disk\n└─sda1  80G part ext4   /',
  partitions: root ? 'Disk /dev/sda: 80 GiB' : '',
  fstab: null,
});
const large = (path: string, size: number, folder = false) => ({ path, size: size * GB, folder });
mockAreas['disks'] = {
  list: ({ root }) => disks(root as boolean),
  largest: ({ path, root }) =>
    path === '/'
      ? {
          inside: [large('/var', 41, true), large('/home', 12, true), large('/swapfile', 2)],
          files: [large('/var/lib/docker/overlay2/a-very-long-name-of-a-layer/diff/data.bin', 9)],
          hidden: !root,
        }
      : { inside: [large(`${path as string}/lib`, 30, true)], files: [], hidden: false },
  waste: () => [
    { what: 'packages', size: packages },
    { what: 'journal', size: 1.5 * GB },
    { what: 'logs', size: 0 },
  ],
  clean: ({ what }) => {
    if (what === 'packages') packages = 0;
    return null;
  },
};

const user = (name: string, uid: number, more: Partial<Account> = {}): Account => ({
  name,
  uid,
  home: `/home/${name}`,
  shell: '/bin/bash',
  groups: [],
  may_login: true,
  state: null,
  ...more,
});
let sessions: UserSession[] = [
  { pid: 100, user: 'deploy', terminal: '', from: '', since: Date.now() / 1000 - 60, own: true },
  {
    pid: 90,
    user: 'anna',
    terminal: 'pts/0',
    from: '198.51.100.20',
    since: Date.now() / 1000 - 7200,
    own: false,
  },
];
const key = (line: string): LoginKey => {
  const [kind = '', , ...comment] = line.split(' ');
  return { line, kind, comment: comment.join(' '), options: '' };
};
let keys = [key('ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIAnna anna@laptop')];
mockAreas['users'] = {
  list: ({ root }) => [
    user('root', 0, { home: '/root', state: root ? 'locked' : null }),
    user('www-data', 33, { home: '/var/www', shell: '/usr/sbin/nologin', may_login: false }),
    user('deploy', 1000, { groups: ['sudo', 'docker'], state: root ? 'open' : null }),
    user('anna', 1001, { state: root ? 'expired' : null }),
  ],
  sessions: () => sessions,
  end: ({ pid }) => {
    sessions = sessions.filter((session) => session.pid !== pid);
    return null;
  },
  logins: ({ root }) => ({
    good: 'anna     pts/0   198.51.100.20   Wed Jul  1 08:12   still logged in',
    failed: root ? 'admin    ssh     192.0.2.66      Wed Jul  1 03:33 - 03:33' : null,
  }),
  keys: () => keys,
  add_key: (request) => {
    const line = (request['key'] as string).trim();
    if (!line.startsWith('ssh-')) return mockFail('invalid_input', 'This is not a public key.');
    keys = [...keys, key(line)];
    return null;
  },
  remove_key: (request) => {
    keys = keys.filter((entry) => entry.line !== request['key']);
    return null;
  },
};

const finding = (level: Finding['level'], id: string, title: string, more: Partial<Finding>) => ({
  id,
  level,
  title,
  detail: '',
  lines: [],
  ...more,
});
let banned = ['192.0.2.66'];
mockAreas['security'] = {
  check: ({ root }) => [
    finding('good', 'root_login', 'root cannot log in through SSH', {}),
    finding('bad', 'secrets', 'Every user of the server can read these secrets', {
      detail: 'Take the rights of others away: chmod o-r.',
      lines: ['/srv/shop/current/storage/a/very/long/folder/of/a/project/.env'],
    }),
    finding('notice', 'passwords', 'SSH accepts passwords', { detail: 'Keys cannot be guessed.' }),
    ...(root
      ? []
      : [finding('unknown', 'firewall', 'Only root can tell whether there is a firewall', {})]),
  ],
  jails: () => [{ name: 'sshd', failed: 3, total: 412, banned }],
  ban: ({ address }) => {
    banned = [...banned, address as string];
    return null;
  },
  unban: ({ address }) => {
    banned = banned.filter((entry) => entry !== address);
    return null;
  },
};

const host: HostInfo = {
  name: 'web-eu',
  zone: 'Etc/UTC',
  zones: ['Asia/Kolkata', 'Etc/UTC', 'Europe/Berlin'],
  ahead: -95,
  synchronized: false,
  source: [],
};
mockAreas['host'] = {
  look: () => ({ ...host }),
  set_name: ({ name }) => {
    host.name = name as string;
    return null;
  },
  set_zone: ({ zone }) => {
    host.zone = zone as string;
    return null;
  },
  runtimes: () => [
    {
      name: 'node',
      version: 'v24.11.0',
      path: '/home/deploy/.nvm/versions/node/v24.11.0/bin/node',
    },
    { name: 'php', version: 'PHP 8.4.11 (cli)', path: '/usr/bin/php' },
  ],
};

const count = (name: string, times: number) => ({ name, count: times });
Object.assign((mockAreas['logs'] ??= {}), {
  summary: (): LogSummary => ({
    total: 18_402,
    other: 2,
    first: '01/Jul/2026:00:00:03',
    last: '01/Jul/2026:10:14:58',
    statuses: [count('200', 17_310), count('404', 1020), count('502', 72)],
    addresses: [count('198.51.100.20', 4031), count('2001:db8:10:20:30:40:50:60', 77)],
    paths: [count('/', 6020), count('/a/very/long/address/of/a/page/that/does/not/fit/here', 5)],
    broken: [count('/checkout', 72)],
    missing: [count('/wp-login.php', 990)],
  }),
});

mockAreas['sync'] = {
  compare: ({ names, delete: mirror }) => ({
    new: { count: 2, names: [`./${(names as string[])[0] ?? ''}`, './shop/new.txt'] },
    changed: { count: 1, names: ['./shop/index.php'] },
    extra: { count: mirror ? 1 : 0, names: mirror ? ['./shop/old.txt'] : [] },
    same: 40,
    bytes: 3_200_000,
    odd: 0,
  }),
};
mockCommands['sync'] = (_, request, output) => {
  requests.push(request);
  output.send('3 MB copied.\r\nDone.\r\n');
  queueMicrotask(() => output.end({ exit: 0 }));
  return () => undefined;
};

for (const area of ['disks', 'users', 'security', 'host']) {
  const handlers = mockAreas[area] ?? {};
  for (const name of [
    'clean',
    'end',
    'add_key',
    'remove_key',
    'ban',
    'unban',
    'set_name',
    'set_zone',
  ]) {
    const handle = handlers[name];
    if (handle)
      handlers[name] = (request, server) => {
        requests.push(request);
        return handle(request, server);
      };
  }
}
Object.assign(window, { toolRequests: requests });
