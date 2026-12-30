<script lang="ts">
  import { ConfirmDialog } from '$lib/design';
  import { closeWindow, onWindowClose } from '$lib/ipc';
  import { commands } from '$lib/stores/commands.svelte';
  import { layout } from '$lib/stores/layout.svelte';
  import { files } from '$lib/stores/files.svelte';
  import { databases } from '$lib/stores/databases.svelte';
  import { docker } from '$lib/stores/docker.svelte';
  import { metrics } from '$lib/stores/metrics.svelte';
  import { projects } from '$lib/stores/projects.svelte';
  import { servers } from '$lib/stores/servers.svelte';
  import { preferences } from '$lib/stores/settings.svelte';
  import { snippets } from '$lib/stores/snippets.svelte';
  import { transfers } from '$lib/stores/transfers.svelte';
  import { tunnels } from '$lib/stores/tunnels.svelte';

  import AboutDialog from '../about/AboutDialog.svelte';
  import ActivityView from '../activity/ActivityView.svelte';
  import AccountsView from '../git/AccountsView.svelte';
  import GitDialogs from '../git/GitDialogs.svelte';
  import HomeView from '../home/HomeView.svelte';
  import CommandPalette from '../palette/CommandPalette.svelte';
  import ProjectDialogs from '../projects/ProjectDialogs.svelte';
  import ServerDialogs from '../servers/ServerDialogs.svelte';
  import SettingsView from '../settings/SettingsView.svelte';
  import ConflictDialog from '../transfers/ConflictDialog.svelte';
  import WorkspaceView from '../workspace/WorkspaceView.svelte';
  import Dock from './Dock.svelte';
  import ShortcutsDialog from './ShortcutsDialog.svelte';
  import ServerRail from './ServerRail.svelte';
  import {
    registerPlaceCommands,
    registerServerCommands,
    registerShellCommands,
  } from './shell-commands';
  import TitleBar from './TitleBar.svelte';
  import RunDialog from '../snippets/RunDialog.svelte';
  import SnippetDialog from '../snippets/SnippetDialog.svelte';
  import SnippetsView from '../snippets/SnippetsView.svelte';
  import Tour from './Tour.svelte';
  import Welcome from './Welcome.svelte';

  $effect(() => registerShellCommands());
  $effect(() => registerServerCommands());
  $effect(() => registerPlaceCommands());
  $effect(() => servers.start());
  $effect(() => transfers.start());
  $effect(() => metrics.start());
  $effect(() => docker.start());
  $effect(() => tunnels.start());
  $effect(() => databases.start());
  $effect(() => projects.registerCommands());
  $effect(() => void preferences.load());

  /** Files with changes that closing the window would lose. */
  let unsaved = $state<string[]>([]);
  $effect(() =>
    onWindowClose(() => {
      unsaved = files.unsaved().map((document) => document.name);
      return unsaved.length === 0;
    }),
  );

  const current = $derived(layout.serverId ? servers.get(layout.serverId) : undefined);

  // Keep the dock inside the window when the window shrinks.
  function onResize() {
    layout.resizeDock(layout.dockHeight);
  }
</script>

<svelte:window onkeydown={(event) => commands.handleKey(event)} onresize={onResize} />

<div class="shell">
  <TitleBar />
  <div class="body">
    <ServerRail />
    <div class="column">
      <main>
        {#if layout.view === 'server' && current}
          <WorkspaceView server={current} />
        {:else if layout.view === 'home' || layout.view === 'server'}
          {#if servers.list.length}<HomeView />{:else if servers.loaded}<Welcome />{/if}
        {:else if layout.view === 'accounts'}
          <AccountsView />
        {:else if layout.view === 'activity'}
          <ActivityView />
        {:else if layout.view === 'settings'}
          <SettingsView />
        {:else}
          <SnippetsView />
        {/if}
      </main>
      {#if preferences.current?.tour && servers.loaded}<Tour />{/if}
      <Dock />
    </div>
  </div>
</div>

<ServerDialogs />
<GitDialogs />
<ProjectDialogs />
{#if snippets.asking}<RunDialog asked={snippets.asking} />{/if}
{#if snippets.editing}<SnippetDialog snippet={snippets.editing} />{/if}
{#each transfers.conflicts.slice(0, 1) as conflict (conflict.id)}<ConflictDialog
    {conflict}
  />{/each}
<ConfirmDialog
  open={unsaved.length > 0}
  destructive
  title="Close VYRON without saving?"
  message={`These files have changes that are lost:\n${unsaved.join('\n')}`}
  confirmLabel="Close without saving"
  onconfirm={closeWindow}
  oncancel={() => (unsaved = [])}
/>
<CommandPalette />
<AboutDialog />
<ShortcutsDialog />

<style>
  .shell {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-width: 0;
  }
  .body {
    display: flex;
    flex: 1;
    min-height: 0;
  }
  .column {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  main {
    container: main / size;
    flex: 1;
    min-height: 0;
    overflow: hidden;
    background: var(--bg-0);
  }
</style>
