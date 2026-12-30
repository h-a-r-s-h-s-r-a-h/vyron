<script lang="ts">
  interface Props {
    text: string;
  }

  let { text }: Props = $props();

  /** More lines than this make the window slow; they are shown on request. */
  const LIMIT = 3000;
  let all = $state(false);

  const lines = $derived(text.split('\n'));
  const shown = $derived(all ? lines : lines.slice(0, LIMIT));

  function kind(line: string): string {
    if (line.startsWith('@@')) return 'place';
    if (/^(diff |index |--- |\+\+\+ |new file|deleted file|similarity|rename )/.test(line))
      return 'head';
    if (line.startsWith('+')) return 'added';
    if (line.startsWith('-')) return 'removed';
    return '';
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="diff selectable" role="region" aria-label="Changes" tabindex="0" data-scroll-x>
  {#each shown as line, index (index)}<div class={kind(line)}>{line || ' '}</div>{/each}
  {#if lines.length > shown.length}
    <button type="button" onclick={() => (all = true)}>
      Show {lines.length - shown.length} more lines
    </button>
  {/if}
</div>

<style>
  .diff {
    height: 100%;
    padding: var(--s-2) 0;
    overflow: auto;
    font-family: var(--font-mono);
    font-size: var(--fs-12);
    line-height: 1.55;
    tab-size: 4;
  }
  .diff > div {
    width: max-content;
    min-width: 100%;
    padding: 0 var(--s-3);
    white-space: pre;
  }
  .added {
    background: var(--ok-soft);
  }
  .removed {
    background: var(--danger-soft);
  }
  .place {
    color: var(--info);
  }
  .head {
    color: var(--text-2);
  }
  button {
    margin: var(--s-2) var(--s-3);
    border: 0;
    background: none;
    color: var(--accent-text);
  }
</style>
