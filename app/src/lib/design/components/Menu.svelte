<script lang="ts">
  import { tick } from 'svelte';

  import type { MenuItem } from '../types';
  import Kbd from './Kbd.svelte';

  interface Props {
    /** Where to open, in window coordinates; nothing keeps the menu closed. */
    at: { x: number; y: number } | undefined;
    items: MenuItem[];
    label: string;
    onclose: () => void;
  }

  let { at, items, label, onclose }: Props = $props();

  let menu = $state<HTMLDivElement>();
  let place = $state({ left: 0, top: 0 });
  let before: Element | null = null;

  $effect(() => {
    if (!at || !menu) return;
    const { x, y } = at;
    before = document.activeElement;
    menu.showPopover();
    void tick().then(() => {
      if (!menu) return;
      const box = menu.getBoundingClientRect();
      place = {
        left: Math.max(4, Math.min(x, window.innerWidth - box.width - 4)),
        top: Math.max(4, Math.min(y, window.innerHeight - box.height - 4)),
      };
      menu.querySelector<HTMLElement>('button:not(:disabled)')?.focus();
    });
  });

  function choose(item: MenuItem) {
    onclose();
    if (before instanceof HTMLElement) before.focus();
    item.run();
  }

  function onKeydown(event: KeyboardEvent) {
    const buttons = [...(menu?.querySelectorAll<HTMLElement>('button:not(:disabled)') ?? [])];
    const index = buttons.indexOf(document.activeElement as HTMLElement);
    if (event.key === 'ArrowDown') buttons[(index + 1) % buttons.length]?.focus();
    else if (event.key === 'ArrowUp')
      buttons[(index - 1 + buttons.length) % buttons.length]?.focus();
    else if (event.key === 'Tab') onclose();
    else return;
    event.preventDefault();
    event.stopPropagation();
  }
</script>

{#if at}
  <div
    bind:this={menu}
    class="menu"
    popover="auto"
    role="menu"
    tabindex="-1"
    aria-label={label}
    style:left="{place.left}px"
    style:top="{place.top}px"
    ontoggle={(event) => event.newState === 'closed' && onclose()}
    onkeydown={onKeydown}
  >
    {#each items as item, index (index)}
      {#if item.separator}<hr />{/if}
      <button
        type="button"
        role="menuitem"
        class={{ danger: item.danger }}
        disabled={item.disabled ?? false}
        onclick={() => choose(item)}
      >
        <span>{item.label}</span>
        {#if item.shortcut}<Kbd shortcut={item.shortcut} />{/if}
      </button>
    {/each}
  </div>
{/if}

<style>
  .menu {
    position: fixed;
    min-width: 200px;
    max-width: 360px;
    max-height: calc(100vh - 8px);
    margin: 0;
    padding: var(--s-1);
    overflow-y: auto;
    border: 1px solid var(--line-strong);
    border-radius: var(--r-1);
    background: var(--bg-1);
    box-shadow: var(--shadow-2);
    color: var(--text-0);
  }
  button {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-4);
    width: 100%;
    min-height: var(--hit);
    padding: 0 var(--s-3);
    border: 0;
    border-radius: var(--r-1);
    background: transparent;
    color: inherit;
    text-align: left;
  }
  button:hover:not(:disabled),
  button:focus-visible {
    background: var(--bg-3);
  }
  button:disabled {
    opacity: 0.5;
  }
  .danger {
    color: var(--danger);
  }
  hr {
    height: 1px;
    margin: var(--s-1) 0;
    border: 0;
    background: var(--line);
  }
</style>
