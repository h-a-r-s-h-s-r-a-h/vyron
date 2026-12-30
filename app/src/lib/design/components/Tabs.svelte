<script lang="ts" generics="Id extends string">
  import { untrack } from 'svelte';

  import Ellipsis from '@lucide/svelte/icons/ellipsis';

  import type { TabItem } from '../types';
  import Menu from './Menu.svelte';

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

  /** Between two tabs, and the button for those that do not fit. */
  const GAP = 4;
  const MORE = 40;

  let bar = $state<HTMLElement>();
  let list = $state<HTMLElement>();
  let room = $state(0);
  let widths = $state<Partial<Record<Id, number>>>({});
  let menuAt = $state<{ x: number; y: number }>();

  const widthOf = (tab: TabItem<Id>) => (widths[tab.id] ?? 0) + GAP;
  const visible = $derived.by(() => {
    if (!room || tabs.reduce((sum, tab) => sum + widthOf(tab), -GAP) <= room) return tabs;
    // The active tab is always there; the others in their order while there is room.
    const current = tabs.find((tab) => tab.id === active);
    let left = room - MORE - (current ? widthOf(current) : 0);
    let full = false;
    return tabs.filter((tab) => {
      if (tab === current) return true;
      left -= widthOf(tab);
      full ||= left < 0;
      return !full;
    });
  });
  /** Remembers how wide each tab is, also for when it is in the menu. */
  function measure() {
    room = bar?.clientWidth ?? 0;
    const buttons = [...(list?.children ?? [])] as HTMLElement[];
    const now = visible.map((tab, index) => [tab.id, buttons[index]?.offsetWidth ?? 0] as const);
    if (now.some(([id, width]) => width && widths[id] !== width))
      widths = { ...widths, ...Object.fromEntries(now.filter(([, width]) => width)) };
  }
  $effect(() => {
    void tabs;
    untrack(measure);
  });
  $effect(() => {
    if (!bar) return;
    // In the next frame, because the answer changes the size again.
    const observer = new ResizeObserver(() => requestAnimationFrame(measure));
    observer.observe(bar);
    return () => observer.disconnect();
  });
  const hidden = $derived(tabs.filter((tab) => !visible.includes(tab)));

  function openMenu(event: MouseEvent) {
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
    menuAt = { x: box.left, y: box.bottom + 4 };
  }

  // Arrow keys move between tabs; only the active tab is in the Tab order.
  function onKeydown(event: KeyboardEvent) {
    const index = visible.findIndex((tab) => tab.id === active);
    let next: number;
    if (event.key === 'ArrowRight') next = (index + 1) % visible.length;
    else if (event.key === 'ArrowLeft') next = (index - 1 + visible.length) % visible.length;
    else if (event.key === 'Home') next = 0;
    else if (event.key === 'End') next = visible.length - 1;
    else return;
    event.preventDefault();
    const tab = visible[next];
    if (!tab) return;
    onselect(tab.id);
    list?.querySelectorAll<HTMLElement>('[role="tab"]')[next]?.focus();
  }
</script>

<div class="bar" bind:this={bar}>
  <div
    class="tabs"
    role="tablist"
    aria-label={label}
    bind:this={list}
    onkeydown={onKeydown}
    tabindex="-1"
  >
    {#each visible as tab (tab.id)}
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
  {#if hidden.length}
    <button
      type="button"
      class="more"
      aria-haspopup="menu"
      aria-label="More: {hidden.map((tab) => tab.label).join(', ')}"
      onclick={openMenu}
    >
      <Ellipsis size={16} />
    </button>
  {/if}
</div>
<Menu
  at={menuAt}
  items={hidden.map((tab) => ({ label: tab.label, run: () => onselect(tab.id) }))}
  label="More of {label}"
  onclose={() => (menuAt = undefined)}
/>

<style>
  /* As wide as there is room, or the tabs could not know what fits. */
  .bar {
    display: flex;
    flex: 1;
    width: 100%;
    min-width: 0;
    height: 100%;
    overflow: hidden;
  }
  .tabs {
    display: flex;
    align-items: stretch;
    gap: var(--s-1);
    height: 100%;
  }
  .more {
    flex: none;
    width: 36px;
    justify-content: center;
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
