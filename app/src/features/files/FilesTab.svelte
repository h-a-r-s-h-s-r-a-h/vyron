<script lang="ts">
  import { untrack } from 'svelte';

  import ArrowUp from '@lucide/svelte/icons/arrow-up';
  import Bookmark from '@lucide/svelte/icons/bookmark';
  import Ellipsis from '@lucide/svelte/icons/ellipsis';
  import FolderTree from '@lucide/svelte/icons/folder-tree';
  import RefreshCw from '@lucide/svelte/icons/refresh-cw';
  import Search from '@lucide/svelte/icons/search';
  import X from '@lucide/svelte/icons/x';

  import {
    Button,
    ConfirmDialog,
    EmptyState,
    ErrorState,
    IconButton,
    Menu,
    type MenuItem,
    Skeleton,
    toasts,
  } from '$lib/design';
  import {
    appCall,
    type FileEntry,
    onFileDrop,
    pickFiles,
    pickFolder,
    pickSavePath,
    type Probe,
    type Server,
    toIpcError,
  } from '$lib/ipc';
  import { baseName, isWithin, joinPath, parentOf } from '$lib/paths';
  import type { OpenDocument } from '$lib/stores/documents.svelte';
  import type { TerminalSession } from '$lib/stores/terminal-session.svelte';
  import { files, type FilesDialog, isBookmarked } from '$lib/stores/files.svelte';
  import { git } from '$lib/stores/git.svelte';
  import { layout } from '$lib/stores/layout.svelte';
  import { projects } from '$lib/stores/projects.svelte';
  import { report, servers } from '$lib/stores/servers.svelte';
  import { preferences } from '$lib/stores/settings.svelte';
  import { snippets } from '$lib/stores/snippets.svelte';
  import { terminals } from '$lib/stores/terminals.svelte';
  import { transfers } from '$lib/stores/transfers.svelte';
  import { isTyped } from '$lib/terminal-focus';

  import GitBar from '../git/GitBar.svelte';
  import EditorPane from '../editor/EditorPane.svelte';
  import { dropFolderAt } from './drag';
  import CompareFiles from './CompareFiles.svelte';
  import FileList from './FileList.svelte';
  import FileTree from './FileTree.svelte';
  import ImageDialog from './ImageDialog.svelte';
  import NameDialog from './NameDialog.svelte';
  import PathBar from './PathBar.svelte';
  import PropertiesDialog from './PropertiesDialog.svelte';
  import ReplaceDialog from './ReplaceDialog.svelte';
  import SearchDialog from './SearchDialog.svelte';
  import SendDialog from './SendDialog.svelte';
  import TrashDialog from './TrashDialog.svelte';

  interface Props {
    server: Server;
    probe: Probe;
  }

  let { server, probe }: Props = $props();

  // The workspace creates this component anew for each server.
  // svelte-ignore state_referenced_locally
  const pane = files.pane(server.id);
  // svelte-ignore state_referenced_locally
  if (!pane.path) void pane.open(server.start_folder || probe.home || '/');

  // svelte-ignore state_referenced_locally
  const repo = git.repo(server.id);
  const hasGit = $derived(probe.tools.includes('git'));
  // Looks again when the folder changes, and when a document was saved.
  $effect(() => {
    for (const document of pane.documents) void document.saved;
    const path = pane.path;
    if (hasGit && path) untrack(() => void repo.look(path));
  });

  // In a narrow window the tree is a drawer over the files. It closes when a folder is chosen.
  let drawer = $state(false);
  const narrow = $derived(layout.widthClass === 'narrow');
  $effect(() => {
    void pane.path;
    untrack(() => (drawer = false));
  });

  let menu = $state<{ at: { x: number; y: number }; items: MenuItem[] }>();
  let closing = $state.raw<OpenDocument>();
  let goingTo = $state.raw<{ session: TerminalSession; folder: string }>();
  let pathBar = $state<PathBar>();
  const dialog = $derived(pane.dialog);
  const closeDialog = () => (pane.dialog = undefined);
  function show(next: FilesDialog) {
    pane.dialog = next;
  }
  const typed = $derived(preferences.typedConfirmation(server));

  $effect(() =>
    onFileDrop((drop) => {
      if (drop.type === 'leave') pane.dropTarget = undefined;
      else {
        const folder = pane.active ? undefined : dropFolderAt(drop.x, drop.y);
        pane.dropTarget = drop.type === 'over' ? folder : undefined;
        if (drop.type === 'drop' && folder !== undefined)
          void transfers.upload(server.id, drop.paths, folder, pane.root);
      }
    }),
  );

  async function bookmark() {
    const path = pane.path;
    const bookmarks = isBookmarked(server, path)
      ? server.bookmarks.filter((entry) => entry !== path)
      : [...server.bookmarks, path];
    try {
      await appCall({
        do: 'save_server',
        server: { ...$state.snapshot(server), bookmarks },
        key_file: null,
      });
      await servers.load();
    } catch (thrown) {
      report(thrown);
    }
  }

  async function uploadFiles(folder: string) {
    const chosen = await pickFiles('Choose files to upload');
    if (chosen.length) await transfers.upload(server.id, chosen, folder, pane.root);
  }

  async function uploadFolder(folder: string) {
    const chosen = await pickFolder('Choose a folder to upload');
    if (chosen) await transfers.upload(server.id, [chosen], folder, pane.root);
  }

  async function download(paths: string[]) {
    const [first] = paths;
    if (first === undefined) return;
    const single =
      paths.length === 1 &&
      !pane.entries.some(
        (entry) => joinPath(pane.path, entry.name) === first && entry.kind === 'folder',
      );
    const name = single ? baseName(first) : `${baseName(first) || 'files'}.tar.gz`;
    const to = await pickSavePath('Save as', name);
    if (to) await transfers.download(server.id, paths, to, pane.root);
  }

  async function copyText(text: string) {
    await navigator.clipboard.writeText(text);
    toasts.ok('Copied.');
  }

  async function remove(paths: string[], permanent: boolean) {
    if (permanent || preferences.current?.use_trash === false) {
      show({ kind: 'delete', paths });
      return;
    }
    try {
      await pane.call({ do: 'delete', paths, permanent: false });
      toasts.ok(
        `${paths.length === 1 ? baseName(paths[0] ?? '') : `${paths.length} items`} moved to the trash.`,
        {
          action: { label: 'Open trash', run: () => show({ kind: 'trash' }) },
        },
      );
    } catch (thrown) {
      if (toIpcError(thrown).code === 'cannot_trash') show({ kind: 'delete', paths });
      report(thrown);
    } finally {
      await pane.touched(pane.path, ...paths.map(parentOf));
    }
  }

  async function removeForGood(paths: string[]) {
    closeDialog();
    await pane.run({ do: 'delete', paths, permanent: true }, ...paths.map(parentOf));
  }

  /** Terminals of this folder. */
  function terminalItems(folder: string): MenuItem[] {
    const last = terminals.lastOn(server.id);
    return [
      {
        label: 'Open terminal here',
        separator: true,
        disabled: server.read_only,
        run: () => void terminals.open(server.id, { kind: 'terminal', folder }),
      },
      {
        label: 'Go here in the terminal',
        disabled: !last,
        run: () => {
          if (!last) return;
          // In vim or htop the command would be typed as keys.
          if (last.fullScreen) goingTo = { session: last, folder };
          else void terminals.changeFolder(last, folder);
        },
      },
    ];
  }

  /** What can be done in a folder. */
  function folderItems(folder: string): MenuItem[] {
    const here = async (
      kind: 'new_file' | 'new_folder' | 'new_link' | 'fetch' | 'search' | 'replace',
    ) => {
      if (folder !== pane.path) await pane.open(folder);
      show({ kind });
    };
    return [
      { label: 'New file', run: () => void here('new_file') },
      { label: 'New folder', run: () => void here('new_folder') },
      { label: 'New link', run: () => void here('new_link') },
      { label: 'Upload files', separator: true, run: () => void uploadFiles(folder) },
      { label: 'Upload a folder', run: () => void uploadFolder(folder) },
      { label: 'Fetch a web address', run: () => void here('fetch') },
      {
        label: 'Paste',
        separator: true,
        shortcut: 'mod+v',
        disabled: !pane.clipboard,
        run: () => void pane.paste(folder),
      },
      ...terminalItems(folder),
      {
        label: 'Clone a repository here',
        disabled: server.read_only || !hasGit,
        run: () => (git.cloning = { server: server.id, folder }),
      },
      {
        label: 'Create a project from this folder',
        run: () => void projects.propose(server.id, folder),
      },
      { label: 'Search here', shortcut: 'mod+f', run: () => void here('search') },
      {
        label: 'Find and replace here',
        disabled: server.read_only,
        run: () => void here('replace'),
      },
      { label: 'Copy path', run: () => void copyText(folder) },
      { label: 'Properties', run: () => show({ kind: 'properties', path: folder }) },
      { label: 'Trash', separator: true, run: () => show({ kind: 'trash' }) },
    ];
  }

  function entryItems(entry: FileEntry): MenuItem[] {
    const paths = pane.paths;
    const path = joinPath(pane.path, entry.name);
    const one = paths.length === 1;
    const items: MenuItem[] = [];
    if (one) {
      items.push({ label: 'Open', run: () => pane.activate(entry) });
      items.push({
        label: 'Rename',
        shortcut: 'F2',
        run: () => show({ kind: 'rename', path }),
      });
    }
    items.push(
      { label: 'Download', run: () => void download(paths) },
      {
        label: 'Run a snippet on it',
        disabled: server.read_only,
        run: () => snippets.ask({ server: server.id, files: paths }),
      },
      {
        label: 'Copy',
        separator: true,
        shortcut: 'mod+c',
        run: () => (pane.clipboard = { paths, cut: false }),
      },
      { label: 'Cut', shortcut: 'mod+x', run: () => (pane.clipboard = { paths, cut: true }) },
      {
        label: 'Copy to another server',
        run: () => show({ kind: 'send', paths }),
      },
      { label: 'Duplicate', run: () => void pane.transfer(paths, pane.path, false) },
    );
    if (one && entry.kind === 'folder')
      items.push({
        label: 'Paste into',
        disabled: !pane.clipboard,
        run: () => void pane.paste(path),
      });
    if (one && entry.kind === 'folder')
      items.push(...terminalItems(path), {
        label: 'Create a project from this folder',
        run: () => void projects.propose(server.id, path),
      });
    const [left, right] = paths;
    if (one && entry.kind === 'file')
      items.push({
        label: 'Compare with another file',
        run: () => show({ kind: 'compare_with', path }),
      });
    else if (left && right && paths.length === 2)
      items.push({
        label: 'Compare the two',
        run: () => show({ kind: 'compare', left, right }),
      });
    items.push({ label: 'Copy path', run: () => void copyText(paths.join('\n')) });
    if (one && repo.status && isWithin(path, repo.status.root) && path !== repo.status.root) {
      const file = path.slice(repo.status.root.length + 1);
      items.push({
        label: 'Git history',
        separator: true,
        run: () => git.show(repo, 'history', file),
      });
      if (entry.kind === 'file')
        items.push({
          label: 'Who changed each line',
          run: () => git.show(repo, 'blame', file),
        });
    }
    items.push({
      label: 'Create an archive',
      separator: true,
      run: () => show({ kind: 'archive', paths }),
    });
    if (one && /\.(tar(\.(gz|bz2|xz))?|tgz|zip|gz)$/i.test(entry.name))
      items.push({
        label: 'Extract here',
        run: () => void pane.run({ do: 'extract', path }),
      });
    if (one) items.push({ label: 'Properties', run: () => show({ kind: 'properties', path }) });
    items.push(
      {
        label: 'Move to the trash',
        separator: true,
        danger: true,
        shortcut: 'Delete',
        run: () => void remove(paths, false),
      },
      {
        label: 'Delete for good',
        danger: true,
        shortcut: 'shift+Delete',
        run: () => void remove(paths, true),
      },
    );
    return items;
  }

  function below(event: MouseEvent) {
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
    return { x: box.left, y: box.bottom + 4 };
  }

  function close(document: OpenDocument) {
    if (document.dirty) closing = document;
    else pane.closeDocument(document);
  }

  async function create(what: 'create_file' | 'create_folder', name: string) {
    await pane.call({ do: what, path: joinPath(pane.path, name) });
    await pane.touched(pane.path);
    pane.selectOnly(name);
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape' && drawer) drawer = false;
    if (isTyped(event)) return;
    const mod = event.ctrlKey || event.metaKey;
    if (mod && event.key === 'l') void pathBar?.edit();
    else if (event.key === 'F5') void pane.refresh();
    else if (mod && event.key === 'w' && pane.active) close(pane.active);
    else return;
    event.preventDefault();
  }
