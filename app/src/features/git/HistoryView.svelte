<script lang="ts">
  import { untrack } from 'svelte';

  import { Button, ConfirmDialog, EmptyState, ErrorState, Skeleton, toasts } from '$lib/design';
  import { type GitCommit, type IpcError, toIpcError } from '$lib/ipc';
  import type { Repo } from '$lib/stores/git.svelte';
  import { report, servers } from '$lib/stores/servers.svelte';

  import CommitList from './CommitList.svelte';
  import Diff from './Diff.svelte';

  interface Props {
    repo: Repo;
    /** Only commits that changed this file. */
    file?: string | undefined;
  }

  let { repo, file }: Props = $props();

  const PAGE = 30;
  const server = $derived(servers.get(repo.server));
  let commits = $state.raw<GitCommit[]>();
  let more = $state(true);
  let failure = $state<IpcError>();
  let selected = $state.raw<GitCommit>();
  let text = $state<string>();
  let asking = $state<'revert' | 'check_out'>();

  async function load(from: number) {
    try {
      const page = await repo.call<GitCommit[]>({ do: 'log', skip: from, file: file ?? null });
      commits = [...(from ? (commits ?? []) : []), ...page];
      more = page.length === PAGE;
      if (!from && page[0]) void show(page[0]);
    } catch (thrown) {
      failure = toIpcError(thrown);
    }
  }
  $effect(() => {
    void repo.status?.head?.hash;
    untrack(() => void load(0));
  });

  async function show(commit: GitCommit) {
    selected = commit;
    text = undefined;
    try {
      const shown = await repo.call<string>({ do: 'show', commit: commit.hash });
      if (selected === commit) text = shown;
    } catch (thrown) {
      report(thrown);
    }
  }

  async function copy(hash: string) {
    await navigator.clipboard.writeText(hash);
    toasts.ok('Copied.');
  }
</script>

{#if failure}
  <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail} />
{:else if !commits}
  <Skeleton rows={8} />
{:else if commits.length === 0}
  <EmptyState message="No commits yet." />
{:else}
  <div class="history">
    <div class="list">
      <CommitList {commits} selected={selected?.hash} onselect={show} />
      {#if more}
        <div class="more">
          <Button onclick={() => load(commits?.length ?? 0)}>Load more</Button>
        </div>
      {/if}
    </div>
    <div class="commit">
      {#if selected}
        {const commit = $derived(selected)}
        <div class="head">
          <Button onclick={() => copy(commit.hash)}>Copy the hash</Button>
          <Button disabled={server?.read_only} onclick={() => (asking = 'check_out')}>
            Check out this version
          </Button>
          <Button disabled={server?.read_only} onclick={() => (asking = 'revert')}>
            Revert this commit
          </Button>
        </div>
        {#if text !== undefined}<div class="text">
            {#key commit}<Diff {text} />{/key}
          </div>{/if}
      {/if}
    </div>
  </div>
{/if}

<ConfirmDialog
  open={asking === 'revert'}
  title="Revert {selected?.short ?? ''} on {server?.name ?? ''}?"
  message={`“${selected?.subject ?? ''}”\n\nA new commit takes back what this one changed. It exists only on the server until you push.`}
  confirmLabel="Revert"
  onconfirm={() => {
    asking = undefined;
    void repo.change({ do: 'revert', commit: selected?.hash }, 'Reverted.');
  }}
  oncancel={() => (asking = undefined)}
/>
<ConfirmDialog
  open={asking === 'check_out'}
  title="Check out {selected?.short ?? ''} on {server?.name ?? ''}?"
  message={`“${selected?.subject ?? ''}”\n\nThe files change to this version. The server is then on no branch; switch to a branch to pull again.`}
  confirmLabel="Check out"
  onconfirm={() => {
    asking = undefined;
    void repo.change(
      { do: 'check_out', target: selected?.hash },
      `Now at ${selected?.short ?? ''}.`,
    );
  }}
  oncancel={() => (asking = undefined)}
/>

<style>
  .history {
    display: grid;
    flex: 1;
    grid-template-columns: minmax(240px, 380px) minmax(0, 1fr);
    min-height: 0;
  }
  .list {
    min-height: 0;
    overflow: auto;
    border-right: var(--border);
  }
  .more {
    padding: var(--s-3);
  }
  .commit {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
    padding: var(--s-2) var(--s-3);
    border-bottom: var(--border);
  }
  .text {
    flex: 1;
    min-height: 0;
  }
</style>
