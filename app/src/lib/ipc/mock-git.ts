// A pretend repository in /home/deploy/site that remembers what was done to it.
import { mockAreas, rememberChoice } from './mock-core';
import { mockFail } from './mock-fail';
import { put } from './mock-files';
import { mockCommands } from './mock-streams';
import type { GitBranch, GitCommit, GitFile, GitStatus } from './types';

const ROOT = '/home/deploy/site';
const NOW = Math.floor(Date.now() / 1000);

const commit = (n: number, subject: string, refs = ''): GitCommit => ({
  hash: `${n.toString(16).padStart(7, 'c')}${'0'.repeat(33)}`,
  short: n.toString(16).padStart(7, 'c'),
  author: 'Ada Example',
  time: NOW - (100 - n) * 7200,
  refs,
  subject,
});

const incoming = [
  commit(99, 'Fix the total of the cart when a coupon is removed', 'origin/main'),
  commit(98, 'Update translations'),
];
let log = Array.from({ length: 47 }, (_, n) => commit(90 - n, `Change number ${90 - n}`));

let branches: GitBranch[] = [
  ['main', false],
  ['staging', false],
  ['origin/main', true],
  ['origin/feature/a-very-long-branch-name-for-the-new-checkout-page', true],
  ['origin/feature/login', true],
].map(([name, remote], index) => ({
  name: name as string,
  remote: remote as boolean,
  current: index === 0,
  upstream: remote ? '' : `origin/${name as string}`,
  track: index === 0 ? 'behind 2' : '',
  time: NOW - index * 90000,
  subject: 'Update translations',
}));

const file = (path: string, state: string): GitFile => ({
  path,
  from: null,
  state,
  conflict: state === 'UU',
});

const status: GitStatus = {
  root: ROOT,
  branch: 'main',
  head: log[0] ?? null,
  described: 'v2.3.0-4-gccccc5a',
  upstream: 'origin/main',
  ahead: 0,
  behind: 2,
  files: [file('docker-compose.yml', ' M'), file('notes.txt', '??')],
  remote: { url: 'git@github.com:example/site.git', host: 'github.com', has_password: false },
  stashes: 0,
  unfinished: null,
};
let head = status.head;
let trusted = true;
let stashed: GitFile[] = [];
/** What the next network action fails with. */
let failure: [string, string] | undefined;
const asked: Record<string, unknown>[] = [];

const move = (to: GitCommit | null) => (status.head = head = to);
const within = (path: string) => path === ROOT || path.startsWith(`${ROOT}/`);
const DIFF = `diff --git a/docker-compose.yml b/docker-compose.yml
index 1111111..2222222 100644
--- a/docker-compose.yml
+++ b/docker-compose.yml
@@ -1,3 +1,4 @@
 services:
   web:
-    image: nginx
+    image: nginx:1.29
+    restart: always
`;