</script>

<svelte:window onkeydown={onKeydown} />

{#snippet folders()}
  {#if narrow}
    <IconButton label="Folders" aria-expanded={drawer} onclick={() => (drawer = !drawer)}>
      <FolderTree size={16} />
    </IconButton>
  {/if}
{/snippet}

<div class="files">
  {#if narrow && drawer}
    <button
      type="button"
      class="behind"
      aria-label="Close the folders"
      onclick={() => (drawer = false)}
    ></button>
  {/if}
  <aside class={{ drawer: narrow, open: drawer }} inert={narrow && !drawer} aria-label="Folders">
    <FileTree
      {pane}
      onmenu={(event, path) => {
        event.preventDefault();
        menu = { at: { x: event.clientX, y: event.clientY }, items: folderItems(path) };
      }}
    />
  </aside>
  <div class="main">
    {#if repo.status}
      <GitBar {server} {repo} status={repo.status} />
    {:else if repo.error}
      <div class="notice" role="status">
        <span>{repo.error.message} {repo.error.hint ?? ''}</span>
        {#if repo.error.code === 'git_ownership'}
          <Button
            disabled={server.read_only}
            onclick={() => repo.change({ do: 'trust' }, 'Git trusts this folder now.')}
          >
            Trust this folder
          </Button>
        {/if}
      </div>
    {/if}
    {#if pane.documents.length}
      <div class="opened">
        {#if pane.active}{@render folders()}{/if}
        <div class="documents" role="tablist" aria-label="Open files" data-scroll-x>
          <button
            type="button"
            role="tab"
            class="document"
            aria-selected={!pane.active}
            onclick={() => (pane.active = undefined)}
          >
            Folder
          </button>
          {#each pane.documents as document (document.path)}
            <div class={['document', { selected: pane.active === document }]}>
              <button
                type="button"
                role="tab"
                title={document.path}
                aria-selected={pane.active === document}
                onclick={() => (pane.active = document)}
              >
                {document.name}{#if document.dirty}<span
                    class="dot"
                    title="Not saved"
                    aria-label="Not saved"
                  ></span>{/if}
              </button>
              <button
                type="button"
                class="close"
                aria-label="Close {document.name}"
                onclick={() => close(document)}
              >
                <X size={12} />
              </button>
            </div>
          {/each}
        </div>
      </div>
    {/if}

    {#if pane.active}
      {const document = $derived(pane.active)}
      <div class="content">
        {#key document}
          <EditorPane {document} ondownload={() => download([document.path])} />
        {/key}
      </div>
    {:else}
      <div class="bar">
        {@render folders()}
        <IconButton
          label="Folder above"
          shortcut="Backspace"
          onclick={() => pane.open(parentOf(pane.path))}
        >
          <ArrowUp size={16} />
        </IconButton>
        <PathBar bind:this={pathBar} {pane} />
        <IconButton
          label={isBookmarked(server, pane.path) ? 'Remove the bookmark' : 'Bookmarks'}
          aria-haspopup="menu"
          onclick={(event) =>
            (menu = {
              at: below(event),
              items: [
                {
                  label: isBookmarked(server, pane.path)
                    ? 'Remove this folder'
                    : 'Bookmark this folder',
                  run: () => void bookmark(),
                },
                ...server.bookmarks.map((path, index) => ({
                  label: path,
                  separator: index === 0,
                  run: () => void pane.open(path),
                })),
              ],
            })}
        >
          <Bookmark size={16} fill={isBookmarked(server, pane.path) ? 'currentColor' : 'none'} />
        </IconButton>
        <IconButton label="Search" onclick={() => show({ kind: 'search' })}>
          <Search size={16} />
        </IconButton>
        <IconButton label="Read again" shortcut="F5" onclick={pane.refresh}>
          <RefreshCw size={16} />
        </IconButton>
        <Button onclick={() => uploadFiles(pane.path)}>Upload</Button>
        <IconButton
          label="More"
          aria-haspopup="menu"
          onclick={(event) =>
            (menu = {
              at: below(event),
              items: [
                ...folderItems(pane.path),
                {
                  label: pane.showHidden ? 'Hide hidden files' : 'Show hidden files',
                  separator: true,
                  run: () => (pane.showHidden = !pane.showHidden),
                },
              ],
            })}
        >
          <Ellipsis size={16} />
        </IconButton>
      </div>
      {#if pane.root}
        <div class="sudo">
          <span>Everything here runs with sudo.</span>
          <Button onclick={() => pane.useSudo(false)}>Stop using sudo</Button>
        </div>
      {/if}
      <div class="content">
        {#if pane.error}
          <ErrorState
            message={pane.error.message}
            hint={pane.error.hint}
            detail={pane.error.detail}
          >
            {#snippet action()}
              {#if pane.error?.code === 'permission_denied' && !pane.root}
                <Button variant="primary" onclick={() => pane.useSudo(true)}>
                  Retry with sudo
                </Button>
              {:else}
                <Button onclick={pane.refresh}>Try again</Button>
              {/if}
            {/snippet}
          </ErrorState>
        {:else if pane.loading && pane.entries.length === 0}
          <div class="wait"><Skeleton rows={8} /></div>
        {:else if pane.entries.length === 0}
          <div
            class="empty"
            role="group"
            data-drop-path={pane.path}
            oncontextmenu={(event) => {
              event.preventDefault();
              menu = {
                at: { x: event.clientX, y: event.clientY },
                items: folderItems(pane.path),
              };
            }}
          >
            <EmptyState message="This folder is empty." detail="Drop files here to upload them.">
              {#snippet action()}
                <Button onclick={() => uploadFiles(pane.path)}>Upload files</Button>
              {/snippet}
            </EmptyState>
          </div>
        {:else}
          <FileList
            {pane}
            onmenu={(at, entry) =>
              (menu = { at, items: entry ? entryItems(entry) : folderItems(pane.path) })}
            ondelete={(permanent) => remove(pane.paths, permanent)}
          />
        {/if}
      </div>
    {/if}
  </div>
</div>

<Menu
  at={menu?.at}
  items={menu?.items ?? []}
  label="File actions"
  onclose={() => (menu = undefined)}
/>

{#if dialog?.kind === 'new_file'}
  <NameDialog
    title="New file"
    label="Name"
    confirmLabel="Create"
    onsubmit={(name) => create('create_file', name)}
    onclose={closeDialog}
  />
{:else if dialog?.kind === 'new_folder'}
  <NameDialog
    title="New folder"
    label="Name"
    confirmLabel="Create"
    onsubmit={(name) => create('create_folder', name)}
    onclose={closeDialog}
  />
{:else if dialog?.kind === 'new_link'}
  <NameDialog
    title="New link"
    label="Name of the link"
    second={{ label: 'Points to', value: '' }}
    confirmLabel="Create"
    onsubmit={async (name, target) => {
      await pane.call({ do: 'create_link', path: joinPath(pane.path, name), target });
      await pane.touched(pane.path);
    }}
    onclose={closeDialog}
  />
{:else if dialog?.kind === 'fetch'}
  <NameDialog
    title="Fetch a web address to {pane.path}"
    label="Address"
    second={{ label: 'Save as (empty takes the name from the address)', value: '' }}
    confirmLabel="Fetch"
    onsubmit={(url, name) => {
      const own = url.replace(/[?#].*$/, '').replace(/^https?:\/\/[^/]*\/?/, '');
      const to = joinPath(pane.path, name || baseName(own) || 'download');
      return transfers.fetch(server.id, url.trim(), to, pane.root);
    }}
    onclose={closeDialog}
  />
{:else if dialog?.kind === 'rename'}
  {const path = $derived(dialog.path)}
  <NameDialog
    title="Rename {baseName(path)}"
    label="New name"
    value={baseName(path)}
    confirmLabel="Rename"
    onsubmit={async (name) => {
      if (name === baseName(path)) return;
      await pane.call({ do: 'rename', path, name });
      await pane.touched(pane.path, parentOf(path));
      pane.selectOnly(name);
    }}
    onclose={closeDialog}
  />
{:else if dialog?.kind === 'archive'}
  {const paths = $derived(dialog.paths)}
  <NameDialog
    title="Create an archive"
    label="Name, ending in .tar.gz or .zip"
    value="{baseName(paths.length === 1 ? (paths[0] ?? '') : pane.path) || 'archive'}.tar.gz"
    confirmLabel="Create"
    onsubmit={async (name) => {
      const format = name.toLowerCase().endsWith('.zip') ? 'zip' : 'tar.gz';
      await pane.call({ do: 'archive', paths, format, name });
      await pane.touched(pane.path);
    }}
    onclose={closeDialog}
  />
{:else if dialog?.kind === 'properties'}
  <PropertiesDialog {pane} path={dialog.path} onclose={closeDialog} />
{:else if dialog?.kind === 'image'}
  {const path = $derived(dialog.path)}
  <ImageDialog {pane} {path} ondownload={() => download([path])} onclose={closeDialog} />
{:else if dialog?.kind === 'search'}
  <SearchDialog {pane} name={dialog.name} onclose={closeDialog} />
{:else if dialog?.kind === 'replace'}
  <ReplaceDialog {pane} {server} onclose={closeDialog} />
{:else if dialog?.kind === 'send'}
  <SendDialog {pane} {server} paths={dialog.paths} onclose={closeDialog} />
{:else if dialog?.kind === 'compare_with'}
  {const path = $derived(dialog.path)}
  <NameDialog
    title="Compare {baseName(path)}"
    label="With the file"
    value="{path}.old"
    confirmLabel="Compare"
    onsubmit={(right) => {
      const next: FilesDialog = { kind: 'compare', left: path, right: right.trim() };
      // Shown once this dialog has closed.
      setTimeout(() => show(next));
      return Promise.resolve();
    }}
    onclose={closeDialog}
  />
{:else if dialog?.kind === 'compare'}
  <CompareFiles {pane} left={dialog.left} right={dialog.right} onclose={closeDialog} />
{:else if dialog?.kind === 'trash'}
  <TrashDialog {pane} {server} onclose={closeDialog} />
{:else if dialog?.kind === 'delete'}
  {const paths = $derived(dialog.paths)}
  <ConfirmDialog
    open
    destructive
    title="Delete {paths.length === 1
      ? baseName(paths[0] ?? '')
      : `${paths.length} items`} on {server.name} for good?"
    message={`${paths.slice(0, 8).join('\n')}${paths.length > 8 ? '\n…' : ''}\n\nThis cannot be undone.`}
    confirmLabel="Delete for good"
    {...typed ? { requireText: typed } : {}}
    onconfirm={() => removeForGood(paths)}
    oncancel={closeDialog}
  />
{/if}

<ConfirmDialog
  open={closing !== undefined}
  destructive
  title="Close {closing?.name ?? ''} without saving?"
  message="Your changes are lost."
  confirmLabel="Close without saving"
  onconfirm={() => {
    if (closing) pane.closeDocument(closing);
    closing = undefined;
  }}
  oncancel={() => (closing = undefined)}
/>

<ConfirmDialog
  open={goingTo !== undefined}
  title="Type into a full-screen program?"
  message="A program such as an editor fills the terminal. The cd command would be typed into it."
  confirmLabel="Type it anyway"
  onconfirm={() => {
    if (goingTo) void terminals.changeFolder(goingTo.session, goingTo.folder);
    goingTo = undefined;
  }}
  oncancel={() => (goingTo = undefined)}
/>

<style>
  .files {
    container: filestab / inline-size;
    position: relative;
    overflow: hidden;
    display: flex;
    height: 100%;
    min-height: 0;
  }
  aside {
    flex: none;
    width: 220px;
    min-height: 0;
    border-right: var(--border);
  }
  .main {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }
  .bar {
    display: flex;
    align-items: center;
    gap: var(--s-1);
    padding: var(--s-1) var(--s-2);
    border-bottom: var(--border);
  }
  .sudo {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--s-1) var(--s-3);
    background: var(--warn-soft);
    color: var(--warn);
  }
  .notice {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
    padding: var(--s-1) var(--s-3);
    border-bottom: var(--border);
    background: var(--bg-1);
    color: var(--text-1);
  }
  .content,
  .empty {
    flex: 1;
    min-height: 0;
    height: 100%;
  }
  .wait {
    padding: var(--s-4);
  }
  .documents {
    display: flex;
    flex: none;
    height: 34px;
    overflow-x: auto;
    border-bottom: var(--border);
    background: var(--bg-1);
  }
  .document {
    display: flex;
    flex: none;
    align-items: center;
    border: 0;
    border-right: var(--border);
    background: none;
    color: var(--text-1);
  }
  button.document {
    padding: 0 var(--s-3);
  }
  .document button {
    height: 100%;
    padding: 0 var(--s-1) 0 var(--s-3);
    border: 0;
    background: none;
    color: inherit;
  }
  .document .close {
    width: 28px;
    padding: 0;
  }
  .document.selected,
  .document[aria-selected='true'] {
    background: var(--bg-0);
    color: var(--text-0);
  }
  .dot {
    display: inline-block;
    width: 7px;
    height: 7px;
    margin-left: var(--s-2);
    border-radius: var(--r-round);
    background: var(--warn);
  }
  .drawer {
    position: absolute;
    z-index: 2;
    top: 0;
    bottom: 0;
    width: 280px;
    background: var(--bg-1);
    box-shadow: var(--shadow-2);
    transform: translateX(-110%);
    visibility: hidden;
    transition:
      transform var(--dur-2) var(--ease),
      visibility var(--dur-2);
  }
  .drawer.open {
    transform: none;
    visibility: visible;
  }
  .behind {
    position: absolute;
    z-index: 1;
    inset: 0;
    border: 0;
    background: var(--scrim);
  }
  .opened {
    display: flex;
    flex: none;
    align-items: center;
    min-width: 0;
  }
  .opened > .documents {
    flex: 1;
    min-width: 0;
  }
</style>
