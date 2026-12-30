<script lang="ts">
  import Trash2 from '@lucide/svelte/icons/trash-2';

  import {
    Badge,
    Button,
    ConfirmDialog,
    EmptyState,
    ErrorState,
    IconButton,
    Skeleton,
    TextField,
  } from '$lib/design';
  import { formatAgo } from '$lib/format';
  import { type GitBranch, type IpcError, toIpcError } from '$lib/ipc';
  import { git, type Repo } from '$lib/stores/git.svelte';
  import { servers } from '$lib/stores/servers.svelte';

  import NameDialog from '../files/NameDialog.svelte';

  interface Props {
    repo: Repo;
  }

  let { repo }: Props = $props();

  const server = $derived(servers.get(repo.server));
  let branches = $state.raw<GitBranch[]>();
  let failure = $state<IpcError>();
  let search = $state('');
  let creating = $state(false);
  let deleting = $state.raw<GitBranch>();

  async function load() {
    try {
      branches = await repo.call<GitBranch[]>({ do: 'branches' });
      failure = undefined;
    } catch (thrown) {
      failure = toIpcError(thrown);
    }
  }
  $effect(() => void load());

  /** `origin/a/b` is `a/b` on the server. */
  const localName = (branch: GitBranch) =>
    branch.remote ? branch.name.slice(branch.name.indexOf('/') + 1) : branch.name;

  // A branch of the remote is listed only when the server does not have it yet.
  const shown = $derived.by(() => {
    const local = new Set(branches?.filter((branch) => !branch.remote).map(({ name }) => name));
    const words = search.toLowerCase().split(/\s+/).filter(Boolean);
    return (branches ?? [])
      .filter((branch) => !branch.remote || !local.has(localName(branch)))
      .filter((branch) => words.every((word) => branch.name.toLowerCase().includes(word)))
      .sort((a, b) => Number(b.current) - Number(a.current));
  });

  async function switchTo(branch: GitBranch) {
    if (branch.current || server?.read_only) return;
    const done = await repo.change(
      { do: 'switch', branch: branch.name, remote: branch.remote },
      `Switched to ${localName(branch)}.`,
    );
    if (done) git.view = undefined;
  }

  async function remove(branch: GitBranch, force: boolean) {
    deleting = undefined;
    await repo.change({ do: 'delete_branch', name: branch.name, force }, `Deleted ${branch.name}.`);
    await load();
  }
</script>

<form
  class="bar"
  onsubmit={(event) => {
    event.preventDefault();
    const first = shown.find((branch) => !branch.current);
    if (first) void switchTo(first);
  }}
>
  <div class="search">
    <TextField
      label="Search branches"
      hideLabel
      placeholder="Search branches, Enter switches to the first"
      bind:value={search}
      autofocus
    />
  </div>
  <Button onclick={() => repo.fetch(() => void load())}>Fetch</Button>
  <Button variant="primary" disabled={server?.read_only} onclick={() => (creating = true)}>
    New branch
  </Button>
</form>
{#if failure}
  <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail} />
{:else if !branches}
  <Skeleton rows={6} />
{:else if shown.length === 0}
  <EmptyState
    message="No branch matches."
    detail="Fetch first if it was pushed a short while ago."
  />
{:else}
  <ul>
    {#each shown as branch (branch.name)}
      <li>
        <button
          type="button"
          class="open"
          aria-current={branch.current}
          disabled={server?.read_only}
          onclick={() => switchTo(branch)}
        >
          <span class="name">
            {localName(branch)}
            {#if branch.current}<Badge tone="accent">Current</Badge>{/if}
            {#if branch.remote}<Badge>Only on {branch.name.split('/')[0]}</Badge>{/if}
            {#if branch.track}<Badge tone="info">{branch.track}</Badge>{/if}
          </span>
          <span class="note">{formatAgo(branch.time)}: {branch.subject}</span>
        </button>
        {#if !branch.remote && !branch.current && !server?.read_only}
          <IconButton label="Delete {branch.name}" onclick={() => (deleting = branch)}>
            <Trash2 size={14} />
          </IconButton>
        {/if}
      </li>
    {/each}
  </ul>
{/if}

{#if creating}
  <NameDialog
    title="New branch from {repo.status?.branch ?? repo.status?.described ?? 'here'}"
    label="Name"
    value={search}
    confirmLabel="Create and switch"
    onsubmit={async (name) => {
      await repo.call({ do: 'create_branch', name });
      await repo.changed();
      git.view = undefined;
    }}
    onclose={() => (creating = false)}
  />
{/if}
<ConfirmDialog
  open={deleting !== undefined}
  destructive
  title="Delete the branch {deleting?.name ?? ''} on {server?.name ?? ''}?"
  message="Commits that exist only in this branch are lost. The branch on the remote stays."
  confirmLabel="Delete branch"
  onconfirm={() => deleting && remove(deleting, true)}
  oncancel={() => (deleting = undefined)}
/>

<style>
  .bar {
    display: flex;
    gap: var(--s-2);
    padding: var(--s-3);
    border-bottom: var(--border);
  }
  .search {
    flex: 1;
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
    padding-right: var(--s-3);
    border-bottom: var(--border);
  }
  li:hover {
    background: var(--bg-2);
  }
  .open {
    display: grid;
    flex: 1;
    gap: 2px;
    min-width: 0;
    padding: var(--s-2) var(--s-3);
    border: 0;
    background: none;
    color: var(--text-0);
    text-align: left;
  }
  .name {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
    font-family: var(--font-mono);
    overflow-wrap: anywhere;
  }
  .note {
    overflow: hidden;
    color: var(--text-1);
    font-size: var(--fs-12);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
