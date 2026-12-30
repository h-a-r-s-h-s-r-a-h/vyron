<script lang="ts">
  import { tick } from 'svelte';

  import { crumbs } from '$lib/paths';
  import type { FilePane } from '$lib/stores/files.svelte';

  interface Props {
    pane: FilePane;
  }

  let { pane }: Props = $props();

  let editing = $state(false);
  let value = $state('');
  let input = $state<HTMLInputElement>();

  export async function edit() {
    value = pane.path;
    editing = true;
    await tick();
    input?.select();
  }

  function go() {
    editing = false;
    const path = value.trim();
    if (path.startsWith('/')) void pane.open(path);
  }
</script>

{#if editing}
  <form
    onsubmit={(event) => {
      event.preventDefault();
      go();
    }}
  >
    <input
      bind:this={input}
      bind:value
      aria-label="Path"
      spellcheck="false"
      onblur={() => (editing = false)}
      onkeydown={(event) => {
        if (event.key === 'Escape') editing = false;
        event.stopPropagation();
      }}
    />
  </form>
{:else}
  <nav aria-label="Path">
    {#each crumbs(pane.path) as crumb, index (crumb.path)}
      {#if index > 1}<span class="slash">/</span>{/if}
      <button type="button" data-drop-path={crumb.path} onclick={() => pane.open(crumb.path)}>
        {crumb.name}
      </button>
    {/each}
    <button type="button" class="rest" aria-label="Type a path" onclick={edit}></button>
  </nav>
{/if}

<style>
  nav,
  form {
    display: flex;
    flex: 1;
    align-items: center;
    min-width: 80px;
    height: var(--hit);
    overflow: hidden;
    border: var(--border);
    border-radius: var(--r-1);
    background: var(--bg-2);
  }
  /* The end of a long path matters more than its beginning. */
  nav {
    justify-content: flex-end;
  }
  nav button {
    flex: none;
    min-width: 24px;
    height: 100%;
    padding: 0 var(--s-1);
    border: 0;
    background: none;
    color: var(--text-1);
    font-family: var(--font-mono);
    font-size: var(--fs-12);
    white-space: pre;
  }
  nav button:first-child {
    padding-left: var(--s-3);
  }
  nav button:hover {
    color: var(--text-0);
  }
  nav .rest {
    flex: 1 0 24px;
    cursor: text;
  }
  .slash {
    color: var(--text-2);
  }
  input {
    width: 100%;
    height: 100%;
    padding: 0 var(--s-3);
    border: 0;
    background: none;
    color: var(--text-0);
    font-family: var(--font-mono);
    font-size: var(--fs-12);
  }
</style>
