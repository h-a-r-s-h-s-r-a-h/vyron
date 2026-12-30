<script lang="ts">
  import { untrack } from 'svelte';

  import {
    Button,
    DataTable,
    ErrorState,
    Skeleton,
    type TableColumn,
    TextField,
    toasts,
  } from '$lib/design';
  import { formatBytes } from '$lib/format';
  import { type Container, type IpcError, type Server, toIpcError, type Volume } from '$lib/ipc';
  import { docker } from '$lib/stores/docker.svelte';
  import { report } from '$lib/stores/servers.svelte';

  import NameDialog from '../files/NameDialog.svelte';
  import type { Ask } from '../workspace/ask';
  import InspectDialog from './InspectDialog.svelte';

  interface Props {
    server: Server;
    containers: Container[];
    ask: Ask;
  }

  let { server, containers, ask }: Props = $props();

  let volumes = $state.raw<Volume[]>();
  let sizes = $state.raw<Record<string, number>>();
  let measuring = $state(false);
  let failure = $state<IpcError>();
  let search = $state('');
  let sortBy = $state('name');
  let ascending = $state(true);
  let selected = $state<Set<string>>(new Set());
  let creating = $state(false);
  let inspecting = $state<string>();

  async function read() {
    try {
      volumes = await docker.call<Volume[]>(server.id, { do: 'volumes' });
      failure = undefined;
    } catch (thrown) {
      failure = toIpcError(thrown);
    }
  }
  $effect(() => {
    void untrack(read);
  });

  async function measure() {
    measuring = true;
    try {
      const list = await docker.call<[string, number][]>(server.id, { do: 'volume_sizes' });
      sizes = Object.fromEntries(list);
      sortBy = 'size';
      ascending = false;
    } catch (thrown) {
      report(thrown);
    } finally {
      measuring = false;
    }
  }

  const users = (volume: Volume) =>
    containers.filter((entry) => entry.mounts.some((mount) => mount.name === volume.name));

  const COLUMNS: TableColumn<Volume>[] = [
    { key: 'name', label: 'Name', width: 'minmax(0, 1.5fr)', sort: (v) => v.name },
    { key: 'used', label: 'Used by', width: 'minmax(0, 1fr)', sort: (v) => users(v).length },
    {
      key: 'size',
      label: 'Size',
      width: '80px',
      sort: (v) => sizes?.[v.name] ?? -1,
      numeric: true,
    },
    {
      key: 'stack',
      label: 'Stack',
      width: 'minmax(0, 0.7fr)',
      sort: (v) => v.stack ?? '',
      from: 700,
    },
    { key: 'driver', label: 'Driver', width: '72px', sort: (v) => v.driver, from: 900 },
  ];
  const found = $derived(
    (volumes ?? []).filter((volume) => volume.name.toLowerCase().includes(search.toLowerCase())),
  );
  const chosen = $derived((volumes ?? []).filter((volume) => selected.has(volume.name)));

  function remove() {
    const list = chosen;
    const what = list.length === 1 ? `the volume ${list[0]?.name ?? ''}` : `${list.length} volumes`;
    ask({
      title: `Delete ${what} on ${server.name}?`,
      message: `${list.map((volume) => volume.name).join(', ')}\n\nAll data in it is lost, for example databases. This cannot be undone.`,
      confirmLabel: 'Delete',
      destructive: true,
      name: list.length === 1 ? (list[0]?.name ?? server.name) : server.name,
      run: () =>
        void docker
          .change(server.id, {
            do: 'remove',
            kind: 'volume',
            ids: list.map((volume) => volume.name),
          })
          .then((done) => {
            if (done) toasts.ok(`Deleted ${what}.`);
            return read();
          }),
    });
  }
</script>

<div class="actions">
  <TextField
    label="Filter"
    hideLabel
    type="search"
    placeholder="Filter volumes"
    bind:value={search}
  />
  <Button loading={measuring} onclick={measure}>Measure sizes</Button>
  <Button disabled={server.read_only} onclick={() => (creating = true)}>New volume</Button>
  <Button
    variant="danger"
    disabled={server.read_only || !chosen.length || chosen.some((v) => users(v).length)}
    onclick={remove}
  >
    Delete
  </Button>
</div>
{#if failure}
  <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail} />
{:else if !volumes}
  <div class="wait"><Skeleton rows={6} label="Reading volumes" /></div>
{:else}
  <DataTable
    label="Volumes"
    rows={found}
    columns={COLUMNS}
    rowKey={(volume) => volume.name}
    multiple
    bind:sortBy
    bind:ascending
    bind:selected
    empty={volumes.length ? 'No volume matches.' : 'There are no volumes yet.'}
    onopen={(volume) => (inspecting = volume.name)}
  >
    {#snippet cell(volume, key)}
      {#if key === 'name'}<span title={volume.name}>{volume.name}</span>
      {:else if key === 'used'}
        {users(volume)
          .map((entry) => entry.name)
          .join(', ') || 'Nothing'}
      {:else if key === 'size'}
        {sizes?.[volume.name] === undefined ? '' : formatBytes(sizes[volume.name] ?? 0)}
      {:else if key === 'stack'}{volume.stack ?? ''}
      {:else}{volume.driver}{/if}
    {/snippet}
  </DataTable>
{/if}

{#if creating}
  <NameDialog
    title="New volume on {server.name}"
    label="Name"
    confirmLabel="Create"
    onsubmit={async (name) => {
      await docker.call(server.id, { do: 'create', kind: 'volume', name });
      await read();
    }}
    onclose={() => (creating = false)}
  />
{/if}
{#if inspecting}
  <InspectDialog
    {server}
    kind="volume"
    name={inspecting}
    onclose={() => (inspecting = undefined)}
  />
{/if}

<style>
  .wait {
    padding: var(--s-5);
  }
</style>
