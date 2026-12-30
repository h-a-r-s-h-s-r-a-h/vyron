<script lang="ts">
  import Bell from '@lucide/svelte/icons/bell';
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import Plus from '@lucide/svelte/icons/plus';
  import X from '@lucide/svelte/icons/x';
  import { untrack } from 'svelte';

  import { Button, EmptyState, IconButton, Menu, type MenuItem } from '$lib/design';
  import { HERE, serverCall } from '$lib/ipc';
  import { layout } from '$lib/stores/layout.svelte';
  import { report, servers } from '$lib/stores/servers.svelte';
  import { snippets } from '$lib/stores/snippets.svelte';
  import { preferences } from '$lib/stores/settings.svelte';
  import { panes } from '$lib/stores/terminal-layout';
  import type { TerminalSession } from '$lib/stores/terminal-session.svelte';
  import { type TerminalTab, terminals } from '$lib/stores/terminals.svelte';

  import NameDialog from '../files/NameDialog.svelte';
  import BroadcastDialog from './BroadcastDialog.svelte';
  import PaneTreeView from './PaneTreeView.svelte';
  import PasteDialog from './PasteDialog.svelte';
  import SearchBar from './SearchBar.svelte';

  interface Multiplexed {
    tool: 'tmux' | 'screen';
    name: string;
    note: string;
  }

  let menu = $state<{ at: { x: number; y: number }; items: MenuItem[] }>();
  let renaming = $state.raw<TerminalSession>();
  let choosing = $state(false);
  let bar = $state<HTMLDivElement>();

  // A terminal opens on the server one looks at, or on the one of the current terminal.
  const target = $derived(
    layout.view === 'server' && layout.serverId
      ? servers.get(layout.serverId)
      : (servers.get(terminals.current?.active.server ?? '') ?? servers.connected[0]),
  );

  $effect(() => {
    void preferences.current;
    untrack(() => terminals.setZoom(terminals.zoom));
  });
  $effect(() => {
    if (layout.dockOpen && layout.dockTab === 'terminal' && terminals.current)
      untrack(() => terminals.seen());
  });

  function below(event: MouseEvent) {
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
    return { x: box.left, y: box.bottom + 4 };
  }

  async function openMenu(event: MouseEvent) {
    const at = below(event);
    const items: MenuItem[] = servers.connected.map((server) => ({
      label: `New terminal on ${server.name}`,
      run: () => void terminals.open(server.id),
    }));
    items.push({ label: 'New terminal on this computer', run: () => void terminals.open(HERE) });
    if (target)
      items.push({
        label: 'Run a snippet',
        disabled: target.read_only,
        run: () => snippets.ask({ server: target.id }),
      });
    items.push({
      label: 'Type into several terminals',
      separator: true,
      disabled: terminals.all.length < 2,
      run: () => (choosing = true),
    });
    const probe = target && servers.probe(target.id);
    if (target && probe?.tools.some((tool) => tool === 'tmux' || tool === 'screen')) {
      const { id } = target;
      try {
        const list = await serverCall<Multiplexed[]>(id, 'terminals', { do: 'sessions' });
        items.push(
          ...list.map(({ tool, name, note }, index) => ({
            label: `Join ${tool} session ${name} (${note})`,
            separator: index === 0,
            run: () =>
              void terminals.open(id, { kind: 'terminal', attach: { tool, name } }, { name }),
          })),
        );
      } catch (thrown) {
        report(thrown);
      }
    }
    menu = { at, items };
  }

  function paneMenu(event: MouseEvent, session: TerminalSession) {
    event.preventDefault();
    const at = { x: event.clientX, y: event.clientY };
    menu = {
      at,
      items: [
        {
          label: 'Copy',
          shortcut: 'mod+shift+c',
          disabled: !session.term.hasSelection(),
          run: () => void terminals.copy(session),
        },
        {
          label: 'Paste',
          shortcut: 'mod+shift+v',
          run: () =>
            void navigator.clipboard
              .readText()
              .then((text) => terminals.paste(session, text))
              .catch(report),
        },
        { label: 'Select all', run: () => session.term.selectAll() },
        { label: 'Search', shortcut: 'mod+shift+f', run: () => (terminals.searching = true) },
        { label: 'Clear', run: () => session.term.clear() },
        {
          label: 'Split side by side',
          separator: true,
          shortcut: 'mod+shift+d',
          run: () => void terminals.splitPane(session, 'row'),
        },
        {
          label: 'Split stacked',
          shortcut: 'mod+shift+e',
          run: () => void terminals.splitPane(session, 'column'),
        },
        { label: 'Rename', separator: true, run: () => (renaming = session) },
        { label: 'Close', shortcut: 'mod+shift+w', run: () => terminals.close(session) },
      ],
    };
  }

  function tabMenu(event: MouseEvent, tab: TerminalTab) {
    event.preventDefault();
    const index = terminals.tabs.indexOf(tab);
    menu = {
      at: { x: event.clientX, y: event.clientY },
      items: [
        { label: 'Rename', run: () => (renaming = tab.active) },
        {
          label: 'Move left',
          separator: true,
          disabled: index === 0,
          run: () => terminals.moveTab(tab, index - 1),
        },
        {
          label: 'Move right',
          disabled: index === terminals.tabs.length - 1,
          run: () => terminals.moveTab(tab, index + 1),
        },
        { label: 'Close', separator: true, run: () => terminals.closeTab(tab) },
      ],
    };
  }

  /** Dragging a tab over another one takes its place. */
  function drag(event: PointerEvent, tab: TerminalTab) {
    if (event.button !== 0) return;
    const move = (next: PointerEvent) => {
      const tabs = [...(bar?.querySelectorAll<HTMLElement>('.tab') ?? [])];
      const over = tabs.findIndex((element) => {
        const box = element.getBoundingClientRect();
        return next.clientX >= box.left && next.clientX < box.right;
      });
      if (over >= 0 && terminals.tabs[over]?.id !== tab.id) terminals.moveTab(tab, over);
    };
    const stop = () => {
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', stop);
    };
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', stop);
  }

  const some = (tab: TerminalTab, what: 'unseen' | 'rang') =>
    panes(tab.tree).some((session) => session[what]);
