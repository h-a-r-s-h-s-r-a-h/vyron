// Pretend containers of a server.
import { mockAreas } from './mock-core';
import { mockFail } from './mock-fail';
import { mockCommands } from './mock-streams';
import type {
  Container,
  ContainerStats,
  DockerUsage,
  Image,
  Network,
  Stack,
  Volume,
} from './types';

type Request = Record<string, unknown>;
const requests: Request[] = [];

const ago = (hours: number) => new Date(Date.now() - hours * 3_600_000).toISOString();
const hash = (seed: number) => seed.toString(16).padStart(4, '0').repeat(16);

const container = (seed: number, name: string, change: Partial<Container> = {}): Container => ({
  id: hash(seed),
  name,
  image: 'nginx:1.29',
  image_id: hash(100),
  created: ago(seed * 7),
  state: 'running',
  health: null,
  exit: 0,
  out_of_memory: false,
  error: '',
  started: ago(3),
  finished: '0001-01-01T00:00:00Z',
  restarts: 0,
  ports: [],
  networks: ['bridge'],
  mounts: [],
  stack: null,
  service: null,
  restart_policy: 'no',
  memory_limit: 0,
  cpu_limit: 0,
  ...change,
});

const shop = (service: string, change: Partial<Container> = {}): Partial<Container> => ({
  stack: 'shop',
  service,
  networks: ['shop_default'],
  restart_policy: 'unless-stopped',
  ...change,
});

let containers: Container[] = [
  container(
    1,
    'shop-web-1',
    shop('web', {
      health: 'healthy',
      ports: [
        { inside: '80/tcp', address: '0.0.0.0', port: 8080 },
        { inside: '443/tcp', address: '127.0.0.1', port: 8443 },
      ],
      memory_limit: 512 * 1024 ** 2,
    }),
  ),
  container(
    2,
    'shop-db-1',
    shop('db', {
      image: 'postgres:18',
      image_id: hash(101),
      mounts: [
        {
          kind: 'volume',
          name: 'shop_data',
          source: '/var/lib/docker/volumes/shop_data/_data',
          target: '/var/lib/postgresql',
          writable: true,
        },
      ],
    }),
  ),
  container(3, 'shop-migrate-1', shop('migrate', { state: 'exited', restart_policy: 'no' })),
  container(4, 'worker-with-a-rather-long-name-that-somebody-chose', {
    image: 'registry.example.com/a-team/with/a/long/path/worker:2026.12.30-build.4711',
    image_id: hash(102),
    state: 'restarting',
    exit: 1,
    restarts: 41,
    restart_policy: 'always',
  }),
  container(5, 'old-cache', { image: 'redis:8', image_id: hash(103), state: 'exited', exit: 137 }),
];
const stacks = (): Stack[] => {
  const own = containers.filter((entry) => entry.stack === 'shop');
  if (!own.length) return [];
  const up = own.filter((entry) => entry.state === 'running').length;
  return [
    {
      name: 'shop',
      folder: '/home/deploy/site',
      files: ['/home/deploy/site/docker-compose.yml'],
      env_files: [],
      state: up === 0 ? 'stopped' : up === 2 ? 'running' : 'partly',
    },
  ];
};

let images: Image[] = [
  { id: hash(100), repository: 'nginx', tag: '1.29', size: 1.9e8, created: '' },
  { id: hash(101), repository: 'postgres', tag: '18', size: 4.6e8, created: '' },
  {
    id: hash(102),
    repository: 'registry.example.com/a-team/with/a/long/path/worker',
    tag: '2026.12.30-build.4711',
    size: 1.2e9,
    created: '',
  },
  { id: hash(104), repository: null, tag: null, size: 8e7, created: '' },
].map((image, index) => ({
  ...image,
  created: `${ago(index * 90 + 5)
    .slice(0, 19)
    .replace('T', ' ')} +0000 UTC`,
}));