mockAreas['git'] = {
  status: ({ path }) => {
    if (!within(path as string)) return null;
    if (!trusted)
      mockFail(
        'git_ownership',
        'This folder belongs to another user, so git refuses to use it.',
        'Tell git to trust this folder if you know who made it.',
      );
    return { ...status, stashes: stashed.length ? 1 : 0 };
  },
  trust: () => void (trusted = true),
  branches: () => branches,
  tags: () => [
    { name: 'v2.3.0', time: NOW - 900000, subject: 'Release 2.3.0' },
    { name: 'v2.2.0', time: NOW - 9000000, subject: 'Release 2.2.0' },
  ],
  stashes: () =>
    stashed.length
      ? [{ name: 'stash@{0}', hash: 'ccccc5a', time: NOW, subject: 'WIP on main' }]
      : [],
  reflog: () => [
    { name: 'HEAD@{0}', hash: log[0]?.short, time: NOW, subject: 'pull --ff-only: Fast-forward' },
    { name: 'HEAD@{1}', hash: 'ccccc5a', time: NOW - 9000, subject: 'commit: Change number 90' },
  ],
  log: ({ skip, file: only }) => (only ? log.slice(0, 2) : log.slice(skip as number)).slice(0, 30),
  incoming: () => ({ commits: incoming, files: '' }),
  compare: ({ to }) => {
    if (to === 'nowhere') mockFail('remote', 'Compare versions failed.');
    return status.behind || to !== 'origin/main'
      ? {
          commits: incoming,
          files:
            ' src/cart.php | 12 ++++++------\n 1 file changed, 6 insertions(+), 6 deletions(-)',
        }
      : { commits: [], files: '' };
  },
  show: ({ commit: hash }) => `Message of ${(hash as string).slice(0, 7)}\n\n${DIFF}`,
  diff: ({ file: path }) => DIFF.replaceAll('docker-compose.yml', path as string),
  blame: () => [
    { short: 'ccccc5a', author: 'Ada Example', time: NOW - 90000, text: 'services:' },
    { short: 'ccccc5a', author: 'Ada Example', time: NOW - 90000, text: '  web:' },
    { short: 'ccccc42', author: 'Bo Example', time: NOW - 9000, text: '    image: nginx' },
  ],
  switch: ({ branch, remote }) => {
    const name = remote ? (branch as string).replace(/^origin\//, '') : (branch as string);
    if (remote)
      branches = [
        { ...(branches[0] as GitBranch), name, upstream: branch as string, track: '' },
        ...branches,
      ];
    branches = branches.map((entry) => ({ ...entry, current: entry.name === name }));
    Object.assign(status, { branch: name, upstream: `origin/${name}`, behind: 0 });
  },
  create_branch: ({ name }) => {
    if (/[\s~^:?*[]/.test(name as string)) mockFail('invalid_input', 'This is not a valid name.');
    branches = [
      { ...(branches[0] as GitBranch), name: name as string, upstream: '', track: '' },
      ...branches.map((entry) => ({ ...entry, current: false })),
    ];
    Object.assign(status, { branch: name, upstream: null, behind: 0 });
  },
  delete_branch: ({ name }) => void (branches = branches.filter((entry) => entry.name !== name)),
  check_out: ({ target }) =>
    void Object.assign(status, { branch: null, upstream: null, behind: 0, described: target }),
  stash: () => {
    stashed = status.files;
    status.files = [];
  },
  pop_stash: () => {
    status.files = stashed;
    stashed = [];
  },
  drop_stash: () => void (stashed = []),
  discard: ({ files }) => {
    status.files = status.files.filter((entry) => !(files as string[]).includes(entry.path));
  },
  clean_preview: () => status.files.filter(({ state }) => state === '??').map(({ path }) => path),
  clean: () => void (status.files = status.files.filter(({ state }) => state !== '??')),
  commit: ({ message, files }) => {
    status.files = status.files.filter((entry) => !(files as string[]).includes(entry.path));
    const made = commit(100, message as string);
    log = [made, ...log];
    move(made);
    status.ahead = 1;
  },
  reset: () => {
    log = log.filter((entry) => !incoming.includes(entry));
    move(log[0] ?? null);
    Object.assign(status, { behind: 2, files: [] });
  },
  revert: () => undefined,
  abort: () => void Object.assign(status, { unfinished: null, files: [] }),
  set_remote: ({ url }) =>
    void (status.remote = { url: url as string, host: 'github.com', has_password: false }),
};

mockCommands['git'] = (server, request, { send, end }) => {
  asked.push(request);
  const { do: action, path, account, name } = request as Record<string, string | null>;
  const place = action === 'clone' ? `${path ?? ''}/${name ?? ''}` : (path ?? '');
  rememberChoice({ server, path: place, account: account ?? null });
  send(`remote: Counting objects: 12, done.\n`);
  const timer = setTimeout(() => {
    if (failure) {
      const [code, message] = failure;
      failure = undefined;
      send(`fatal: ${message}\n`);
      const detail = `fatal: ${message}`;
      end({ error: { code, message, hint: 'This is what helps.', detail } });
      return;
    }
    send('Receiving objects:  50% (6/12)\rReceiving objects: 100% (12/12), done.\n');
    if (action === 'clone') put(`${place}/README.md`, '# Shop\n');
    if (action === 'pull' && status.behind) {
      log = [...incoming, ...log];
      move(incoming[0] ?? head);
      status.behind = 0;
    }
    end({ exit: 0 });
  }, 150);
  return () => {
    clearTimeout(timer);
    end({ error: { code: 'cancelled', message: 'Cancelled.' } });
  };
};

/** For tests. */
Object.assign(window, {
  gitRequests: () => asked,
  gitFailsWith: (code: string, message: string) => (failure = [code, message]),
  gitState: (change: Partial<GitStatus>) => Object.assign(status, change),
  gitUntrusted: () => (trusted = false),
});
