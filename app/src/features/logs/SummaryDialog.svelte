<script lang="ts">
  import { untrack } from 'svelte';

  import { Button, Dialog, ErrorState, Skeleton } from '$lib/design';
  import { type IpcError, type LogSummary, type Server, serverCall, toIpcError } from '$lib/ipc';

  interface Props {
    server: Server;
    path: string;
    root: boolean;
    onclose: () => void;
  }

  let { server, path, root, onclose }: Props = $props();

  let summary = $state.raw<LogSummary>();
  let failure = $state<IpcError>();
  $effect(() => {
    void untrack(async () => {
      try {
        summary = await serverCall<LogSummary>(server.id, 'logs', { do: 'summary', path, root });
      } catch (thrown) {
        failure = toIpcError(thrown);
      }
    });
  });

  const lists = $derived(
    summary
      ? [
          { title: 'Answers', items: summary.statuses },
          { title: 'Visitors', items: summary.addresses },
          { title: 'Pages', items: summary.paths },
          { title: 'Errors of the server (500 and above)', items: summary.broken },
          { title: 'Not found (404)', items: summary.missing },
        ]
      : [],
  );
  const number = new Intl.NumberFormat();
</script>

<Dialog open title="Visits in {path.split('/').pop()} on {server.name}" {onclose} width="xl">
  {#if failure}
    <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail} />
  {:else if !summary}
    <Skeleton rows={8} label="Counting" />
  {:else}
    <p>
      {number.format(summary.total)} requests from {summary.first} to {summary.last}.
      {#if summary.other}
        {number.format(summary.other)} lines are something else and are not counted.
      {/if}
    </p>
    <div class="lists">
      {#each lists as { title, items } (title)}
        <section aria-label={title}>
          <h3>{title}</h3>
          <ol>
            {#each items.slice(0, 15) as item (item.name)}
              <li>
                <span class="name selectable" title={item.name}>{item.name}</span>
                <span class="count">{number.format(item.count)}</span>
              </li>
            {:else}
              <li class="none">None</li>
            {/each}
          </ol>
        </section>
      {/each}
    </div>
  {/if}
  {#snippet footer()}
    <Button variant="primary" onclick={onclose}>Close</Button>
  {/snippet}
</Dialog>

<style>
  p {
    margin: 0 0 var(--s-4);
  }
  .lists {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 260px), 1fr));
    gap: var(--s-5);
  }
  section {
    min-width: 0;
  }
  h3 {
    font-size: var(--fs-13);
  }
  ol {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    gap: var(--s-3);
    padding: var(--s-1) 0;
    border-bottom: var(--border);
    font-size: var(--fs-12);
  }
  .name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .count {
    font-variant-numeric: tabular-nums;
  }
  .none {
    color: var(--text-2);
  }
</style>