</script>

<div class="terminals">
  {#if terminals.tabs.length}
    <div class="bar">
      <div bind:this={bar} class="tabs" role="tablist" aria-label="Terminals" data-scroll-x>
        {#each terminals.tabs as tab (tab.id)}
          {const label = $derived(terminals.label(tab.active))}
          <div
            class={['tab', { selected: terminals.current?.id === tab.id }]}
            data-color={servers.get(tab.active.server)?.color}
            role="presentation"
            oncontextmenu={(event) => tabMenu(event, tab)}
            onpointerdown={(event) => drag(event, tab)}
          >
            <button
              type="button"
              role="tab"
              aria-selected={terminals.current?.id === tab.id}
              title={tab.active.title || label}
              onclick={() => terminals.show(tab)}
              ondblclick={() => (renaming = tab.active)}
            >
              {label}
              {#if some(tab, 'rang')}<Bell size={12} aria-label="The bell rang" />
              {:else if some(tab, 'unseen')}<span class="dot" role="img" aria-label="New output"
                ></span>{/if}
            </button>
            <button
              type="button"
              class="close"
              aria-label="Close {label}"
              onclick={() => terminals.closeTab(tab)}
            >
              <X size={12} />
            </button>
          </div>
        {/each}
      </div>
      {#if terminals.broadcasting}
        <div class="broadcast" role="status">
          Typing goes to {terminals.joined.length} terminals
          <Button onclick={() => terminals.stopBroadcast()}>Stop</Button>
        </div>
      {/if}
      {#if target}
        <IconButton
          label="New terminal on {target.name}"
          shortcut="mod+shift+t"
          onclick={() => terminals.open(target.id)}
        >
          <Plus size={16} />
        </IconButton>
      {/if}
      <IconButton label="More ways to open" aria-haspopup="menu" onclick={openMenu}>
        <ChevronDown size={16} />
      </IconButton>
    </div>
    {#if terminals.current}
      {#key terminals.current.id}
        <div class="body">
          <PaneTreeView tab={terminals.current} tree={terminals.current.tree} onmenu={paneMenu} />
          {#if terminals.searching}<SearchBar />{/if}
        </div>
      {/key}
    {/if}
  {:else}
    <EmptyState message="No terminal is open." detail={target ? '' : 'Connect to a server first.'}>
      {#snippet action()}
        {#if target}
          <Button onclick={() => terminals.open(target.id)}>Open one on {target.name}</Button>
        {/if}
        <Button variant="ghost" onclick={() => terminals.open(HERE)}>
          Open one on this computer
        </Button>
      {/snippet}
    </EmptyState>
  {/if}
</div>

<Menu
  at={menu?.at}
  items={menu?.items ?? []}
  label="Terminal actions"
  onclose={() => (menu = undefined)}
/>
<PasteDialog />
{#if choosing}<BroadcastDialog onclose={() => (choosing = false)} />{/if}
{#if renaming}
  {const session = $derived(renaming)}
  <NameDialog
    title="Rename this terminal"
    label="Name"
    value={terminals.label(session)}
    confirmLabel="Rename"
    onsubmit={(name) => {
      session.name = name.trim();
      return Promise.resolve();
    }}
    onclose={() => (renaming = undefined)}
  />
{/if}

<style>
  .terminals {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .bar {
    display: flex;
    flex: none;
    align-items: center;
    height: 34px;
    border-bottom: var(--border);
    background: var(--bg-1);
  }
  .tabs {
    display: flex;
    flex: 1;
    min-width: 0;
    height: 100%;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .tab {
    display: flex;
    flex: none;
    max-width: 220px;
    border-right: var(--border);
    border-bottom: 2px solid var(--mark-color, transparent);
    color: var(--text-1);
  }
  .tab[data-color='violet'] {
    --mark-color: var(--brand-violet);
  }
  .tab[data-color='indigo'] {
    --mark-color: var(--brand-indigo);
  }
  .tab[data-color='blue'] {
    --mark-color: var(--brand-blue);
  }
  .tab[data-color='sky'] {
    --mark-color: var(--brand-sky);
  }
  .tab.selected {
    background: var(--bg-0);
    color: var(--text-0);
  }
  .tab button {
    overflow: hidden;
    padding: 0 var(--s-1) 0 var(--s-3);
    border: 0;
    background: none;
    color: inherit;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tab .close {
    flex: none;
    width: 28px;
    padding: 0;
  }
  .dot {
    display: inline-block;
    width: 7px;
    height: 7px;
    margin-left: var(--s-1);
    border-radius: var(--r-round);
    background: var(--info);
  }
  .broadcast {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    padding: 0 var(--s-3);
    color: var(--warn);
    white-space: nowrap;
  }
  .body {
    position: relative;
    flex: 1;
    min-height: 0;
  }
</style>
