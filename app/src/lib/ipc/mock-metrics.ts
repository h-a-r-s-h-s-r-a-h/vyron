// Pretend values, programs and ports of a server.
import { emit, mockAreas } from './mock-core';
import { mockFail } from './mock-fail';
import type {
  AlertRule,
  Facts,
  MetricPoint,
  Port,
  Process,
  ProcessDetail,
  Sample,
  Spike,
  SpikeDetail,
} from './types';

const rule = (metric: AlertRule['metric'], on: boolean, warn: number, critical: number) => ({
  metric,
  on,
  warn,
  critical,
  clear: warn - 5,
  seconds: 0,
});
export const mockAlerts: AlertRule[] = [
  rule('cpu', true, 90, 98),
  rule('memory', true, 90, 97),
  rule('swap', false, 80, 95),
  rule('waiting', false, 40, 70),
  rule('disk', true, 90, 97),
  rule('inodes', true, 90, 97),
  { ...rule('killed', true, 5, 5), warn: 1, critical: 1, clear: 0 },
];

const GB = 1024 ** 3;
const now = () => Math.floor(Date.now() / 1000);
const wave = (time: number, length: number, low: number, high: number) =>
  low + ((Math.sin(time / length) + Math.sin(time / (length / 3.7)) / 2 + 1.5) / 3) * (high - low);

const point = (time: number): MetricPoint => ({
  time,
  cpu: wave(time, 90, 12, 70),
  memory: wave(time, 400, 52, 61),
  read: wave(time, 60, 0, 9e6),
  written: wave(time, 45, 1e5, 2.4e7),
  received: wave(time, 70, 2e4, 3e6),
  sent: wave(time, 50, 1e5, 8e6),
});

let samples = 0;
const sample = (): Sample => {
  samples += 1;
  const time = now();
  const at = point(time);
  return {
    time,
    uptime: 3_456_789,
    cpu: {
      total: at.cpu,
      user: at.cpu * 0.7,
      system: at.cpu * 0.3,
      waiting: 2.4,
      steal: 0.3,
      interrupts: 0.2,
      cores: [at.cpu, at.cpu * 0.6, at.cpu * 1.3, at.cpu * 0.4],
      running: 3,
      blocked: 0,
    },
    load: [1.42, 1.1, 0.87],
    memory: {
      total: 16 * GB,
      used: (16 * GB * at.memory) / 100,
      cached: 5.1 * GB,
      available: (16 * GB * (100 - at.memory)) / 100,
      percent: at.memory,
      swap_total: 2 * GB,
      swap_used: 0.3 * GB,
      swap_percent: 15,
      swap_in: 0,
      swap_out: 40960,
      dirty: 2.1e6,
      committed: 12 * GB,
    },
    read: at.read,
    written: at.written,
    received: at.received,
    sent: at.sent,
    disks: [{ name: 'nvme0n1', read: at.read, written: at.written, busy: 12.5, wait: 0.8 }],
    cards: [
      { name: 'eth0', received: at.received, sent: at.sent, errors: 0, drops: 12, counted: true },
      { name: 'docker0', received: 2e4, sent: 1e4, errors: 0, drops: 0, counted: false },
    ],
    mounts: [
      mount('/', 200, 88, null),
      mount('/var/lib/a-rather-long-mount-point/with/several/folders', 500, 467, 31),
    ],
    pressure: [3.1, 0, 0.4],
    killed: 1,
    open_files: null,
    processes: { used: 412, max: 4_194_304 },
    connections: { used: 1834, max: 262_144 },
    resent: 0.2,
    refused: 0,
    zombies: 1,
    stuck: 0,
    raids: [{ name: 'md0', level: 'raid1', disks: '[UU]', healthy: true, activity: null }],
  };
};

const mount = (path: string, size: number, used: number, hours: number | null) => ({
  path,
  device: '/dev/nvme0n1p1',
  kind: 'ext4',
  size: size * GB,
  used: used * GB,
  available: (size - used) * GB,
  percent: (used / size) * 100,
  inodes: 1e7,
  inodes_used: 1.2e6,
  hours_left: hours,
});

let spikes: Spike[] = [
  {
    id: 2,
    server: 'web',
    metric: 'cpu',
    subject: '',
    level: 'critical',
    time: now() - 900,
    seconds: 95,
    peak: 99.2,
  },
  {
    id: 1,
    server: 'web',
    metric: 'killed',
    subject: '',
    level: 'critical',
    time: now() - 90_000,
    seconds: 0,
    peak: 1,
  },
];

