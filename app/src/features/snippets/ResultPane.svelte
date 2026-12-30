<script lang="ts">
  import { Button } from '$lib/design';
  import type { Run } from '$lib/stores/run.svelte';
  import { servers } from '$lib/stores/servers.svelte';

  interface Props {
    run: Run;
  }

  let { run }: Props = $props();

  const LABELS = {
    running: 'Running',
    done: 'Finished',
    failed: 'Failed',
    cancelled: 'Cancelled',
  };
  const name = $derived(servers.get(run.server)?.name ?? '');
</script>

<section aria-label={name}>
  <header>
    <span class={['dot', run.state]} aria-hidden="true"></span>
    <h3>{name}</h3>
    <span class="state">{LABELS[run.state]}</span>
    {#if run.state === 'running'}<Button onclick={() => run.cancel()}>Cancel</Button>{/if}
  </header>
  <div class="screen" {@attach (host) => run.show(host)}></div>
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    min-width: 0;
    height: 260px;
    overflow: hidden;
    border: var(--border);
    border-radius: var(--r-1);
  }
  header {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--s-2);
    min-height: 40px;
    padding: 0 var(--s-3);
    border-bottom: var(--border);
  }
  h3 {
    flex: 1;
    overflow: hidden;
    font-size: var(--fs-13);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .state {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .screen {
    flex: 1;
    min-height: 0;
    padding: var(--s-2);
    background: var(--bg-0);
  }
  .screen :global(.terminal-screen) {
    height: 100%;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: var(--r-round);
    background: var(--text-2);
  }
  .running {
    background: var(--warn);
  }
  .done {
    background: var(--ok);
  }
  .failed {
    border-radius: 2px;
    background: var(--danger);
  }
</style>
