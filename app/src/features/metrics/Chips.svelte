<script lang="ts">
  import { formatPercent } from '$lib/metrics';
  import { metrics } from '$lib/stores/metrics.svelte';

  interface Props {
    server: string;
  }

  let { server }: Props = $props();

  const sample = $derived(metrics.sample(server));
  const disk = $derived(Math.max(0, ...(sample?.mounts ?? []).map((mount) => mount.percent)));
  const chips = $derived(
    sample
      ? [
          { label: 'CPU', value: sample.cpu.total, full: 'CPU' },
          { label: 'Mem', value: sample.memory.percent, full: 'Memory' },
          { label: 'Disk', value: disk, full: 'Fullest disk' },
        ]
      : [],
  );
</script>

{#if chips.length}
  <dl>
    {#each chips as chip (chip.label)}
      <div title={chip.full}>
        <dt>{chip.label}</dt>
        <dd class={{ warn: chip.value >= 90 }}>{formatPercent(chip.value)}</dd>
      </div>
    {/each}
  </dl>
{/if}

<style>
  dl {
    display: flex;
    gap: var(--s-3);
    margin: 0;
    font-size: var(--fs-12);
    white-space: nowrap;
  }
  div {
    display: flex;
    gap: var(--s-1);
  }
  dt {
    color: var(--text-2);
  }
  dd {
    min-width: 32px;
    margin: 0;
    color: var(--text-1);
    font-variant-numeric: tabular-nums;
  }
  .warn {
    color: var(--warn);
  }
</style>