let volumes: Volume[] = ['shop_data', 'left-over'].map((name) => ({
  name,
  driver: 'local',
  folder: `/var/lib/docker/volumes/${name}/_data`,
  created: ago(400),
  stack: name.startsWith('shop') ? 'shop' : null,
}));
let networks: Network[] = ['bridge', 'host', 'shop_default'].map((name, index) => ({
  id: hash(200 + index),
  name,
  driver: name === 'host' ? 'host' : 'bridge',
  subnets: name === 'host' ? [] : [`172.${17 + index}.0.0/16`],
  internal: false,
  stack: name.startsWith('shop') ? 'shop' : null,
}));

const usage: DockerUsage[] = [
  { kind: 'Images', total: 4, active: 3, size: 1.93e9, reclaimable: 8e7 },
  { kind: 'Containers', total: 5, active: 2, size: 1.2e6, reclaimable: 2e5 },
  { kind: 'Local Volumes', total: 2, active: 1, size: 3.1e9, reclaimable: 1.4e8 },
  { kind: 'Build Cache', total: 12, active: 0, size: 7e8, reclaimable: 7e8 },
];

const change = (ids: unknown, to: (entry: Container) => Partial<Container>) => {
  containers = containers.map((entry) =>
    (ids as string[]).includes(entry.id) || (ids as string[]).includes(entry.name)
      ? { ...entry, ...to(entry) }
      : entry,
  );
};

/** Set by tests: this user may not use Docker without sudo. */
let refuse = false;

const answers: Record<string, (request: Request) => unknown> = {
  list: () => ({ containers, stacks: stacks() }),
  stats: () =>
    containers
      .filter((entry) => entry.state === 'running')
      .map((entry, index): ContainerStats => ({
        id: entry.id,
        cpu: 1.4 + index * 11,
        memory: 8.1e7 * (index + 1),
        memory_limit: entry.memory_limit || 1.6e10,
        received: 1.2e6,
        sent: 3.4e7,
        read: 0,
        written: 5e6,
        processes: 5,
      })),
  images: () => images,
  volumes: () => volumes,
  networks: () => networks,
  usage: () => usage,
  volume_sizes: () => volumes.map((volume, index) => [volume.name, index ? 1.4e8 : 3e9]),
  find_stacks: () => ['/home/deploy/site/docker-compose.yml', '/opt/monitoring/compose.yaml'],
  inspect: ({ kind, id }) =>
    kind === 'container'
      ? {
          Id: id,
          Config: {
            Env: ['PATH=/usr/bin', 'DB_PASSWORD=<i>s3cret</i>'],
            Cmd: ['nginx', '-g', 'daemon off;'],
          },
        }
      : { Id: id },
  top: () => ({
    titles: ['PID', 'USER', 'COMMAND'],
    rows: [['1', 'root', 'nginx: master process nginx -g daemon off;']],
  }),
  validate: ({ text }) =>
    (text as string).includes('imag:')
      ? "services.web additional properties 'imag' not allowed"
      : null,
  act: ({ action, ids }) => {
    change(ids, () =>
      action === 'stop' || action === 'kill'
        ? { state: 'exited', exit: 143, health: null }
        : { state: action === 'pause' ? 'paused' : 'running', exit: 0 },
    );
  },
  remove: ({ kind, ids, force }) => {
    const gone = ids as string[];
    if (kind === 'image')
      images = images.filter(
        (image) =>
          !gone.includes(`${image.repository ?? ''}:${image.tag ?? ''}`) &&
          !gone.includes(image.id),
      );
    else if (kind === 'volume') volumes = volumes.filter((volume) => !gone.includes(volume.name));
    else if (kind === 'network') networks = networks.filter((entry) => !gone.includes(entry.name));
    else {
      if (
        !force &&
        containers.some((entry) => gone.includes(entry.id) && entry.state === 'running')
      )
        mockFail('remote', 'Remove failed.');
      containers = containers.filter((entry) => !gone.includes(entry.id));
    }
  },
  rename: ({ id, name }) => {
    if (!/^[\w][\w.-]*$/.test(name as string))
      mockFail('invalid_input', 'A name starts with a letter or digit.');
    change([id], () => ({ name: name as string }));
  },
  update: ({ id, policy, memory, cpus }) =>
    change([id], () => ({
      restart_policy: (policy as string).replaceAll('_', '-'),
      memory_limit: ((memory as number | null) ?? 0) * 1024 ** 2,
      cpu_limit: ((cpus as number | null) ?? 0) / 100,
    })),
  create: ({ kind, name }) => {
    if (kind === 'volume')
      volumes = [...volumes, { ...(volumes[0] as Volume), name: name as string, stack: null }];
    else
      networks = [
        ...networks,
        { ...(networks[0] as Network), id: hash(999), name: name as string },
      ];
  },
  connect: ({ network, id, on }) =>
    change([id], (entry) => ({
      networks: on
        ? [...entry.networks, network as string]
        : entry.networks.filter((name) => name !== network),
    })),
  prune: () => 8e7,
  copy: () => null,
  save_logs: () => 1234,
};

