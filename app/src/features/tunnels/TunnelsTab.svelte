<script lang="ts">
  import { untrack } from 'svelte';

  import { Button, EmptyState, Menu, type MenuItem, Skeleton, toasts } from '$lib/design';
  import { openLink, type Server, type TunnelView } from '$lib/ipc';
  import { localAddress, tunnels } from '$lib/stores/tunnels.svelte';

  import type { Question } from '../workspace/ask';
  import AskDialog from '../workspace/AskDialog.svelte';
  import TunnelDialog from './TunnelDialog.svelte';

  interface Props {
    server: Server;
  }

  let { server }: Props = $props();

  const PAUSE_MS = 2000;

  let asking = $state.raw<Question>();
  let editing = $state.raw<{ tunnel: TunnelView | undefined }>();
  let menuFor = $state.raw<{ at: { x: number; y: number }; tunnel: TunnelView }>();
  let busy = $state<string>();

  const list = $derived(tunnels.list(server.id));

  // The number of connections changes without an event.
  $effect(() => {
    const { id } = server;
    void untrack(() => tunnels.read(id));
    const timer = setInterval(() => {
      if (!document.hidden) void tunnels.read(id);
    }, PAUSE_MS);
    return () => clearInterval(timer);
  });

  function target({ route }: TunnelView): string {
    if (route.kind === 'local') return `to ${route.host}:${route.port} on the server`;
    if (route.kind === 'remote')
      return `from port ${route.remote_port} of the server to ${route.host}:${route.port}`;
    return 'SOCKS proxy through the server';
  }
  function stateText({ running }: TunnelView): string {
    if (!running) return 'Stopped';
    if (running.waiting) return 'Waiting for the connection';
    const { connections } = running;
    return connections === 1 ? '1 connection' : `${connections} connections`;
  }

  async function toggle(tunnel: TunnelView) {
    busy = tunnel.id;
    await tunnels.change(server.id, { do: tunnel.running ? 'stop' : 'start', id: tunnel.id });
    busy = undefined;
  }

  async function copy(text: string) {
    await navigator.clipboard.writeText(text);
    toasts.ok('Copied.');
  }

  const menu = $derived.by((): MenuItem[] => {
    const tunnel = menuFor?.tunnel;
    if (!tunnel) return [];
    const address = localAddress(tunnel);
    return [
      { label: 'Copy the address', disabled: !address, run: () => address && void copy(address) },
      { label: 'Change', disabled: !tunnel.saved, run: () => (editing = { tunnel }) },
      {
        label: 'Delete',
        danger: true,
        separator: true,
        disabled: !tunnel.saved,
        run: () =>
          (asking = {
            title: `Delete the tunnel ${tunnel.name} of ${server.name}?`,
            message: 'Programs that use it lose their connection.',
            confirmLabel: 'Delete',
            destructive: true,
            run: () => void tunnels.change(server.id, { do: 'delete', id: tunnel.id }),
          }),
      },
    ];
  });
</script>

<div class="tab">
  <header>
    <p>
      Reach ports of the server and its network. Tunnels on this computer are open to this computer
      only.
    </p>
    <Button variant="primary" onclick={() => (editing = { tunnel: undefined })}>New tunnel</Button>
  </header>
  <div class="body">
    {#if !list}
      <Skeleton rows={4} label="Reading tunnels" />
    {:else}
      <ul>
        {#each list as tunnel (tunnel.id)}
          {const address = $derived(localAddress(tunnel))}
          <li>
            <span
              class={['dot', { on: tunnel.running, waiting: tunnel.running?.waiting }]}
              aria-hidden="true"
            ></span>
            <div class="text">
              <strong>{tunnel.name}</strong>
              <span class="where">
                {#if address}<code class="selectable">{address}</code>{/if}
                {target(tunnel)}
              </span>
              {#if tunnel.running?.error}
                <span class="failure">{tunnel.running.error.message}</span>
              {/if}
            </div>
            <span class="state">
              {stateText(tunnel)}{tunnel.auto_start ? ', starts by itself' : ''}
            </span>
            <div class="buttons">
              {#if tunnel.web && address}
                <Button onclick={() => openLink(`http://${address}`)}>Open in browser</Button>
              {/if}
              <Button
                loading={busy === tunnel.id}
                disabled={tunnel.route.kind === 'remote' && server.read_only && !tunnel.running}
                aria-label="{tunnel.running ? 'Stop' : 'Start'} {tunnel.name}"
                onclick={() => toggle(tunnel)}
              >
                {tunnel.running ? 'Stop' : 'Start'}
              </Button>
              <Button
                aria-haspopup="menu"
                aria-label="More for {tunnel.name}"
                onclick={(event: MouseEvent) => {
                  const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
                  menuFor = { at: { x: box.left, y: box.bottom + 4 }, tunnel };
                }}
              >
                More
              </Button>
            </div>
          </li>
        {:else}
          <li class="none">
            <EmptyState
              message="No tunnels yet."
              detail="A tunnel lets a program on this computer use something that only the server can reach, such as an admin page or a database."
            />
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</div>

<Menu
  at={menuFor?.at}
  items={menu}
  label="Actions for the tunnel"
  onclose={() => (menuFor = undefined)}
/>
{#if editing}
  <TunnelDialog {server} tunnel={editing.tunnel} onclose={() => (editing = undefined)} />
{/if}
<AskDialog {server} question={asking} onclose={() => (asking = undefined)} />

<style>
  .tab {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }
  header {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-4);
    padding: var(--s-2) var(--s-5);
    border-bottom: var(--border);
    color: var(--text-2);
  }
  header > :global(button) {
    flex: none;
  }
  .body {
    flex: 1;
    min-height: 0;
    padding: var(--s-2) var(--s-5);
    overflow-y: auto;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2) var(--s-3);
    padding: var(--s-3) 0;
    border-bottom: var(--border);
  }
  li.none {
    justify-content: center;
    border: 0;
  }
  .dot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: var(--r-round);
    box-shadow: inset 0 0 0 1.5px var(--text-2);
  }
  .on {
    background: var(--ok);
    box-shadow: none;
  }
  .waiting {
    background: var(--warn);
  }
  .text {
    display: grid;
    flex: 1 1 260px;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .where,
  .state {
    color: var(--text-2);
  }
  code {
    color: var(--text-1);
  }
  .state {
    font-variant-numeric: tabular-nums;
  }
  .failure {
    color: var(--danger);
  }
  .buttons {
    display: flex;
    gap: var(--s-2);
  }
</style>
