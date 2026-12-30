// Pretend files and transfers: one small tree in memory, the same for every server.
import { mockFail } from './mock-fail';
import type { CoreEvent, FileEntry, Server, Transfer, TrashItem } from './types';

type Request = { do: string; [field: string]: unknown };
type Answers = Record<string, (request: Request, server: Server) => unknown>;
type Emit = (event: CoreEvent) => void;

interface Node {
  folder: boolean;
  text: string;
  size?: number;
}

const HOME = '/home/deploy';
const tree: Record<string, Node> = {};

const parent = (path: string) => path.slice(0, Math.max(1, path.lastIndexOf('/')));
const name = (path: string) => path.slice(path.lastIndexOf('/') + 1);
const join = (folder: string, child: string) => `${folder === '/' ? '' : folder}/${child}`;

export function put(path: string, text?: string, size?: number): void {
  if (path !== '/' && !tree[parent(path)]) put(parent(path));
  tree[path] = { folder: text === undefined, text: text ?? '', ...(size ? { size } : {}) };
}

put('/');
put(`${HOME}/site/public/index.php`, '<?php\n\necho "Hello";\n');
put(`${HOME}/site/.env`, 'APP_NAME=Shop\nDB_PASSWORD=do-not-show\n');
put(`${HOME}/site/docker-compose.yml`, 'services:\n  web:\n    image: nginx\n');
put(`${HOME}/site/a name with $(signs) & spaces.txt`, 'x');
put(`${HOME}/backup.tar.gz`, '', 734003200);
put(`${HOME}/huge.log`, 'line\n', 9_000_000);
put('/etc/nginx/nginx.conf', 'user www-data;\n');
put('/root');
put('/many');
for (let index = 0; index < 10_000; index += 1) put(`/many/file-${index}.txt`, String(index));

const entry = (path: string): FileEntry => {
  const node = tree[path];
  return {
    name: name(path),
    kind: node?.folder ? 'folder' : 'file',
    link: false,
    size: node?.size ?? node?.text.length ?? 0,
    modified: 1798500000 - name(path).length * 86400,
    mode: node?.folder ? 0o755 : 0o644,
    owner: 'deploy',
    group: 'deploy',
  };
};

const below = (path: string) =>
  Object.keys(tree).filter((other) => other === path || other.startsWith(`${path}/`));

function copy(from: string, to: string): void {
  for (const path of below(from)) tree[to + path.slice(from.length)] = { ...(tree[path] as Node) };
}

function remove(path: string): void {
  for (const other of below(path)) Reflect.deleteProperty(tree, other);
}

function free(path: string): string {
  if (!tree[path]) return path;
  const dot = name(path).lastIndexOf('.');
  const at = dot > 0 ? path.length - name(path).length + dot : path.length;
  return free(`${path.slice(0, at)} (2)${path.slice(at)}`);
}

function refuseTaken(path: string): void {
  if (tree[path]) mockFail('exists', `“${name(path)}” already exists.`);
}

const trash: (TrashItem & { nodes: Record<string, Node> })[] = [];
const versions: { path: string; time: number; text: string }[] = [];
const version = (path: string) => `${tree[path]?.text.length ?? 0}:${tree[path]?.text ?? ''}`;