const QUIET = ['list', 'stats', 'images', 'volumes', 'networks', 'usage', 'top', 'inspect'];
mockAreas['docker'] = Object.fromEntries(
  Object.entries(answers).map(([name, answer]) => [
    name,
    (request: Request) => {
      if (!QUIET.includes(name)) requests.push(request);
      if (refuse && request['root'] !== true)
        mockFail('permission_denied', 'This user may not use Docker.');
      return answer(request);
    },
  ]),
);

const LINES = [
  '2026-12-30T10:00:00 info  listening on :3000',
  '10.0.0.7 - - [30/Dec/2026] "GET /shop?q=<b>x</b> HTTP/1.1" 200 512',
  '2026-12-30T10:00:01 WARN  slow query (812 ms)',
  '10.0.0.7 - - [30/Dec/2026] "POST /order HTTP/1.1" 502 12',
  '\x1b[31mERROR\x1b[0m connection to shop-db-1 refused',
];

let flood: ((lines: number) => void) | undefined;

mockCommands['docker'] = (_, request, { send, end }) => {
  requests.push(request);
  const { what, task, follow } = request;
  if (what === 'logs' || what === 'events' || task === 'logs') {
    let count = LINES.length;
    setTimeout(() => {
      send(`${LINES.join('\n')}\n`);
      if (follow === false) end({ exit: 0 });
    });
    flood = (lines) => {
      let text = '';
      for (let index = 0; index < lines; index += 1) text += `line ${(count += 1)}\n`;
      send(text);
    };
    return () => end({ exit: 130 });
  }
  const services = (request['services'] ?? []) as string[];
  const timer = setTimeout(() => {
    send(` Container shop-web-1  ${String(task ?? what)}\n`);
    const own = containers.filter(
      (entry) =>
        entry.stack === 'shop' && (!services.length || services.includes(entry.service ?? '')),
    );
    if (task === 'down' || task === 'down_with_volumes')
      containers = containers.filter((entry) => entry.stack !== 'shop');
    if (task === 'stop')
      change(
        own.map((entry) => entry.id),
        () => ({ state: 'exited', health: null }),
      );
    if (task === 'up')
      change(
        own.filter((entry) => entry.service !== 'migrate').map((entry) => entry.id),
        () => ({ state: 'running' }),
      );
    end({ exit: 0 });
  }, 50);
  return () => {
    clearTimeout(timer);
    end({ exit: 130 });
  };
};
mockCommands['container_shell'] = (_, request, { send, end }) => {
  requests.push(request);
  setTimeout(() => send('/ # '));
  return () => end({ exit: 0 });
};

Object.assign(window, {
  dockerRequests: requests,
  refuseDocker: () => (refuse = true),
  floodLog: (lines: number) => flood?.(lines),
});
