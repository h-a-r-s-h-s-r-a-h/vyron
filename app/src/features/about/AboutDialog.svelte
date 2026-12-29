<script lang="ts">
  import logoUrl from '$brand/vyron-logo.png';
  import { Button, Dialog, Skeleton } from '$lib/design';
  import { appInfo, toIpcError, type AppInfo } from '$lib/ipc';
  import { ui } from '$lib/stores/ui.svelte';

  const OS_NAMES: Record<AppInfo['os'], string> = {
    linux: 'Linux',
    macos: 'macOS',
    windows: 'Windows',
  };

  let info = $state<AppInfo>();
  let failure = $state<string>();

  // The version is asked for once, the first time the dialog opens.
  $effect(() => {
    if (!ui.aboutOpen || info || failure) return;
    appInfo().then(
      (value) => (info = value),
      (thrown: unknown) => (failure = toIpcError(thrown).message),
    );
  });

  const close = () => (ui.aboutOpen = false);
</script>

<Dialog open={ui.aboutOpen} title="About VYRON" onclose={close} width="sm">
  <div class="about">
    <img src={logoUrl} alt="VYRON" width="288" height="192" draggable="false" />
    <p class="what">
      Manage your Linux servers over SSH: files, terminal, git, deploys, metrics, Docker and
      databases.
    </p>
    {#if info}
      <p class="version selectable">Version {info.version} for {OS_NAMES[info.os]}</p>
    {:else if failure}
      <p class="version" role="alert">The version could not be read. {failure}</p>
    {:else}
      <Skeleton rows={1} rowHeight={20} label="Reading the version" />
    {/if}
    <p class="note">All data stays on this computer. No account, no cloud, no telemetry.</p>
  </div>
  {#snippet footer()}
    <Button onclick={close}>Close</Button>
  {/snippet}
</Dialog>

<style>
  .about {
    display: grid;
    justify-items: center;
    gap: var(--s-3);
    text-align: center;
  }
  img {
    width: 288px;
    max-width: 100%;
    height: auto;
    mask-image: radial-gradient(ellipse 50% 50% at center, black 62%, transparent 100%);
  }
  .what {
    color: var(--text-1);
  }
  .version {
    color: var(--text-0);
    font-weight: 500;
  }
  .note {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
</style>
