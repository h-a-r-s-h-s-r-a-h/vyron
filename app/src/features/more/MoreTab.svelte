<script lang="ts">
  import { Tabs } from '$lib/design';
  import type { Probe, Server } from '$lib/ipc';
  import { layout, type MoreView } from '$lib/stores/layout.svelte';

  import type { Question } from '../workspace/ask';
  import AskDialog from '../workspace/AskDialog.svelte';
  import CertificatesView from './CertificatesView.svelte';
  import CronView from './CronView.svelte';
  import DisksView from './DisksView.svelte';
  import FirewallView from './FirewallView.svelte';
  import NetworkView from './NetworkView.svelte';
  import PowerView from './PowerView.svelte';
  import SecurityView from './SecurityView.svelte';
  import SystemView from './SystemView.svelte';
  import UpdatesView from './UpdatesView.svelte';
  import UsersView from './UsersView.svelte';
  import WebView from './WebView.svelte';

  interface Props {
    server: Server;
    probe: Probe;
  }

  let { server, probe }: Props = $props();

  const VIEWS: { id: MoreView; label: string }[] = [
    { id: 'web', label: 'Web server' },
    { id: 'certificates', label: 'Certificates' },
    { id: 'cron', label: 'Cron' },
    { id: 'firewall', label: 'Firewall' },
    { id: 'security', label: 'Security' },
    { id: 'users', label: 'Users' },
    { id: 'disks', label: 'Disks' },
    { id: 'network', label: 'Network' },
    { id: 'updates', label: 'Updates' },
    { id: 'system', label: 'System' },
    { id: 'power', label: 'Power' },
  ];
  const PARTS = {
    web: WebView,
    certificates: CertificatesView,
    cron: CronView,
    firewall: FirewallView,
    security: SecurityView,
    users: UsersView,
    disks: DisksView,
    network: NetworkView,
    updates: UpdatesView,
    system: SystemView,
    power: PowerView,
  };
  const View = $derived(PARTS[layout.more]);

  let asking = $state.raw<Question>();
  const isRoot = $derived(probe.uid === 0);
  const maySudo = $derived(isRoot || server.sudo.kind !== 'none');
</script>

<div class="tab">
  <div class="top">
    <Tabs
      tabs={VIEWS}
      active={layout.more}
      label="Parts of the system"
      onselect={(id) => (layout.more = id)}
    />
    {#if !isRoot && maySudo}<span class="note">Changes use sudo</span>{/if}
  </div>
  <div class="body">
    <View
      {server}
      {probe}
      {isRoot}
      mayAct={maySudo && !server.read_only}
      ask={(question) => (asking = question)}
    />
  </div>
</div>
<AskDialog {server} question={asking} onclose={() => (asking = undefined)} />

<style>
  .tab {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }
  .top {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--s-2);
    height: var(--header-h);
    padding: 0 var(--s-5) 0 var(--s-2);
    border-bottom: var(--border);
  }
  .top > :global(:first-child) {
    flex: 1;
    min-width: 0;
    height: 100%;
  }
  .note {
    flex: none;
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .body {
    flex: 1;
    min-height: 0;
    padding: var(--s-4) var(--s-5);
    overflow-y: auto;
  }
  /* What the parts have in common. */
  .body :global {
    .entry {
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      gap: var(--s-2) var(--s-3);
      padding: var(--s-3) 0;
      border-bottom: var(--border);
    }
    .entry > .text {
      display: grid;
      flex: 1 1 260px;
      min-width: 0;
      overflow-wrap: anywhere;
    }
    .buttons {
      display: flex;
      flex-wrap: wrap;
      gap: var(--s-2);
    }
    .bar {
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      justify-content: space-between;
      gap: var(--s-2) var(--s-4);
      margin-bottom: var(--s-2);
    }
    ul {
      margin: 0 0 var(--s-5);
      padding: 0;
      list-style: none;
    }
    h2 + form {
      margin-top: var(--s-3);
    }
    h2 {
      font-size: var(--fs-14);
    }
    .quiet {
      color: var(--text-2);
    }
    .warn {
      color: var(--warn);
    }
    .bad {
      color: var(--danger);
    }
    form {
      display: flex;
      flex-wrap: wrap;
      align-items: end;
      gap: var(--s-2);
      margin-bottom: var(--s-4);
    }
    form > .wide {
      flex: 1 1 220px;
      max-width: 480px;
    }
    section {
      margin-bottom: var(--s-6);
    }
    pre {
      max-height: 60vh;
      margin: 0;
      padding: var(--s-3);
      overflow: auto;
      border-radius: var(--r-1);
      background: var(--bg-0);
      font-size: var(--fs-12);
    }
  }
</style>
