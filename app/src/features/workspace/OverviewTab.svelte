<script lang="ts">
  import type { Probe, Server } from '$lib/ipc';

  interface Props {
    server: Server;
    probe: Probe;
  }

  let { server, probe }: Props = $props();

  const facts = $derived(
    [
      ['System', probe.os || probe.system],
      ['Kernel', `${probe.kernel} (${probe.arch})`],
      ['Host name', probe.hostname],
      ['Processor', [probe.cpu_model, `${probe.cpus} cores`].filter(Boolean).join(', ')],
      ['Logged in as', probe.user],
      ['Address', `${server.host}:${server.port}`],
    ].filter(([, value]) => value),
  );
</script>

<div class="overview">
  <dl>
    {#each facts as [name, value] (name)}
      <div>
        <dt>{name}</dt>
        <dd class="selectable">{value}</dd>
      </div>
    {/each}
  </dl>
  {#if server.notes}
    <h2>Notes</h2>
    <p class="notes selectable">{server.notes}</p>
  {/if}
</div>

<style>
  .overview {
    height: 100%;
    padding: var(--s-5);
    overflow-y: auto;
  }
  dl {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
    gap: var(--s-4);
    margin: 0;
  }
  dt {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  h2 {
    margin: var(--s-6) 0 var(--s-2);
    font-size: var(--fs-14);
  }
  .notes {
    max-width: 80ch;
    color: var(--text-1);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
