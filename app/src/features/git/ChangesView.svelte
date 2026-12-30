<script lang="ts">
  import { Button, ConfirmDialog, EmptyState, TextField } from '$lib/design';
  import type { GitFile } from '$lib/ipc';
  import { joinPath } from '$lib/paths';
  import { files } from '$lib/stores/files.svelte';
  import { git, type Repo } from '$lib/stores/git.svelte';
  import { report, servers } from '$lib/stores/servers.svelte';
  import { preferences } from '$lib/stores/settings.svelte';

  import Diff from './Diff.svelte';

  interface Props {
    repo: Repo;
  }

  let { repo }: Props = $props();

  const server = $derived(servers.get(repo.server));
  const changed = $derived(repo.status?.files ?? []);
  let marked = $state<Record<string, boolean>>({});
  const chosen = $derived(changed.filter((file) => marked[file.path]).map((file) => file.path));
  const paths = $derived(chosen.length ? chosen : changed.map((file) => file.path));

  let open = $state<string>();
  let diff = $state<string>();
  let message = $state('');
  let asking = $state<'discard' | 'clean'>();
  let untracked = $state<string[]>([]);
  let busy = $state(false);

  const WORDS: Record<string, string> = {
    M: 'Changed',
    A: 'Added',
    D: 'Deleted',
    R: 'Renamed',
    C: 'Copied',
    T: 'Type changed',
    '?': 'New',
  };
  const word = (file: GitFile) =>
    file.conflict ? 'Conflict' : (WORDS[file.state.trim().charAt(0)] ?? file.state);

  async function show(path: string) {
    open = path;
    diff = undefined;
    try {
      const text = await repo.call<string>({ do: 'diff', file: path });
      if (open === path) diff = text;
    } catch (thrown) {
      report(thrown);
    }
  }

  // Shows the first file, and another one when the shown file has no changes any more.
  $effect(() => {
    const first = changed.find((file) => !file.path.endsWith('/'))?.path;
    if (open !== undefined && changed.some((file) => file.path === open)) return;
    if (first) void show(first);
    else open = undefined;
  });

  async function change(request: { do: string; [field: string]: unknown }, done: string) {
    busy = true;
    const worked = await repo.change(request, done);
    if (worked) marked = {};
    busy = false;
    return worked;
  }

  async function preview() {
    try {
      untracked = await repo.call<string[]>({ do: 'clean_preview' });
      asking = 'clean';
    } catch (thrown) {
      report(thrown);
    }
  }

  function edit(path: string) {
    git.view = undefined;
    void files.pane(repo.server).openDocument(joinPath(repo.root, path));
  }

  const names = (list: string[]) =>
    `${list.slice(0, 10).join('\n')}${list.length > 10 ? `\nand ${list.length - 10} more` : ''}`;
</script>

