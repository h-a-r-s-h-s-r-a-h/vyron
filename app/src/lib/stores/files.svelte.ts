/* eslint-disable svelte/prefer-svelte-reactivity -- the sets are never changed, only replaced */
import { type FileEntry, type IpcError, type Server, serverCall, toIpcError } from '$lib/ipc';
import { isWithin, joinPath, parentOf } from '$lib/paths';

import { OpenDocument } from './documents.svelte';
import { layout } from './layout.svelte';
import { report, servers } from './servers.svelte';

export type SortKey = 'name' | 'size' | 'modified' | 'mode' | 'owner';

/** The dialog that is open over the files. */
export type FilesDialog =
  | { kind: 'new_file' | 'new_folder' | 'new_link' | 'fetch' | 'replace' | 'trash' }
  | { kind: 'search'; name?: string }
  | { kind: 'rename' | 'properties' | 'image' | 'extract' | 'compare_with'; path: string }
  | { kind: 'archive' | 'delete' | 'send'; paths: string[] }
  | { kind: 'compare'; left: string; right: string };

type FileRequest = { do: string; [field: string]: unknown };

const names = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' });

/** The files of one server: the folder on screen, the tree, open documents. */
export class FilePane {
  readonly server: string;
  path = $state('');
  loading = $state(false);
  error = $state<IpcError>();
  /** Everything runs through sudo while this is on. */
  root = $state(false);
  showHidden = $state(true);
  sort = $state<{ key: SortKey; ascending: boolean }>({ key: 'name', ascending: true });
  /** Names, all in the folder on screen. */
  selected = $state.raw<ReadonlySet<string>>(new Set());
  /** The row the keyboard is on. */
  focusRow = $state<string>();
  clipboard = $state<{ paths: string[]; cut: boolean }>();
  dialog = $state<FilesDialog>();
  /** Folder under the mouse while something is dragged. */
  dropTarget = $state<string>();
  expanded = $state.raw<ReadonlySet<string>>(new Set());
  /** What is known about each folder; the tree and the list share it. */
  #folders = $state.raw<Record<string, FileEntry[]>>({});
  documents = $state.raw<OpenDocument[]>([]);
  /** The document on screen; the folder is shown without one. */
  active = $state.raw<OpenDocument>();
  #request = 0;

  constructor(server: string) {
    this.server = server;
  }

  readonly entries = $derived.by(() => {
    const { key, ascending } = this.sort;
    const list = (this.#folders[this.path] ?? []).filter(
      (entry) => this.showHidden || !entry.name.startsWith('.'),
    );
    const by = (a: FileEntry, b: FileEntry) => {
      if (key === 'name') return 0;
      if (key === 'owner') return names.compare(a.owner, b.owner);
      return a[key] - b[key];
    };
    return list.sort((a, b) => {
      // Folders stay on top whatever the order is.
      const folders = Number(b.kind === 'folder') - Number(a.kind === 'folder');
      const order = by(a, b) || names.compare(a.name, b.name);
      return folders || (ascending ? order : -order);
    });
  });

  readonly paths = $derived([...this.selected].map((name) => joinPath(this.path, name)));

  subfolders(path: string): FileEntry[] {
    return (this.#folders[path] ?? [])
      .filter(
        (entry) => entry.kind === 'folder' && (this.showHidden || !entry.name.startsWith('.')),
      )
      .sort((a, b) => names.compare(a.name, b.name));
  }

  call<T = null>(request: FileRequest): Promise<T> {
    return serverCall<T>(this.server, 'files', { root: this.root, ...request });
  }

  async #list(path: string): Promise<void> {
    const entries = await this.call<FileEntry[]>({ do: 'list', path });
    this.#folders = { ...this.#folders, [path]: entries };
  }

