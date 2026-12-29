<script lang="ts">
  import { commands } from '$lib/stores/commands.svelte';
  import { layout } from '$lib/stores/layout.svelte';

  import AboutDialog from '../about/AboutDialog.svelte';
  import CommandPalette from '../palette/CommandPalette.svelte';
  import SettingsView from '../settings/SettingsView.svelte';
  import Dock from './Dock.svelte';
  import ServerRail from './ServerRail.svelte';
  import { registerShellCommands } from './shell-commands';
  import TitleBar from './TitleBar.svelte';
  import ToolViews from './ToolViews.svelte';
  import Welcome from './Welcome.svelte';

  $effect(() => registerShellCommands());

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
        {#if layout.view === 'home'}
          <Welcome />
        {:else if layout.view === 'settings'}
          <SettingsView />
        {:else}
          <ToolViews view={layout.view} />
        {/if}
      </main>
      <Dock />
    </div>
  </div>
</div>

<CommandPalette />
<AboutDialog />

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
