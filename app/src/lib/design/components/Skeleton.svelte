<script lang="ts">
  interface Props {
    /** Number of placeholder rows. */
    rows?: number;
    /** Row height in pixels; match the real rows so nothing shifts when data arrives. */
    rowHeight?: number;
    /** What is loading, for screen readers. */
    label?: string;
  }

  let { rows = 3, rowHeight = 32, label = 'Loading' }: Props = $props();
  const WIDTHS = [72, 54, 88, 63, 79, 46];
</script>

<div class="skeleton" role="status" aria-label={label}>
  {#each { length: rows }, index (index)}
    <div class="row" style:height="{rowHeight}px">
      <span class="bar" style:width="{WIDTHS[index % WIDTHS.length]}%"></span>
    </div>
  {/each}
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    padding: 0 var(--s-3);
  }
  .bar {
    height: 10px;
    border-radius: var(--r-round);
    background: var(--bg-3);
    animation: breathe 900ms var(--ease) infinite alternate;
  }
  @keyframes breathe {
    to {
      opacity: 0.45;
    }
  }
</style>