const files: Answers = {
  list: ({ path, root }) => {
    const folder = path as string;
    if (!tree[folder]?.folder) return mockFail('not_found', 'This file or folder does not exist.');
    if (folder === '/root' && !root)
      return mockFail(
        'permission_denied',
        'You do not have permission for this.',
        'Try again with sudo.',
      );
    return Object.keys(tree)
      .filter((other) => other !== '/' && parent(other) === folder)
      .map(entry);
  },
  properties: ({ path }) => {
    const { mode, owner, group, size, modified, kind } = entry(path as string);
    return {
      mode: mode.toString(8),
      owner,
      group,
      size,
      accessed: modified,
      modified,
      links: 1,
      inode: 1,
      kind: kind === 'folder' ? 'directory' : 'regular file',
      target: null,
      description: '',
    };
  },
  checksums: () => ({ sha256: 'ab'.repeat(32), md5: 'cd'.repeat(16) }),
  size: () => 123456789,
  create_file: ({ path }) => {
    refuseTaken(path as string);
    put(path as string, '');
  },
  create_folder: ({ path }) => {
    refuseTaken(path as string);
    put(path as string);
  },
  create_link: ({ path, target }) => put(path as string, target as string),
  rename: (request) => {
    const from = request['path'] as string;
    const to = join(parent(from), request['name'] as string);
    refuseTaken(to);
    copy(from, to);
    remove(from);
  },
  copy: ({ paths, to, keep_both }) => {
    for (const path of paths as string[]) {
      const target = join(to as string, name(path));
      if (!keep_both) refuseTaken(target);
      copy(path, free(target));
    }
  },
  move: ({ paths, to }) => {
    for (const path of paths as string[]) {
      const target = join(to as string, name(path));
      refuseTaken(target);
      copy(path, target);
      remove(path);
    }
  },
  delete: ({ paths, permanent }) => {
    for (const path of paths as string[]) {
      const nodes = Object.fromEntries(below(path).map((other) => [other, tree[other] as Node]));
      if (!permanent)
        trash.unshift({
          id: String(trash.length + 1),
          origin: path,
          deleted: 1798600000,
          folder: Boolean(tree[path]?.folder),
          nodes,
        });
      remove(path);
    }
  },
  trash: () => trash.map(({ id, origin, deleted, folder }) => ({ id, origin, deleted, folder })),
  restore: ({ id, name: as }) => {
    const index = trash.findIndex((item) => item.id === id);
    const item = trash[index];
    if (!item) return mockFail('not_found', 'It is gone.');
    const to = as ? join(parent(item.origin), as as string) : item.origin;
    refuseTaken(to);
    for (const [path, node] of Object.entries(item.nodes))
      tree[to + path.slice(item.origin.length)] = node;
    trash.splice(index, 1);
    return null;
  },
  empty_trash: () => void trash.splice(0),
  set_mode: () => null,
  set_owner: () => null,
  search_names: ({ path, text }) =>
    below(path as string)
      .filter((other) =>
        name(other)
          .toLowerCase()
          .includes((text as string).toLowerCase()),
      )
      .slice(0, 500)
      .map((found) => ({ path: found, line: null, text: null })),
  search_content: ({ path, text }) =>
    below(path as string).flatMap((found) =>
      (tree[found]?.text ?? '')
        .split('\n')
        .map((line, index) => ({ path: found, line: index + 1, text: line }))
        .filter((match) => match.text.includes(text as string)),
    ),
  replace_preview: ({ path, text, with: to }) => ({
    files: below(path as string)
      .filter((found) => tree[found]?.text.includes(text as string))
      .map((found) => {
        const lines = (tree[found]?.text ?? '').split('\n');
        const changes = lines.flatMap((before, index) =>
          before.includes(text as string)
            ? [{ line: index + 1, before, after: before.replaceAll(text as string, to as string) }]
            : [],
        );
        return { path: found, version: version(found), count: changes.length, changes };
      }),
    more: false,
  }),
  replace: ({ files: chosen, text, with: to }) =>
    (chosen as { path: string }[]).map(({ path }) => {
      const node = tree[path];
      if (node) node.text = node.text.replaceAll(text as string, to as string);
      return { path, error: null };
    }),
  archive: (request) => {
    const first = (request['paths'] as string[])[0] ?? '/x';
    put(join(parent(first), request['name'] as string), 'archive');
  },
  extract: ({ path }) => {
    const to = (path as string).replace(/\.(tar\.gz|zip|tgz|tar)$/, '');
    put(to);
    return to;
  },
  image: () => mockFail('remote', 'This is a pretend server.'),
  read: ({ path }) => {
    const node = tree[path as string];
    if (!node) return mockFail('remote', 'Open a file failed.');
    return {
      version: version(path as string),
      size: node.size ?? node.text.length,
      text: node.text,
      binary: /\.gz$/.test(path as string),
      truncated: (node.size ?? 0) > 8_000_000,
      writable: true,
    };
  },
  write: (request) => {
    const path = request['path'] as string;
    if (request['version'] !== null && request['version'] !== version(path))
      return mockFail('file_changed', 'The file was changed on the server after you opened it.');
    versions.unshift({ path, time: 1798600000, text: tree[path]?.text ?? '' });
    if (request['test'] && path.startsWith('/etc/nginx/')) {
      if ((request['text'] as string).includes('nonsense'))
        return mockFail(
          'test_failed',
          'The configuration of nginx is not right.',
          'The old content was put back.',
        );
      put(path, request['text'] as string);
      return { version: version(path), tested: 'nginx' };
    }
    put(path, request['text'] as string);
    return { version: version(path), tested: null };
  },
  versions: ({ path }) =>
    versions.flatMap((saved, index) =>
      saved.path === path
        ? [{ id: versions.length - index, time: saved.time, size: saved.text.length }]
        : [],
    ),
  version_text: ({ id }) => versions[versions.length - (id as number)]?.text ?? '',
};

const transfers: Transfer[] = [];

/** Lets a test change a file behind the back of the app. */
(window as unknown as { changeOnServer: typeof put }).changeOnServer = put;

export function mockFileAreas(emit: Emit): Record<string, Answers> {
  const begin =
    (direction: Transfer['direction']) =>
    (request: Request, server: Server): number => {
      const paths = (request['files'] ?? request['paths'] ?? [request['url']]) as string[];
      const transfer: Transfer = {
        id: transfers.length + 1,
        server: server.id,
        server_name: server.name,
        direction,
        name: direction === 'fetch' ? (paths[0] ?? '') : name(paths[0] ?? ''),
        to: request['to'] as string,
        state: 'running',
        bytes: 48_000_000,
        total: 120_000_000,
        files: 0,
        files_total: 1,
        skipped: 0,
        rate: 9_000_000,
        verified: 'no',
        error: null,
      };
      transfers.push(transfer);
      emit({ event: 'transfer', transfer });
      return transfer.id;
    };
  return {
    files,
    transfers: {
      upload: begin('upload'),
      download: begin('download'),
      fetch: begin('fetch'),
      retry: () => null,
    },
  };
}

export const mockTransfers = (emit: Emit): Record<string, (request: Request) => unknown> => ({
  transfers: () => transfers,
  cancel_transfer: ({ id }) => {
    const index = transfers.findIndex((entry) => entry.id === id);
    const transfer = transfers[index];
    if (!transfer) return;
    transfers[index] = { ...transfer, state: 'cancelled' };
    emit({ event: 'transfer', transfer: transfers[index] });
  },
  clear_transfers: () => undefined,
  resolve: () => undefined,
});