const facts: Facts = {
  addresses: ['203.0.113.7', '10.0.0.4', '2001:db8::7'],
  users: ['deploy   pts/0        2026-12-30 09:12 (198.51.100.4)'],
  updates: 14,
  security: 3,
  reboot: true,
  failed_units: ['backup.service'],
  certificates: [{ name: 'shop.example.com', expires: Date.now() / 1000 + 9.5 * 86_400 }],
};

let programs: Process[] = [];
const add = (pid: number, name: string, command: string, more: Partial<Process> = {}) =>
  programs.push({
    pid,
    parent: 1,
    name,
    command,
    user: 'deploy',
    state: 'S',
    cpu: 0,
    memory: 1.2e7,
    memory_percent: 0.1,
    age: 86_400 * 3,
    start: pid * 10,
    nice: 0,
    threads: 1,
    own: false,
    ...more,
  });
add(1, 'systemd', '/sbin/init', { user: 'root' });
add(812, 'nginx', 'nginx: master process /usr/sbin/nginx', { user: 'root' });
add(813, 'nginx', 'nginx: worker process', { user: 'www-data', cpu: 4.2, memory: 3.1e7 });
add(900, 'sshd-session', 'sshd-session: deploy', { own: true });
add(
  2204,
  'node',
  'node /home/deploy/api/dist/server.js --port 3000 --title <b>api</b> --with-a-long-list-of-options',
  { cpu: 87.4, memory: 5.4e8, threads: 11, state: 'R' },
);
add(2300, 'defunct', '[defunct]', { state: 'Z', parent: 2204 });
for (let n = 0; n < 400; n++) add(5000 + n, 'worker', `worker --queue ${n}`);

const ports = (root: boolean): Port[] => [
  {
    protocol: 'tcp',
    address: '0.0.0.0',
    port: 80,
    listeners: root ? [{ pid: 812, name: 'nginx' }] : [],
  },
  { protocol: 'tcp', address: '127.0.0.1', port: 3000, listeners: [{ pid: 2204, name: 'node' }] },
  { protocol: 'udp', address: '::', port: 123, listeners: [] },
];

const requests: Record<string, unknown>[] = [];

mockAreas['metrics'] = {
  sample: () => sample(),
  history: () => ({
    points: Array.from({ length: 700 }, (_, n) => point(now() - 1400 + n * 2)),
    sample: null,
  }),
  facts: () => facts,
  spikes: () => spikes,
  spike: ({ id }): SpikeDetail | null =>
    id === 1
      ? null
      : {
          processes: programs
            .toSorted((a, b) => b.cpu - a.cpu)
            .slice(0, 3)
            .map(({ pid, user, cpu, memory, command }) => ({ pid, user, cpu, memory, command })),
          log: '2026-12-30T09:12:11+0000 web-eu kernel: CPU3: Package temperature above threshold',
        },
  clear_spikes: () => {
    spikes = [];
  },
};

mockAreas['processes'] = {
  list: () => programs,
  detail: ({ pid, root }): ProcessDetail => {
    const mine = programs.find((entry) => entry.pid === pid)?.user === 'deploy' || root;
    return {
      folder: mine ? '/home/deploy/api' : null,
      program: mine ? '/usr/bin/node' : null,
      open_files: mine ? 42 : null,
      max_open_files: '1024',
      limits: ['Max open files 1024 4096 files'],
      service: 'api.service',
      environment: mine ? ['DB_PASSWORD', 'PATH'] : [],
    };
  },
  signal: (request) => {
    requests.push(request);
    if (!programs.some((entry) => entry.pid === request['pid']))
      mockFail('not_found', 'This program has already ended.');
    programs = programs.filter((entry) => entry.pid !== request['pid']);
  },
  renice: (request) => void requests.push(request),
  ports: ({ root }) => ports(root === true),
};

Object.assign(window, {
  processRequests: requests,
  metricSamples: () => samples,
  spikeOn: (server: string, change: Partial<Spike> = {}) => {
    const spike: Spike = {
      id: 10,
      server,
      metric: 'memory',
      subject: '',
      level: 'warn',
      time: now() - 20,
      seconds: null,
      peak: 93,
      ...change,
    };
    spikes = [spike, ...spikes.filter((entry) => entry.id !== spike.id)];
    emit({ event: 'spike', spike });
  },
});
