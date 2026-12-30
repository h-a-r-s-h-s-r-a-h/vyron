<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    title: string;
    value: string;
    /** Shown instead of one value when the chart has two lines. */
    legend?: { name: string; value: string }[];
    /** Smaller numbers under the chart. */
    facts: { label: string; value: string; warn?: boolean }[];
    children: Snippet;
    extra?: Snippet;
  }

  let { title, value, legend, facts, children, extra }: Props = $props();
</script>

<section class="tile" aria-label={title}>
  <header>
    <h2>{title}</h2>
    {#if legend}
      {#each legend as entry, index (entry.name)}
        <span class="entry">
          <i style:background="var(--chart-{index + 1})"></i>{entry.name}
          <b>{entry.value}</b>
        </span>
      {/each}
    {:else}
      <b class="value">{value}</b>
    {/if}
  </header>
  {@render children()}
  {@render extra?.()}
  <dl>
    {#each facts as fact (fact.label)}
      <div>
        <dt>{fact.label}</dt>
        <dd class={{ warn: fact.warn }}>{fact.value}</dd>
      </div>
    {/each}
  </dl>
</section>

<style>
  .tile {
    display: grid;
    align-content: start;
    gap: var(--s-3);
    min-width: 0;
    padding: var(--s-4);
    border: var(--border);
    border-radius: var(--r-2);
    background: var(--bg-1);
  }
  header {
    display: flex;
    align-items: baseline;
    gap: var(--s-4);
    min-height: 26px;
  }
  h2 {
    flex: 1;
    font-size: var(--fs-13);
    font-weight: 600;
  }
  .value {
    font-size: var(--fs-20);
    font-variant-numeric: tabular-nums;
  }
  .entry {
    color: var(--text-1);
    font-size: var(--fs-12);
    white-space: nowrap;
  }
  .entry b {
    display: inline-block;
    min-width: 64px;
    color: var(--text-0);
    font-size: var(--fs-13);
    font-variant-numeric: tabular-nums;
    text-align: right;
  }
  i {
    display: inline-block;
    width: 8px;
    height: 8px;
    margin-right: var(--s-1);
    border-radius: 2px;
  }
  dl {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-1) var(--s-4);
    margin: 0;
    font-size: var(--fs-12);
  }
  dl div {
    display: flex;
    gap: var(--s-1);
  }
  dt {
    color: var(--text-2);
  }
  dd {
    margin: 0;
    color: var(--text-1);
    font-variant-numeric: tabular-nums;
  }
  dd.warn {
    color: var(--warn);
  }
</style>