{#if repo.status?.unfinished}
  <div class="unfinished" role="status">
    <span>
      A {repo.status.unfinished} is not finished. Resolve the conflicts, or go back to the state before.
    </span>
    <Button
      onclick={() => change({ do: 'abort' }, `The ${repo.status?.unfinished ?? ''} was aborted.`)}
    >
      Abort
    </Button>
  </div>
{/if}
{#if changed.length === 0}
  <EmptyState
    message="No local changes."
    detail="The files on the server are exactly those of the last commit."
  />
{:else}
  <div class="changes">
    <div class="side">
      <ul>
        {#each changed as file (file.path)}
          <li class={{ selected: open === file.path }}>
            <input
              type="checkbox"
              aria-label="Choose {file.path}"
              bind:checked={marked[file.path]}
            />
            <button type="button" onclick={() => show(file.path)}>
              <span class="path" title={file.path}>{file.path}</span>
              <span class={['state', { conflict: file.conflict }]}>
                {word(file)}{file.from ? ` from ${file.from}` : ''}
              </span>
            </button>
          </li>
        {/each}
      </ul>
      <div class="actions">
        <Button
          loading={busy}
          disabled={server?.read_only}
          onclick={() => change({ do: 'stash', message: '' }, 'All changes are put aside.')}
        >
          Stash all
        </Button>
        <Button variant="danger" disabled={server?.read_only} onclick={() => (asking = 'discard')}>
          Discard {chosen.length ? chosen.length : 'all'}
        </Button>
        {#if changed.some((file) => file.state === '??')}
          <Button disabled={server?.read_only} onclick={preview}>Delete new files</Button>
        {/if}
      </div>
      <form
        onsubmit={async (event) => {
          event.preventDefault();
          if (await change({ do: 'commit', message, files: paths }, 'Committed.')) message = '';
        }}
      >
        <TextField
          label="Commit message"
          hideLabel
          placeholder="Commit message"
          bind:value={message}
        />
        <Button type="submit" disabled={!message.trim() || server?.read_only} loading={busy}>
          Commit {chosen.length ? chosen.length : 'all'}
        </Button>
      </form>
    </div>
    <div class="diff">
      {#if open}
        <div class="head">
          <span class="path">{open}</span>
          <Button onclick={() => open && edit(open)}>Open in the editor</Button>
        </div>
        {#if diff !== undefined}
          <div class="text">
            {#if diff}{#key open}<Diff text={diff} />{/key}{:else}
              <p class="note">Nothing to show: only the mode changed, or the file is empty.</p>
            {/if}
          </div>
        {/if}
      {/if}
    </div>
  </div>
{/if}

<ConfirmDialog
  open={asking === 'discard'}
  destructive
  title="Discard the changes of {paths.length} {paths.length === 1
    ? 'file'
    : 'files'} on {server?.name ?? ''}?"
  message={`${names(paths)}\n\nNew files are deleted, the others go back to the last commit. This cannot be undone.`}
  confirmLabel="Discard"
  {...server && preferences.typedConfirmation(server)
    ? { requireText: preferences.typedConfirmation(server) ?? '' }
    : {}}
  onconfirm={() => {
    asking = undefined;
    void change({ do: 'discard', files: paths }, 'The changes are gone.');
  }}
  oncancel={() => (asking = undefined)}
/>
<ConfirmDialog
  open={asking === 'clean'}
  destructive
  title="Delete all new files in {repo.name} on {server?.name ?? ''}?"
  message={`${names(untracked)}\n\nIgnored files stay. This cannot be undone.`}
  confirmLabel="Delete"
  {...server && preferences.typedConfirmation(server)
    ? { requireText: preferences.typedConfirmation(server) ?? '' }
    : {}}
  onconfirm={() => {
    asking = undefined;
    void change({ do: 'clean', files: untracked }, 'The new files are deleted.');
  }}
  oncancel={() => (asking = undefined)}
/>

<style>
  .unfinished {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
    padding: var(--s-2) var(--s-3);
    background: var(--warn-soft);
    color: var(--warn);
  }
  .changes {
    display: grid;
    flex: 1;
    grid-template-columns: minmax(240px, 320px) minmax(0, 1fr);
    min-height: 0;
  }
  .side {
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-right: var(--border);
  }
  ul {
    flex: 1;
    min-height: 0;
    margin: 0;
    padding: 0;
    overflow: auto;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    padding-left: var(--s-3);
  }
  li:hover {
    background: var(--bg-2);
  }
  li.selected {
    background: var(--bg-3);
  }
  li button {
    display: grid;
    flex: 1;
    min-width: 0;
    padding: var(--s-1) var(--s-3);
    border: 0;
    background: none;
    color: var(--text-0);
    text-align: left;
  }
  .path {
    overflow: hidden;
    font-family: var(--font-mono);
    font-size: var(--fs-12);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .state,
  .note {
    color: var(--text-1);
    font-size: var(--fs-12);
  }
  .state.conflict {
    color: var(--danger);
  }
  .actions,
  form {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
    padding: var(--s-2) var(--s-3);
    border-top: var(--border);
  }
  form {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
  }
  .diff {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
    padding: var(--s-1) var(--s-3);
    border-bottom: var(--border);
  }
  .text {
    flex: 1;
    min-height: 0;
  }
  .note {
    padding: var(--s-3);
  }
</style>
