<script lang="ts">
  import ArrowDownUp from '@lucide/svelte/icons/arrow-down-up';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import ChevronUp from '@lucide/svelte/icons/chevron-up';
  import ScrollText from '@lucide/svelte/icons/scroll-text';
  import SquareTerminal from '@lucide/svelte/icons/square-terminal';
  import TextCursorInput from '@lucide/svelte/icons/text-cursor-input';

  import { EmptyState, IconButton, Tabs, type TabItem } from '$lib/design';
  import { DOCK_MAX_SHARE, DOCK_MIN_HEIGHT, layout, type DockTab } from '$lib/stores/layout.svelte';
  import { terminals } from '$lib/stores/terminals.svelte';
  import { runs } from '$lib/stores/runs.svelte';
  import { transfers } from '$lib/stores/transfers.svelte';

  import TerminalPanel from '../terminal/TerminalPanel.svelte';
  import TransfersPanel from '../transfers/TransfersPanel.svelte';
  import OutputPanel from './OutputPanel.svelte';

  const TABS: TabItem<DockTab>[] = $derived([
    { id: 'terminal', label: 'Terminal', icon: SquareTerminal, count: terminals.all.length },
    { id: 'output', label: 'Output', icon: TextCursorInput, count: runs.active },
    { id: 'transfers', label: 'Transfers', icon: ArrowDownUp, count: transfers.active },
    { id: 'logs', label: 'Logs', icon: ScrollText },
  ]);

  const EMPTY: Record<
    Exclude<DockTab, 'transfers' | 'terminal' | 'output'>,
    { message: string; detail: string }
  > = {
    logs: {
      message: 'No log is being followed.',
      detail: 'Follow a log file or a service journal to see it here.',
    },
  };

  const KEY_STEP = 16;
  const panelId = (tab: DockTab) => `dock-panel-${tab}`;

  let dragging = $state(false);
  const maxHeight = $derived(Math.floor(window.innerHeight * DOCK_MAX_SHARE));

  function select(tab: DockTab) {
    // Clicking the tab that is already showing folds the dock away, like an editor panel.
    if (layout.dockOpen && layout.dockTab === tab) layout.dockOpen = false;
    else layout.openDock(tab);
  }

  function onPointerDown(event: PointerEvent) {
    if (event.button !== 0) return;
    dragging = true;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  }

  function onPointerMove(event: PointerEvent) {
    if (dragging) layout.resizeDock(window.innerHeight - event.clientY);
  }

  function onResizeKey(event: KeyboardEvent) {
    if (event.key === 'ArrowUp') layout.resizeDock(layout.dockHeight + KEY_STEP);
    else if (event.key === 'ArrowDown') layout.resizeDock(layout.dockHeight - KEY_STEP);
    else return;
    event.preventDefault();
  }
</script>

<section class={['dock', { open: layout.dockOpen, dragging }]} aria-label="Dock">
  {#if layout.dockOpen}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div
      class="resize"
      role="separator"
      aria-orientation="horizontal"
      aria-label="Resize the dock"
      aria-valuemin={DOCK_MIN_HEIGHT}
      aria-valuemax={maxHeight}
      aria-valuenow={layout.dockHeight}
      tabindex="0"
      onpointerdown={onPointerDown}
      onpointermove={onPointerMove}
      onpointerup={() => (dragging = false)}
      onpointercancel={() => (dragging = false)}
      onkeydown={onResizeKey}
    ></div>
  {/if}

  <div class="bar">
    <Tabs tabs={TABS} active={layout.dockTab} label="Dock" onselect={select} {panelId} />
    <IconButton
      label={layout.dockOpen ? 'Hide the dock' : 'Show the dock'}
      shortcut="mod+`"
      placement="top"
      aria-expanded={layout.dockOpen}
      onclick={() => layout.toggleDock()}
    >
      {#if layout.dockOpen}<ChevronDown size={16} />{:else}<ChevronUp size={16} />{/if}
    </IconButton>
  </div>

  <!-- Panels stay mounted while hidden, so terminals keep running when the dock is folded. -->
  <div class="panels" style:height="{layout.dockHeight}px" hidden={!layout.dockOpen}>
    {#each TABS as tab (tab.id)}
      <div
        id={panelId(tab.id)}
        class="panel"
        role="tabpanel"
        aria-label={tab.label}
        hidden={layout.dockTab !== tab.id}
      >
        {#if tab.id === 'transfers'}
          <TransfersPanel />
        {:else if tab.id === 'terminal'}
          <TerminalPanel />
        {:else if tab.id === 'output'}
          <OutputPanel />
        {:else}
          <EmptyState message={EMPTY[tab.id].message} detail={EMPTY[tab.id].detail} />
        {/if}
      </div>
    {/each}
  </div>
</section>

<style>
  .dock {
    position: relative;
    z-index: var(--z-dock);
    display: flex;
    flex: none;
    flex-direction: column;
    min-width: 0;
    border-top: var(--border);
    background: var(--bg-1);
  }
  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-2);
    height: 36px;
    padding: 0 var(--s-2);
  }
  .panels {
    min-height: 0;
    border-top: var(--border);
    background: var(--bg-0);
  }
  .panel {
    height: 100%;
    overflow: auto;
  }
  .panels[hidden],
  .panel[hidden] {
    display: none;
  }
  .resize {
    position: absolute;
    top: -3px;
    right: 0;
    left: 0;
    height: 6px;
    cursor: row-resize;
    touch-action: none;
  }
  .resize:hover,
  .resize:focus-visible,
  .dragging .resize {
    background: var(--accent);
  }
  .resize:focus-visible {
    outline: none;
  }
</style>
