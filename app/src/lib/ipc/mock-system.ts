// Pretend web servers, cron, firewall, updates and snippets of a server.
import { appRequests, mockAreas, mockSnippets } from './mock-core';
import { mockFail } from './mock-fail';
import { mockCommands } from './mock-streams';
import type {
  Certificate,
  CronJob,
  FirewallRule,
  FirewallVerdict,
  PackageUpdate,
  Snippet,
  WebServer,
} from './types';

const requests: Record<string, unknown>[] = [];
const wrong = new URLSearchParams(location.search).get('system') === 'wrong';

const web: WebServer[] = [
  {
    kind: 'nginx',
    version: '1.28.0',
    sites: [
      {
        path: '/etc/nginx/sites-available/shop',
        enabled: true,
        switchable: true,
        names: ['shop.example.com', 'www.shop.example.com'],
        listens: ['80', '443 ssl'],
      },
      {
        path: '/etc/nginx/sites-available/old-shop-with-a-very-long-name-from-years-ago',
        enabled: false,
        switchable: true,
        names: ['old.example.com'],
        listens: ['80'],
      },
    ],
    files: ['/etc/nginx/nginx.conf'],
    certificates: ['/etc/letsencrypt/live/shop.example.com/fullchain.pem'],
  },
  {
    kind: 'php',
    version: '8.4.11',
    sites: [],
    files: ['/etc/php/8.4/fpm/pool.d/www.conf'],
    certificates: [],
  },
  { kind: 'ssh', version: '10.0', sites: [], files: ['/etc/ssh/sshd_config'], certificates: [] },
];

const certificate = (name: string, days: number): Certificate => ({
  path: `/etc/letsencrypt/live/${name}/fullchain.pem`,
  names: [name],
  issuer: "Let's Encrypt R13",
  expires: Date.now() / 1000 + (days + 0.5) * 86_400,
  certbot: true,
  problem: '',
});

mockAreas['web'] = {
  list: () => structuredClone(web),
  test: () =>
    wrong
      ? mockFail(
          'test_failed',
          'The configuration of nginx is not right.',
          'Nothing was reloaded.',
          'nginx: [emerg] unknown directive "servr_name" in /etc/nginx/sites-enabled/shop:4',
        )
      : null,
  show: () => 'http {\n    server {\n        server_name shop.example.com;\n    }\n}\n',
  switch: ({ path, on }) => {
    for (const { sites } of web)
      for (const site of sites) if (site.path === path) site.enabled = on as boolean;
    return null;
  },
  certificates: () => [certificate('api.example.com', 71), certificate('shop.example.com', 9)],
  served: ({ host }) => ({
    ...certificate(host as string, 1),
    path: 'served',
    certbot: false,
    problem: 'It is not for this name.',
  }),
};

let crontab = '# Backups\n0 3 * * * /srv/shop/backup.sh --all\n#*/5 * * * * /usr/bin/true';

const WORDS: Record<string, string> = {
  '0 3 * * *': 'At 03:00 every day',
  '*/5 * * * *': 'Every 5 minutes',
};
const explain = (schedule: string) =>
  schedule === '@reboot' || schedule.trim().split(/\s+/).length === 5
    ? { words: WORDS[schedule] ?? `On ${schedule}`, next: ['2026-07-02 03:00', '2026-07-03 03:00'] }
    : mockFail('invalid_input', 'A schedule has five parts.');

