<script lang="ts">
  import type { Component } from 'svelte';

  import GitBranch from '@lucide/svelte/icons/git-branch';
  import History from '@lucide/svelte/icons/history';
  import LayoutGrid from '@lucide/svelte/icons/layout-grid';
  import Plus from '@lucide/svelte/icons/plus';
  import Settings from '@lucide/svelte/icons/settings';
  import SquareTerminal from '@lucide/svelte/icons/square-terminal';

  import { Button, IconButton, Tooltip } from '$lib/design';
  import { layout, type View } from '$lib/stores/layout.svelte';

  import { notBuiltYet } from './pending';

  interface Item {
    view: View;
    label: string;
    icon: Component<{ size?: number | string }>;
  }

  const TOOLS: Item[] = [
    { view: 'accounts', label: 'Git accounts', icon: GitBranch },
    { view: 'snippets', label: 'Snippets', icon: SquareTerminal },
    { view: 'activity', label: 'Activity', icon: History },
    { view: 'settings', label: 'Settings', icon: Settings },
  ];
  const HOME: Item = { view: 'home', label: 'All servers', icon: LayoutGrid };

  const expanded = $derived(layout.railExpanded);
  const addServer = () => notBuiltYet('Adding a server');
</script>

{#snippet item(entry: Item)}
  {const Icon = $derived(entry.icon)}
  {const current = $derived(layout.view === entry.view)}
  {#if expanded}
    <button
      type="button"
      class={['item', { current }]}
      aria-current={current ? 'page' : undefined}
      onclick={() => layout.show(entry.view)}
    >
      <Icon size={16} />
      <span class="label">{entry.label}</span>
    </button>
  {:else}
    <Tooltip text={entry.label} placement="right">
      <button
        type="button"
        class={['item', 'icon-only', { current }]}
        aria-label={entry.label}
        aria-current={current ? 'page' : undefined}
        onclick={() => layout.show(entry.view)}
      >
        <Icon size={16} />
      </button>
    </Tooltip>
  {/if}
{/snippet}

<nav class={['rail', { expanded }]} aria-label="Servers and tools">
  <div class="group">
    {@render item(HOME)}
  </div>

  <section class="servers" aria-label="Servers">
    {#if expanded}
      <div class="heading">
        <h2>Servers</h2>
        <IconButton label="Add server" onclick={addServer}><Plus size={16} /></IconButton>
      </div>
      <!-- Empty state: one sentence and one action. The list arrives with milestone 2. -->
      <div class="empty">
        <p>No servers yet.</p>
        <Button onclick={addServer}><Plus size={14} /> Add server</Button>
      </div>
    {:else}
      <IconButton label="Add server" placement="right" onclick={addServer}>
        <Plus size={16} />
      </IconButton>
    {/if}
  </section>

  <div class="group tools">
    {#each TOOLS as entry (entry.view)}
      {@render item(entry)}
    {/each}
  </div>
</nav>

<style>
  .rail {
    display: flex;
    flex-direction: column;
    width: var(--rail-collapsed);
    min-height: 0;
    flex: none;
    border-right: var(--border);
    background: var(--bg-1);
    transition: width var(--dur-2) var(--ease);
  }
  .rail.expanded {
    width: var(--rail-expanded);
  }
  .group {
    display: grid;
    gap: var(--s-1);
    padding: var(--s-3);
  }
  .tools {
    border-top: var(--border);
  }
  .servers {
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: center;
    min-height: 0;
    padding: 0 var(--s-3);
    overflow-y: auto;
  }
  .expanded .servers {
    align-items: stretch;
  }
  .heading {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-left: var(--s-2);
  }
  h2 {
    color: var(--text-2);
    font-size: var(--fs-12);
    font-weight: 500;
  }
  .empty {
    display: grid;
    justify-items: start;
    gap: var(--s-3);
    padding: var(--s-3) var(--s-2);
    color: var(--text-1);
  }
  .item {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    width: 100%;
    height: var(--hit);
    padding: 0 var(--s-2);
    border: 0;
    border-radius: var(--r-1);
    background: transparent;
    color: var(--text-1);
    text-align: left;
    transition:
      background var(--dur-1) var(--ease),
      color var(--dur-1) var(--ease);
  }
  .item.icon-only {
    justify-content: center;
    width: var(--hit);
    padding: 0;
  }
  .item:hover {
    background: var(--bg-3);
    color: var(--text-0);
  }
  .item.current {
    background: var(--bg-3);
    color: var(--text-0);
  }
  .label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
