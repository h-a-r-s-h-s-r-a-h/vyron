<script lang="ts">
  import X from '@lucide/svelte/icons/x';

  import { Button, EmptyState } from '$lib/design';
  import { formatDuration } from '$lib/format';
  import { runs } from '$lib/stores/runs.svelte';
  import { servers } from '$lib/stores/servers.svelte';

  const LABELS = {
    running: 'Running',
    done: 'Done',
    failed: 'Failed',
    cancelled: 'Cancelled',
  } as const;

  const run = $derived(runs.current);
  let host = $state<HTMLDivElement>();
  $effect(() => (host && run ? run.show(host) : undefined));
</script>

{#if run}
  <div class="output">
    <ul aria-label="Commands">
      {#each [...runs.list].reverse() as entry (entry.key)}
        <li class={{ selected: entry === run }}>
          <button type="button" class="open" onclick={() => runs.show(entry)}>
            <span class="title">{entry.title}</span>
            <span class="note">
              <span class={entry.state}>{LABELS[entry.state]}</span>
              {servers.get(entry.server)?.name ?? ''}
              {entry.ended ? formatDuration((entry.ended - entry.started) / 1000) : ''}
            </span>
          </button>
          {#if entry.state !== 'running'}
            <button
              type="button"
              class="remove"
              aria-label="Remove {entry.title}"
              onclick={() => runs.remove(entry)}
            >
              <X size={12} />
            </button>
          {/if}
        </li>
      {/each}
    </ul>
    <div class="screen">
      {#if run.state === 'running'}
        <div class="cancel"><Button onclick={() => run.cancel()}>Cancel</Button></div>
      {/if}
      <div class="host" bind:this={host} role="group" aria-label="Output of {run.title}"></div>
    </div>
  </div>
{:else}
  <EmptyState
    message="No command has run yet."
    detail="Output of git, project commands and deploys appears here."
  />
{/if}

<style>
  .output {
    display: grid;
    grid-template-columns: 220px minmax(0, 1fr);
    height: 100%;
  }
  ul {
    margin: 0;
    padding: 0;
    overflow: auto;
    border-right: var(--border);
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
  }
  li.selected {
    background: var(--bg-3);
  }
  .open {
    flex: 1;
    min-width: 0;
    padding: var(--s-2) var(--s-3);
    border: 0;
    background: none;
    color: var(--text-0);
    text-align: left;
  }
  .remove {
    width: 28px;
    height: 28px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--text-1);
  }
  .title,
  .note {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .note {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .running {
    color: var(--info);
  }
  .done {
    color: var(--ok);
  }
  .failed {
    color: var(--danger);
  }
  .screen {
    position: relative;
    min-width: 0;
    min-height: 0;
  }
  .cancel {
    position: absolute;
    z-index: 1;
    top: var(--s-2);
    right: var(--s-4);
  }
  .host {
    height: 100%;
    padding: var(--s-1) 0 0 var(--s-2);
    overflow: hidden;
  }
  .host :global(.terminal-screen) {
    width: 100%;
    height: 100%;
  }
</style>
