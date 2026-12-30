<script lang="ts">
  import X from '@lucide/svelte/icons/x';

  import { EmptyState } from '$lib/design';
  import { logs } from '$lib/stores/logs.svelte';
  import { servers } from '$lib/stores/servers.svelte';

  import LogView from './LogView.svelte';
</script>

{#if logs.current}
  <div class="logs">
    <div class="tabs" role="tablist" aria-label="Logs" data-scroll-x>
      {#each logs.list as log (log.key)}
        <div class={['tab', { selected: log === logs.current }]}>
          <button
            type="button"
            role="tab"
            aria-selected={log === logs.current}
            onclick={() => logs.show(log)}
          >
            {servers.get(log.source.server)?.name ?? ''}: {log.source.title}
          </button>
          <button
            type="button"
            class="close"
            aria-label="Close {log.source.title}"
            onclick={() => logs.close(log)}
          >
            <X size={12} />
          </button>
        </div>
      {/each}
    </div>
    {#key logs.current.key}<LogView log={logs.current} />{/key}
  </div>
{:else}
  <EmptyState
    message="No log is being followed."
    detail="Follow a log file, a container or a service to see it here."
  />
{/if}

<style>
  .logs {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .tabs {
    display: flex;
    flex: none;
    overflow-x: auto;
    border-bottom: var(--border);
  }
  .tab {
    display: flex;
    flex: none;
    align-items: center;
    height: 32px;
    border-right: var(--border);
    color: var(--text-1);
  }
  .tab.selected {
    background: var(--bg-3);
    color: var(--text-0);
  }
  .tab button {
    height: 100%;
    padding: 0 var(--s-1) 0 var(--s-3);
    border: 0;
    background: none;
    color: inherit;
    font-size: var(--fs-12);
    white-space: nowrap;
  }
  .tab .close {
    padding: 0 var(--s-2);
  }
</style>
