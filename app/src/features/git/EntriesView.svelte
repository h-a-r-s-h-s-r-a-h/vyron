<script lang="ts">
  import { Button, ConfirmDialog, EmptyState, ErrorState, Skeleton, TextField } from '$lib/design';
  import { formatAgo, formatTime } from '$lib/format';
  import { type GitEntry, type GitTag, type IpcError, toIpcError } from '$lib/ipc';
  import { git, type Repo } from '$lib/stores/git.svelte';
  import { servers } from '$lib/stores/servers.svelte';

  /** Tags, stashes and the reflog: a name, a time, a text, and what to do with it. */
  interface Props {
    repo: Repo;
    view: 'tags' | 'stashes' | 'reflog';
  }

  let { repo, view }: Props = $props();

  const EMPTY = {
    tags: ['No tags.', 'Tags usually mark released versions. Fetch to get new ones.'],
    stashes: ['Nothing is put aside.', 'Stash changes to keep them without a commit.'],
    reflog: ['No earlier states.', 'Every change of the branch is recorded here.'],
  } as const;

  type Entry = GitTag & Partial<GitEntry>;

  const server = $derived(servers.get(repo.server));
  let entries = $state.raw<Entry[]>();
  let failure = $state<IpcError>();
  let search = $state('');
  let asking = $state.raw<{ kind: 'check_out' | 'drop'; entry: Entry }>();

  async function load() {
    try {
      entries = await repo.call<Entry[]>({ do: view });
      failure = undefined;
    } catch (thrown) {
      failure = toIpcError(thrown);
    }
  }
  $effect(() => void load());

  const shown = $derived(
    (entries ?? []).filter((entry) =>
      `${entry.name} ${entry.subject} ${entry.hash ?? ''}`
        .toLowerCase()
        .includes(search.trim().toLowerCase()),
    ),
  );

  async function change(request: { do: string; [field: string]: unknown }, done: string) {
    asking = undefined;
    await repo.change(request, done);
    await load();
  }

  const reset = (entry: Entry) =>
    (git.resetting = {
      repo,
      target: entry.hash ?? entry.name,
      title: `Reset ${repo.name} to ${entry.hash ?? entry.name}?`,
      message: `The branch goes back to the state after “${entry.subject}”. Changes that are not committed are lost.`,
    });
</script>

{#if failure}
  <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail} />
{:else if !entries}
  <Skeleton rows={6} />
{:else if entries.length === 0}
  <EmptyState message={EMPTY[view][0]} detail={EMPTY[view][1]} />
{:else}
  <div class="bar">
    <TextField label="Search" hideLabel placeholder="Search" bind:value={search} />
  </div>
  <ul>
    {#each shown as entry (entry.name)}
      <li>
        <div class="text">
          <span class="name">{entry.name}{view === 'reflog' ? ` ${entry.hash ?? ''}` : ''}</span>
          <span class="note" title={formatTime(entry.time)}>
            {formatAgo(entry.time)}: {entry.subject}
          </span>
        </div>
        {#if view === 'tags'}
          <Button
            disabled={server?.read_only}
            onclick={() => (asking = { kind: 'check_out', entry })}
          >
            Check out
          </Button>
        {:else if view === 'stashes'}
          <Button
            disabled={server?.read_only}
            onclick={() => change({ do: 'pop_stash', name: entry.name }, 'The changes are back.')}
          >
            Bring back
          </Button>
          <Button
            variant="danger"
            disabled={server?.read_only}
            onclick={() => (asking = { kind: 'drop', entry })}
          >
            Delete
          </Button>
        {:else}
          <Button disabled={server?.read_only} onclick={() => reset(entry)}>Reset to this</Button>
        {/if}
      </li>
    {/each}
  </ul>
{/if}

{#if asking?.kind === 'check_out'}
  {const entry = $derived(asking.entry)}
  <ConfirmDialog
    open
    title="Check out {entry.name} on {server?.name ?? ''}?"
    message="The files change to this version. The server is then on no branch; switch to a branch to pull again."
    confirmLabel="Check out"
    onconfirm={() => change({ do: 'check_out', target: entry.name }, `Now at ${entry.name}.`)}
    oncancel={() => (asking = undefined)}
  />
{:else if asking?.kind === 'drop'}
  {const entry = $derived(asking.entry)}
  <ConfirmDialog
    open
    destructive
    title="Delete this stash on {server?.name ?? ''}?"
    message={`“${entry.subject}”\n\nThe changes in it are lost.`}
    confirmLabel="Delete stash"
    onconfirm={() => change({ do: 'drop_stash', name: entry.name }, 'The stash is deleted.')}
    oncancel={() => (asking = undefined)}
  />
{/if}

<style>
  .bar {
    padding: var(--s-3);
    border-bottom: var(--border);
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
    gap: var(--s-2);
    padding: var(--s-2) var(--s-3);
    border-bottom: var(--border);
  }
  .text {
    flex: 1;
    min-width: 0;
  }
  .name,
  .note {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .name {
    font-family: var(--font-mono);
  }
  .note {
    color: var(--text-1);
    font-size: var(--fs-12);
  }
</style>
