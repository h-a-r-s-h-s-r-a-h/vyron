<script lang="ts">
  import Ellipsis from '@lucide/svelte/icons/ellipsis';

  import {
    Badge,
    ConfirmDialog,
    EmptyState,
    IconButton,
    Menu,
    Skeleton,
    StatusDot,
    Tabs,
    connectionLabel,
    toasts,
  } from '$lib/design';
  import { type Server, serverCall } from '$lib/ipc';
  import { layout, type ServerTab } from '$lib/stores/layout.svelte';
  import { report, servers } from '$lib/stores/servers.svelte';

  import DeleteServer from '../servers/DeleteServer.svelte';
  import { serverMenu } from '../servers/server-menu';
  import Chips from '../metrics/Chips.svelte';
  import ConnectionPanel from './ConnectionPanel.svelte';
  import { TABS, type WorkspaceTab } from './tabs';

  interface Props {
    server: Server;
  }

  let { server }: Props = $props();

  const status = $derived(servers.status(server.id));
  const probe = $derived(servers.probe(server.id));
  const active = $derived(layout.tabOf(server.id));
  const tab = $derived(TABS.find((entry) => entry.id === active));
  // Fetching a view takes a moment only the first time.
  let shown = $state.raw<{
    id: ServerTab;
    view: Awaited<ReturnType<WorkspaceTab['load']>>['default'];
  }>();
  $effect(() => {
    const wanted = tab;
    if (!wanted) return;
    void wanted.load().then(({ default: view }) => {
      if (wanted === tab) shown = { id: wanted.id, view };
    });
  });
  const View = $derived(shown?.id === active ? shown.view : undefined);
  const missing = $derived(probe && tab?.missing?.(probe));

  let menuAt = $state<{ x: number; y: number }>();
  let deleting = $state<Server>();
  let switching = $state(false);

  const usesPassword = $derived(
    server.login.kind === 'own' && server.login.auth.kind === 'password',
  );
  const menu = $derived([
    ...serverMenu(server, () => (deleting = server)).slice(1),
    {
      label: 'Switch to key login',
      separator: true,
      disabled: status.state !== 'connected' || !usesPassword,
      run: () => (switching = true),
    },
  ]);

  async function useKey() {
    switching = false;
    try {
      await serverCall(server.id, 'server', { do: 'use_key' });
      toasts.ok(`${server.name} now logs in with a key.`);
    } catch (thrown) {
      report(thrown);
    }
  }

  function openMenu(event: MouseEvent) {
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
    menuAt = { x: box.left, y: box.bottom + 4 };
  }
</script>

<section class={{ production: server.production }} aria-label={server.name}>
  <header>
    <div class="title">
      <StatusDot state={status.state} />
      <h1>{server.name}</h1>
      <span class="state">{connectionLabel(status.state)}</span>
      {#if server.production}<Badge tone="prod">PROD</Badge>{/if}
      {#if server.read_only}<Badge tone="info">Read-only</Badge>{/if}
    </div>
    <div class="tabs">
      <Tabs
        tabs={TABS.map(({ id, label }) => ({ id, label }))}
        {active}
        label="Views of {server.name}"
        onselect={(id) => layout.selectTab(server.id, id)}
      />
    </div>
    {#if active !== 'overview' && status.state === 'connected'}
      <div class="chips"><Chips server={server.id} /></div>
    {/if}
    <IconButton label="Server actions" aria-haspopup="menu" onclick={openMenu}>
      <Ellipsis size={16} />
    </IconButton>
  </header>
  <div class="content">
    {#if status.state !== 'connected'}
      <ConnectionPanel {server} />
    {:else if !probe}
      <div class="wait"><Skeleton /></div>
    {:else if missing}
      <EmptyState message={missing} />
    {:else if View}
      {#key server.id}<View {server} {probe} />{/key}
    {/if}
  </div>
</section>

<Menu at={menuAt} items={menu} label="Server actions" onclose={() => (menuAt = undefined)} />
<DeleteServer server={deleting} onclose={() => (deleting = undefined)} />
<ConfirmDialog
  open={switching}
  title="Switch {server.name} to key login?"
  message="VYRON creates a new key pair, adds the public key to ~/.ssh/authorized_keys on {server.name}, tests it, and then uses it instead of the password. The password keeps working on the server."
  confirmLabel="Create and install key"
  onconfirm={useKey}
  oncancel={() => (switching = false)}
/>

<style>
  section {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }
  .production {
    border-top: 3px solid var(--danger);
  }
  header {
    display: flex;
    align-items: center;
    gap: var(--s-4);
    height: var(--header-h);
    flex: none;
    padding: 0 var(--s-3) 0 var(--s-5);
    border-bottom: var(--border);
  }
  .title {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    flex: none;
    max-width: 45%;
    min-width: 0;
  }
  h1 {
    overflow: hidden;
    font-size: var(--fs-14);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .state {
    color: var(--text-2);
    font-size: var(--fs-12);
    white-space: nowrap;
  }
  .tabs {
    flex: 1;
    min-width: 0;
    height: 100%;
  }
  .content {
    flex: 1;
    min-height: 0;
  }
  .wait {
    padding: var(--s-5);
  }
  @container main (max-width: 900px) {
    .state,
    .chips {
      display: none;
    }
  }
</style>
