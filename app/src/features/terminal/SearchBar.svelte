<script lang="ts">
  import ArrowDown from '@lucide/svelte/icons/arrow-down';
  import ArrowUp from '@lucide/svelte/icons/arrow-up';
  import X from '@lucide/svelte/icons/x';

  import { IconButton } from '$lib/design';
  import { terminals } from '$lib/stores/terminals.svelte';

  let text = $state('');
  let missing = $state(false);
  const session = $derived(terminals.current?.active);

  function find(back: boolean, incremental = false) {
    if (!session || !text) return;
    const found = back
      ? session.search.findPrevious(text)
      : session.search.findNext(text, { incremental });
    missing = !found;
  }

  function close() {
    session?.search.clearDecorations();
    session?.term.focus();
    terminals.searching = false;
  }
</script>

<div class="search" role="search">
  <!-- svelte-ignore a11y_autofocus -->
  <input
    bind:value={text}
    aria-label="Search in the terminal"
    placeholder="Search"
    autofocus
    spellcheck="false"
    oninput={() => find(true)}
    onkeydown={(event) => {
      if (event.key === 'Enter') find(!event.shiftKey);
      else if (event.key === 'Escape') close();
      event.stopPropagation();
    }}
  />
  {#if missing && text}<span role="status">Not found</span>{/if}
  <IconButton label="Older" shortcut="Enter" onclick={() => find(true)}>
    <ArrowUp size={14} />
  </IconButton>
  <IconButton label="Newer" shortcut="shift+Enter" onclick={() => find(false)}>
    <ArrowDown size={14} />
  </IconButton>
  <IconButton label="Close the search" onclick={close}><X size={14} /></IconButton>
</div>

<style>
  .search {
    position: absolute;
    top: var(--s-1);
    right: var(--s-4);
    z-index: 1;
    display: flex;
    align-items: center;
    padding: 0 var(--s-1);
    border: var(--border);
    border-radius: var(--r-1);
    background: var(--bg-2);
    box-shadow: var(--shadow-2);
  }
  input {
    width: 180px;
    height: var(--hit);
    border: 0;
    background: none;
    color: var(--text-0);
  }
  span {
    color: var(--warn);
    font-size: var(--fs-12);
  }
</style>