const jobs = (text: string): CronJob[] =>
  text.split('\n').flatMap((entry, line) => {
    const found = /^(#?)((?:[\d*/,-]+ ){4}[\d*/,-]+) (.+)$/.exec(entry);
    if (!found) return [];
    const [, off, schedule = '', command = ''] = found;
    return [{ line, schedule, user: '', command, enabled: !off, ...explain(schedule) }];
  });

mockAreas['cron'] = {
  list: ({ root }) => {
    const text = root ? '' : crontab;
    return {
      text,
      jobs: jobs(text),
      now: '2026-07-01 10:15',
      zone: 'UTC',
      files: [
        {
          path: '/etc/cron.d/certbot',
          jobs: jobs('0 3 * * * certbot -q renew').map((job) => ({ ...job, user: 'root' })),
        },
      ],
    };
  },
  explain: ({ schedule }) => explain(schedule as string),
  save: ({ text }) => {
    if ((text as string).includes('nonsense'))
      return mockFail('invalid_input', 'Line 2 is not a job.', 'Nothing was saved.');
    crontab = text as string;
    return null;
  },
};

const rule = (id: string, verdict: FirewallVerdict, port: string, opens: string[] = []) => ({
  id,
  verdict,
  incoming: true,
  port,
  protocol: 'tcp',
  from: '',
  to: '',
  comment: '',
  opens,
});
let active = false;
let rules: FirewallRule[] = [
  rule('1', 'allow', '443', ['nginx']),
  { ...rule('2', 'deny', '5432', ['postgres']), from: '203.0.113.0/24', comment: 'Old office' },
];

mockAreas['firewall'] = {
  status: ({ raw }) => ({
    tool: 'ufw',
    active,
    default: 'deny',
    rules: structuredClone(rules),
    login: { from: '198.51.100.7', port: 22 },
    admitted: rules.some((entry) => entry.port === '22'),
    raw: raw ? '-P INPUT DROP\n-A INPUT -p tcp --dport 443 -j ACCEPT' : '',
  }),
  add: ({ verdict, port, from }) => {
    if (!/^\d+(:\d+)?$/.test(port as string))
      return mockFail('invalid_input', 'That is not a port.');
    rules = [
      ...rules,
      {
        ...rule(String(rules.length + 1), verdict as FirewallVerdict, port as string),
        from: from as string,
      },
    ];
    return null;
  },
  delete: ({ id }) => {
    rules = rules.filter((entry) => entry.id !== id);
    return null;
  },
  enable: ({ allow_ssh }) => {
    if (allow_ssh) rules = [...rules, rule('9', 'allow', '22', ['sshd'])];
    active = true;
    return null;
  },
  disable: () => {
    active = false;
    return null;
  },
};

const update = (name: string, from: string, to: string, security = false): PackageUpdate => ({
  name,
  from,
  to,
  security,
});

mockAreas['packages'] = {
  list: ({ root }) => ({
    manager: 'apt',
    read: Date.now() / 1000 - 7200,
    packages: [
      update('curl', '8.14.1-2', '8.14.1-2+deb13u1', true),
      update('openssl', '3.5.1-1', '3.5.1-1+deb13u2', true),
      update('linux-image-amd64-signed-template', '6.12.38-1', '6.12.41-1'),
      update('vim', '2:9.1.1230-1', '2:9.1.1230-2'),
    ],
    knows_security: true,
    automatic: false,
    reboot: true,
    restarts: root ? ['nginx.service'] : [],
    command: 'sudo apt-get upgrade',
  }),
  refresh: () => null,
  power: () => null,
};

const fill = (script: string, values: Record<string, string>, files: string[]) =>
  script.replace(/\{\{(\w+)(?:=(.*?))?\}\}/g, (_, name: string, fallback?: string) =>
    name === 'files' ? files.join(' ') : (values[name] ?? fallback ?? '/srv/shop'),
  );
interface Asked {
  snippet: Snippet;
  values: Record<string, string>;
  files: string[];
}
mockAreas['snippets'] = {
  expand: (request) => {
    const { snippet, values, files } = request as unknown as Asked;
    return fill(snippet.script, values, files);
  },
};

appRequests['save_snippet'] = ({ snippet }) => {
  const saved = snippet as Snippet;
  if (!saved.name.trim()) return mockFail('invalid_input', 'The snippet needs a name.');
  const id = saved.id || `snippet-${mockSnippets.saved.length + 1}`;
  mockSnippets.saved = [
    ...mockSnippets.saved.filter((entry) => entry.id !== id),
    { ...saved, id },
  ].sort((a, b) => a.name.localeCompare(b.name));
  return id;
};
appRequests['delete_snippet'] = ({ id }) => {
  mockSnippets.saved = mockSnippets.saved.filter((entry) => entry.id !== id);
  return null;
};
if (new URLSearchParams(location.search).has('snippets')) {
  const snippet = (id: string, name: string, script: string, more: Partial<Snippet> = {}) => ({
    id,
    name,
    script,
    description: '',
    server: null,
    folder: '',
    root: false,
    ...more,
  });
  mockSnippets.saved = [
    snippet('disk', 'Biggest folders', 'du -xh {{folder=/var}} | sort -h | tail -n {{lines=20}}', {
      description: 'What fills the disk',
    }),
    snippet('hash', 'Checksums', 'sha256sum {{files}}'),
    snippet('cache', 'Empty the cache of the shop', 'cd {{app}} && php artisan cache:clear', {
      root: true,
    }),
  ];
}

const answer =
  (text: (server: string, request: Record<string, unknown>) => string) =>
  (
    server: string,
    request: Record<string, unknown>,
    output: Parameters<(typeof mockCommands)[string]>[2],
  ) => {
    requests.push({ server, ...request });
    const timer = setTimeout(() => {
      output.send(`${text(server, request)}\r\n`);
      output.end({ exit: 0 });
    }, 50);
    return () => clearTimeout(timer);
  };
mockCommands['snippet'] = answer((server, request) => {
  const { snippet, values, files } = request as unknown as Asked;
  return `${server}: ${fill(snippet.script, values, files)}`;
});
mockCommands['cron_job'] = answer((_, { line }) => `ran line ${String(line)}`);
mockCommands['certificates'] = answer(() => 'Congratulations, all simulated renewals succeeded');

for (const area of ['web', 'cron', 'firewall', 'packages']) {
  const handlers = mockAreas[area] ?? {};
  for (const [name, handle] of Object.entries(handlers))
    handlers[name] = (request, server) => {
      if (!['list', 'explain', 'status', 'certificates'].includes(name))
        requests.push({ ...request });
      return handle(request, server);
    };
}
Object.assign(window, { systemRequests: requests });
