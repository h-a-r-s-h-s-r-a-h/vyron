<script lang="ts" generics="Id extends string">
  import type { TabItem } from '../types';

  interface Props {
    tabs: TabItem<Id>[];
    active: Id;
    /** What this group of tabs is, for screen readers. */
    label: string;
    onselect: (id: Id) => void;
    /** `panelId(id)` must be the id of the element each tab controls. */
    panelId?: (id: Id) => string;
  }

  let { tabs, active, label, onselect, panelId }: Props = $props();

  let list = $state<HTMLElement>();

  // Arrow keys move between tabs; only the active tab is in the Tab order.
  function onKeydown(event: KeyboardEvent) {
    const index = tabs.findIndex((tab) => tab.id === active);
    let next: number;
    if (event.key === 'ArrowRight') next = (index + 1) % tabs.length;
    else if (event.key === 'ArrowLeft') next = (index - 1 + tabs.length) % tabs.length;
    else if (event.key === 'Home') next = 0;
    else if (event.key === 'End') next = tabs.length - 1;
    else return;
    event.preventDefault();
    const tab = tabs[next];
    if (!tab) return;
    onselect(tab.id);
    list?.querySelectorAll<HTMLElement>('[role="tab"]')[next]?.focus();
  }
</script>

<div
  class="tabs"
  role="tablist"
  aria-label={label}
  bind:this={list}
  onkeydown={onKeydown}
  tabindex="-1"
>
  {#each tabs as tab (tab.id)}
    {const selected = $derived(tab.id === active)}
    <button
      type="button"
      role="tab"
      class={{ selected }}
      aria-selected={selected}
      aria-controls={panelId?.(tab.id)}
      tabindex={selected ? 0 : -1}
      onclick={() => onselect(tab.id)}
    >
      {#if tab.icon}{const Icon = $derived(tab.icon)}<Icon size={14} />{/if}
      <span>{tab.label}</span>
      {#if tab.count}<span class="count">{tab.count}</span>{/if}
    </button>
  {/each}
</div>

<style>
  .tabs {
    display: flex;
    align-items: stretch;
    gap: var(--s-1);
    min-width: 0;
    height: 100%;
    overflow-x: auto;
    scrollbar-width: none;
  }
  button {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: var(--s-2);
    min-height: var(--hit);
    padding: 0 var(--s-3);
    border: 0;
    border-radius: var(--r-1);
    background: transparent;
    color: var(--text-1);
    font-weight: 500;
    white-space: nowrap;
    transition: color var(--dur-1) var(--ease);
  }
  button:hover {
    color: var(--text-0);
  }
  button.selected {
    color: var(--text-0);
  }
  /* The selected tab is marked by a bar, not by colour alone. */
  button.selected::after {
    content: '';
    position: absolute;
    right: var(--s-3);
    bottom: 0;
    left: var(--s-3);
    height: 2px;
    border-radius: var(--r-round);
    background: var(--accent-text);
  }
  button:focus-visible {
    outline-offset: -2px;
  }
  .count {
    min-width: 18px;
    padding: 0 var(--s-1);
    border-radius: var(--r-round);
    background: var(--bg-3);
    color: var(--text-1);
    font-size: var(--fs-11);
    line-height: 18px;
    text-align: center;
  }
</style>