  /** Shows a folder. */
  async open(path: string, select?: string): Promise<void> {
    const request = ++this.#request;
    const clean = path.length > 1 ? path.replace(/\/+$/, '') : path;
    if (clean !== this.path) {
      this.path = clean;
      this.selected = new Set();
      this.focusRow = undefined;
    }
    this.active = undefined;
    this.error = undefined;
    this.loading = true;
    // The tree follows, so that the user sees where the folder is.
    const open = new Set(this.expanded);
    for (let parent = parentOf(clean); ; parent = parentOf(parent)) {
      open.add(parent);
      if (parent === '/') break;
    }
    this.expanded = open;
    try {
      await this.#list(clean);
      if (request === this.#request && select) this.selectOnly(select);
    } catch (thrown) {
      if (request === this.#request) this.error = toIpcError(thrown);
    } finally {
      if (request === this.#request) this.loading = false;
    }
  }

  refresh = () => this.open(this.path);

  /** Reads folders again that something was put into or taken from. */
  async touched(...paths: string[]): Promise<void> {
    const known = new Set(paths.filter((path) => path === this.path || this.#folders[path]));
    await Promise.all([...known].map((path) => this.#list(path).catch(() => undefined)));
    const present = new Set((this.#folders[this.path] ?? []).map((entry) => entry.name));
    this.selected = new Set([...this.selected].filter((name) => present.has(name)));
  }

  async toggle(path: string): Promise<void> {
    const open = new Set(this.expanded);
    if (open.delete(path)) {
      this.expanded = open;
      return;
    }
    try {
      if (!this.#folders[path]) await this.#list(path);
      this.expanded = open.add(path);
    } catch (thrown) {
      report(thrown);
    }
  }

  /** Loads what the tree shows as open but was never read. */
  async loadTree(path: string): Promise<void> {
    if (!this.#folders[path]) await this.#list(path).catch(() => undefined);
  }

  async useSudo(on: boolean): Promise<void> {
    this.root = on;
    await this.refresh();
  }

  selectOnly(name: string): void {
    this.selected = new Set([name]);
    this.focusRow = name;
  }

  toggleSelected(name: string): void {
    const next = new Set(this.selected);
    if (!next.delete(name)) next.add(name);
    this.selected = next;
    this.focusRow = name;
  }

  /** From the cursor to `name`. */
  selectRange(name: string): void {
    const list = this.entries.map((entry) => entry.name);
    const from = Math.max(0, list.indexOf(this.focusRow ?? ''));
    const to = list.indexOf(name);
    this.selected = new Set(list.slice(Math.min(from, to), Math.max(from, to) + 1));
  }

  selectAll(): void {
    this.selected = new Set(this.entries.map((entry) => entry.name));
  }

  /** Runs an action, shows what went wrong, and reads the touched folders again. */
  async run(request: FileRequest, ...folders: string[]): Promise<boolean> {
    try {
      await this.call(request);
      return true;
    } catch (thrown) {
      report(thrown);
      return false;
    } finally {
      await this.touched(this.path, ...folders);
    }
  }

  /** Copies or moves into a folder. Copies next to the original get a new name. */
  async transfer(paths: string[], to: string, move: boolean): Promise<void> {
    if (move && paths.every((path) => parentOf(path) === to)) return;
    if (paths.some((path) => isWithin(to, path))) return;
    const keep_both = !move && paths.some((path) => parentOf(path) === to);
    const from = paths.map(parentOf);
    const done = await this.run({ do: move ? 'move' : 'copy', paths, to, keep_both }, to, ...from);
    if (done && move && this.clipboard?.cut) this.clipboard = undefined;
  }

  paste(to = this.path): Promise<void> | undefined {
    const clipboard = this.clipboard;
    if (clipboard) return this.transfer(clipboard.paths, to, clipboard.cut);
    return undefined;
  }

  /** Opens a file in the editor, or shows the one that is open already. */
  async openDocument(path: string, line?: number, root = this.root): Promise<void> {
    let document = this.documents.find((entry) => entry.path === path);
    // One that was opened without sudo cannot be saved with it.
    if (document && root && !document.root && !document.dirty) {
      this.closeDocument(document);
      document = undefined;
    }
    if (document) {
      document.line = line;
      this.active = document;
      return;
    }
    document = new OpenDocument(this.server, path, root);
    document.line = line;
    this.documents = [...this.documents, document];
    this.active = document;
    await document.load();
  }

  closeDocument(document: OpenDocument): void {
    const index = this.documents.indexOf(document);
    this.documents = this.documents.filter((entry) => entry !== document);
    if (this.active === document) this.active = this.documents[Math.max(0, index - 1)];
  }

  /** Opens whatever an entry is. */
  activate(entry: FileEntry): void {
    const path = joinPath(this.path, entry.name);
    if (entry.kind === 'folder') void this.open(path);
    else if (/\.(png|jpe?g|gif|webp|svg|ico|bmp|avif)$/i.test(entry.name))
      this.dialog = { kind: 'image', path };
    else void this.openDocument(path);
  }
}

class Files {
  #panes = new Map<string, FilePane>();

  /** The files of a server. They stay as they were when the user looks at something else. */
  pane(server: string): FilePane {
    const known = this.#panes.get(server);
    if (known) return known;
    // Not owned by the component that asks first, or it would stop working with it.
    let pane!: FilePane;
    $effect.root(() => {
      pane = new FilePane(server);
    });
    this.#panes.set(server, pane);
    return pane;
  }

  /** Opens a file of the system in the Files tab, with sudo where that is possible. */
  async editSystem(server: string, path: string): Promise<void> {
    await this.edit(server, path, needsSudo(server));
  }

  /** Opens a file in the Files tab, from anywhere. */
  async edit(server: string, path: string, root = false): Promise<void> {
    layout.openServer(server, 'files');
    const pane = this.pane(server);
    await pane.open(parentOf(path));
    await pane.openDocument(path, undefined, root || pane.root);
  }

  unsaved(): OpenDocument[] {
    return [...this.#panes.values()].flatMap((pane) =>
      pane.documents.filter((document) => document.dirty),
    );
  }

  /** Reads a folder again if somebody is looking at it. */
  touched(server: string, path: string): void {
    void this.#panes.get(server)?.touched(path);
  }
}

/** True when files of the system can be changed there, but only with sudo. */
export const needsSudo = (server: string) =>
  servers.probe(server)?.uid !== 0 && (servers.get(server)?.sudo.kind ?? 'none') !== 'none';

export const files = new Files();

export const isBookmarked = (server: Server, path: string) => server.bookmarks.includes(path);
