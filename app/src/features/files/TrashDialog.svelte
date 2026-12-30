<script lang="ts">
  import { Button, ConfirmDialog, Dialog, EmptyState, Skeleton } from '$lib/design';
  import { formatTime } from '$lib/format';
  import { type Server, toIpcError, type TrashItem } from '$lib/ipc';
  import { baseName, parentOf } from '$lib/paths';
  import type { FilePane } from '$lib/stores/files.svelte';
  import { report } from '$lib/stores/servers.svelte';
  import { preferences } from '$lib/stores/settings.svelte';

  import NameDialog from './NameDialog.svelte';

  interface Props {
    pane: FilePane;
    server: Server;
    onclose: () => void;
  }

  let { pane, server, onclose }: Props = $props();

  let items = $state.raw<TrashItem[]>();
  let taken = $state<TrashItem>();
  let emptying = $state(false);

  async function load() {
    try {
      items = await pane.call<TrashItem[]>({ do: 'trash' });
    } catch (thrown) {
      report(thrown);
      onclose();
    }
  }
  $effect(() => void load());

  async function restore(item: TrashItem, name: string | null) {
    await pane.call({ do: 'restore', id: item.id, name });
    await Promise.all([load(), pane.touched(parentOf(item.origin))]);
  }

  async function tryRestore(item: TrashItem) {
    try {
      await restore(item, null);
    } catch (thrown) {
      // Something else has this name now; it is never overwritten.
      if (toIpcError(thrown).code === 'exists') taken = item;
      else report(thrown);
    }
  }

  async function empty() {
    emptying = false;
    try {
      await pane.call({ do: 'empty_trash' });
      await load();
    } catch (thrown) {
      report(thrown);
    }
  }
  const typed = $derived(preferences.typedConfirmation(server));
</script>

<Dialog open title="Trash on {server.name}" {onclose} width="lg">
  {#if !items}
    <Skeleton />
  {:else}
    {#each items as item (item.id)}
      <div class="item">
        <div>
          <strong>{baseName(item.origin)}</strong>
          <p>{parentOf(item.origin)}, deleted {formatTime(item.deleted)}</p>
        </div>
        <Button onclick={() => tryRestore(item)}>Restore</Button>
      </div>
    {:else}
      <EmptyState message="The trash is empty." />
    {/each}
  {/if}
  {#snippet footer()}
    <Button variant="danger" disabled={!items?.length} onclick={() => (emptying = true)}>
      Empty trash
    </Button>
    <Button onclick={onclose}>Close</Button>
  {/snippet}
</Dialog>

{#if taken}
  {const item = $derived(taken)}
  <NameDialog
    title="“{baseName(item.origin)}” exists again"
    label="Restore it as"
    value="{baseName(item.origin)} (restored)"
    confirmLabel="Restore"
    onsubmit={(name) => restore(item, name)}
    onclose={() => (taken = undefined)}
  />
{/if}

<ConfirmDialog
  open={emptying}
  destructive
  title="Empty the trash on {server.name}?"
  message="Everything in it is deleted for good. This cannot be undone."
  confirmLabel="Empty trash"
  {...typed ? { requireText: typed } : {}}
  onconfirm={empty}
  oncancel={() => (emptying = false)}
/>

<style>
  .item {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: var(--s-3);
    padding: var(--s-2) 0;
    border-bottom: var(--border);
    overflow-wrap: anywhere;
  }
  p {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
</style>
