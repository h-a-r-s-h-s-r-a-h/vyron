<script lang="ts">
  import { Badge, Button, Dialog, ErrorState, Skeleton, toasts } from '$lib/design';
  import { appCall, type ConfigEntry, type IpcError, toIpcError } from '$lib/ipc';
  import { servers } from '$lib/stores/servers.svelte';

  let entries = $state<ConfigEntry[]>();
  let chosen = $state<string[]>([]);
  let failure = $state<IpcError>();
  let busy = $state(false);

  const close = () => (servers.importing = false);

  $effect(() => {
    appCall<ConfigEntry[]>({ do: 'preview_ssh_config' })
      .then((found) => {
        entries = found;
        chosen = found.filter((entry) => !entry.duplicate).map((entry) => entry.alias);
      })
      .catch((thrown: unknown) => (failure = toIpcError(thrown)));
  });

  async function run() {
    busy = true;
    try {
      const count = await appCall<number>({
        do: 'import_ssh_config',
        aliases: $state.snapshot(chosen),
      });
      await servers.load();
      toasts.ok(`${count} ${count === 1 ? 'server' : 'servers'} imported.`);
      close();
    } catch (thrown) {
      failure = toIpcError(thrown);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog open title="Import from your SSH configuration" onclose={close} width="lg">
  {#if failure}
    <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail} />
  {:else if !entries}
    <Skeleton />
  {:else}
    <p class="intro">Key files are copied into the vault. The SSH configuration is not changed.</p>
    {#each entries as entry (entry.alias)}
      <label class={{ off: entry.duplicate === 'same' }}>
        <input
          type="checkbox"
          value={entry.alias}
          bind:group={chosen}
          disabled={entry.duplicate === 'same'}
        />
        <span class="name">{entry.alias}</span>
        <code>{entry.user}@{entry.host}:{entry.port}</code>
        {#if entry.duplicate === 'same'}<Badge>Already saved</Badge>
        {:else if entry.duplicate}<Badge tone="warn">Saved with another user</Badge>{/if}
      </label>
    {:else}
      <p>The file names no servers.</p>
    {/each}
  {/if}
  {#snippet footer()}
    <Button onclick={close}>Cancel</Button>
    <Button variant="primary" loading={busy} disabled={chosen.length === 0} onclick={run}>
      Import {chosen.length}
      {chosen.length === 1 ? 'server' : 'servers'}
    </Button>
  {/snippet}
</Dialog>

<style>
  .intro {
    margin-bottom: var(--s-3);
    color: var(--text-1);
  }
  label {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-3);
    min-height: var(--hit);
    padding: var(--s-1) 0;
    border-bottom: var(--border);
  }
  .off {
    color: var(--text-2);
  }
  .name {
    min-width: 120px;
    font-weight: 500;
  }
  code {
    flex: 1;
    overflow-wrap: anywhere;
  }
</style>
