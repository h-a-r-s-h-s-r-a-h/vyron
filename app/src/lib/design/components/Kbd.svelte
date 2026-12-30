<script lang="ts">
  import { shortcutKeys, shortcutText } from '../shortcut';

  interface Props {
    /** Neutral form, e.g. "mod+k". Shown as Ctrl K or ⌘ K depending on the system. */
    shortcut: string;
  }

  let { shortcut }: Props = $props();
</script>

<kbd class="keys" role="img" aria-label={shortcutText(shortcut)}>
  {#each shortcutKeys(shortcut) as key (key)}<span class="key" aria-hidden="true">
      {key}
    </span>{/each}
</kbd>

<style>
  .keys {
    display: inline-flex;
    gap: 2px;
    font-family: var(--font-ui);
    font-size: var(--fs-11);
  }
  .key {
    min-width: 18px;
    padding: 0 var(--s-1);
    border: 1px solid var(--line-strong);
    border-radius: 4px;
    background: var(--bg-1);
    color: var(--text-1);
    line-height: 16px;
    text-align: center;
  }
</style>
