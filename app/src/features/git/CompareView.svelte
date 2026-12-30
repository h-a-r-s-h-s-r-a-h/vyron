<script lang="ts">
  import { untrack } from 'svelte';

  import { Button, EmptyState, ErrorState, TextField } from '$lib/design';
  import { type GitDifference, type IpcError, toIpcError } from '$lib/ipc';
  import type { Repo } from '$lib/stores/git.svelte';
  import { servers } from '$lib/stores/servers.svelte';

  import CommitList from './CommitList.svelte';

  interface Props {
    repo: Repo;
  }

  let { repo }: Props = $props();

  const upstream = $derived(repo.status?.upstream ?? '');
  // What a pull would bring is what people want to know most often.
  let from = $state('HEAD');
  let to = $state(untrack(() => upstream) || 'HEAD');
  let result = $state.raw<GitDifference>();
  let failure = $state<IpcError>();
  let busy = $state(false);

  async function compare() {
    busy = true;
    failure = undefined;
    try {
      result = await repo.call<GitDifference>({ do: 'compare', from, to });
    } catch (thrown) {
      result = undefined;
      failure = toIpcError(thrown);
    } finally {
      busy = false;
    }
  }
  $effect(() => {
    void repo.status?.head?.hash;
    void repo.status?.behind;
    untrack(() => void compare());
  });

  const incoming = $derived(from === 'HEAD' && to === upstream && upstream !== '');
</script>

<form
  class="bar"
  onsubmit={(event) => {
    event.preventDefault();
    void compare();
  }}
>
  <TextField label="From (branch, tag or commit)" mono bind:value={from} />
  <TextField label="To" mono bind:value={to} />
  <Button type="submit" loading={busy}>Compare</Button>
  {#if incoming}
    <Button
      variant="primary"
      disabled={!result?.commits.length || servers.get(repo.server)?.read_only}
      onclick={() => repo.pull()}
    >
      Pull
    </Button>
  {/if}
</form>
{#if failure}
  <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail} />
{:else if result && result.commits.length === 0 && !result.files}
  <EmptyState
    message={incoming ? 'Nothing new to pull.' : 'No difference.'}
    detail={incoming ? 'Fetch first to ask the remote for new commits.' : ''}
  />
{:else if result}
  <div class="result">
    <div class="list">
      <h3>{result.commits.length} {result.commits.length === 1 ? 'commit' : 'commits'}</h3>
      <CommitList commits={result.commits} />
    </div>
    <div class="list">
      <h3>Files</h3>
      <pre class="selectable" data-scroll-x>{result.files}</pre>
    </div>
  </div>
{/if}

<style>
  .bar {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) auto auto;
    align-items: end;
    gap: var(--s-2);
    padding: var(--s-3);
    border-bottom: var(--border);
  }
  .result {
    display: grid;
    flex: 1;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    min-height: 0;
  }
  .list {
    min-height: 0;
    overflow: auto;
  }
  .list + .list {
    border-left: var(--border);
  }
  h3 {
    padding: var(--s-2) var(--s-3);
    color: var(--text-1);
    font-size: var(--fs-12);
  }
  pre {
    margin: 0;
    padding: 0 var(--s-3) var(--s-3);
    overflow-x: auto;
    font-family: var(--font-mono);
    font-size: var(--fs-12);
  }
</style>
