<script lang="ts">
  import logoUrl from '$brand/vyron-logo-small.png';
  import { Button, Dialog, Skeleton } from '$lib/design';
  import {
    appInfo,
    type AppInfo,
    type AppUpdate,
    toIpcError,
    updateCheck,
    updateInstall,
  } from '$lib/ipc';
  import { files } from '$lib/stores/files.svelte';
  import { report } from '$lib/stores/servers.svelte';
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

  let update = $state<AppUpdate>();
  let newest = $state(false);
  let busy = $state(false);
  const unsaved = $derived(files.unsaved().length > 0);

  async function run(work: () => Promise<void>) {
    busy = true;
    try {
      await work();
    } catch (thrown) {
      report(thrown);
    } finally {
      busy = false;
    }
  }

  const check = () =>
    run(async () => {
      update = (await updateCheck()) ?? undefined;
      newest = !update;
    });
  const install = () => run(async () => void (await updateInstall()));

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
      {#if !info.updates}
        <p class="note">This build does not look for updates by itself.</p>
      {:else if update}
        <p class="selectable">Version {update.version} is available.</p>
        {#if update.notes}<p class="what selectable">{update.notes}</p>{/if}
        <Button variant="primary" loading={busy} disabled={unsaved} onclick={install}>
          Install and start again
        </Button>
        {#if unsaved}<p class="note">Save your open files first.</p>{/if}
      {:else}
        <Button loading={busy} onclick={check}>Check for updates</Button>
        {#if newest}<p class="note" role="status">This is the newest version.</p>{/if}
      {/if}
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
