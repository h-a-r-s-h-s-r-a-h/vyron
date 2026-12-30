<script lang="ts">
  import Lock from '@lucide/svelte/icons/lock';
  import PanelLeft from '@lucide/svelte/icons/panel-left';
  import Search from '@lucide/svelte/icons/search';

  import { IconButton, Kbd, Mark, StatusDot } from '$lib/design';
  import { layout } from '$lib/stores/layout.svelte';
  import { servers } from '$lib/stores/servers.svelte';
  import { session } from '$lib/stores/session.svelte';
  import { ui } from '$lib/stores/ui.svelte';

  const count = $derived(servers.connected.length);
</script>

<header class="titlebar">
  <div class="left">
    <span class="mark"><Mark height={20} /></span>
    {#if layout.widthClass === 'wide'}
      <IconButton
        label={layout.railExpanded ? 'Collapse the server list' : 'Expand the server list'}
        shortcut="mod+b"
        aria-pressed={layout.railExpanded}
        onclick={() => layout.toggleRail()}
      >
        <PanelLeft size={16} />
      </IconButton>
    {/if}
  </div>

  <!-- Looks like a search field, opens the command palette. -->
  <button
    type="button"
    class="palette"
    aria-haspopup="dialog"
    onclick={() => (ui.paletteOpen = true)}
  >
    <Search size={14} aria-hidden="true" />
    <span class="hint">Search or run a command</span>
    <Kbd shortcut="mod+k" />
  </button>

  <div class="right">
    <span class="status">
      <StatusDot state={count ? 'connected' : 'disconnected'} />
      <span class="status-text">
        {count === 0 ? 'No servers' : count === 1 ? '1 server' : `${count} servers`} connected
      </span>
    </span>
    {#if session.appLock}
      <IconButton label="Lock VYRON" shortcut="mod+shift+l" onclick={() => session.lock()}>
        <Lock size={16} />
      </IconButton>
    {/if}
  </div>
</header>

<style>
  .titlebar {
    display: grid;
    grid-template-columns: 1fr minmax(0, 420px) 1fr;
    align-items: center;
    gap: var(--s-3);
    height: var(--titlebar-h);
    padding: 0 var(--s-3);
    border-bottom: var(--border);
    background: var(--bg-1);
  }
  .left,
  .right {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    min-width: 0;
  }
  .right {
    justify-content: flex-end;
  }
  .mark {
    flex: none;
    margin-right: var(--s-2);
  }
  .palette {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    width: 100%;
    height: 28px;
    padding: 0 var(--s-2) 0 var(--s-3);
    border: var(--border);
    border-radius: var(--r-1);
    background: var(--bg-2);
    color: var(--text-2);
    transition:
      border-color var(--dur-1) var(--ease),
      color var(--dur-1) var(--ease);
  }
  .palette:hover {
    border-color: var(--line-strong);
    color: var(--text-1);
  }
  .hint {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .status {
    display: inline-flex;
    align-items: center;
    gap: var(--s-2);
    min-width: 0;
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .status-text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* Narrow windows: the dot alone carries the state (it has an accessible name). */
  @media (max-width: 1023px) {
    .status-text {
      display: none;
    }
  }
</style>
