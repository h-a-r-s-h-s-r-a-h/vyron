<script lang="ts">
  import { untrack } from 'svelte';

  import {
    Button,
    DataTable,
    Dialog,
    ErrorState,
    Select,
    Skeleton,
    type TableColumn,
    TextField,
    toasts,
  } from '$lib/design';
  import { type Container, type IpcError, type Network, type Server, toIpcError } from '$lib/ipc';
  import { docker } from '$lib/stores/docker.svelte';

  import NameDialog from '../files/NameDialog.svelte';
  import type { Ask } from '../workspace/ask';
  import InspectDialog from './InspectDialog.svelte';

  interface Props {
    server: Server;
    containers: Container[];
    ask: Ask;
  }

  let { server, containers, ask }: Props = $props();

  /** These come with the engine. */
  const BUILT_IN = ['bridge', 'host', 'none', 'podman'];

  let networks = $state.raw<Network[]>();
  let failure = $state<IpcError>();
  let search = $state('');
  let sortBy = $state('name');
  let ascending = $state(true);
  let selected = $state<Set<string>>(new Set());
  let creating = $state(false);
  let inspecting = $state<string>();
  let joining = $state<string>();
  let container = $state('');

  async function read() {
    try {
      networks = await docker.call<Network[]>(server.id, { do: 'networks' });
      failure = undefined;
    } catch (thrown) {
      failure = toIpcError(thrown);
    }
  }
  $effect(() => {
    void untrack(read);
  });

  const users = (network: Network) =>
    containers.filter((entry) => entry.networks.includes(network.name));

  const COLUMNS: TableColumn<Network>[] = [
    { key: 'name', label: 'Name', width: 'minmax(0, 1.2fr)', sort: (n) => n.name },
    { key: 'used', label: 'Containers', width: 'minmax(0, 1.5fr)', sort: (n) => users(n).length },
    {
      key: 'subnets',
      label: 'Addresses',
      width: 'minmax(0, 1fr)',
      sort: (n) => n.subnets[0] ?? '',
    },
    { key: 'driver', label: 'Driver', width: '96px', sort: (n) => n.driver, from: 700 },
  ];
  const found = $derived(
    (networks ?? []).filter((network) => network.name.toLowerCase().includes(search.toLowerCase())),
  );
  const chosen = $derived((networks ?? []).find((network) => selected.has(network.id)));
  const outside = $derived(
    containers.filter((entry) => joining && !entry.networks.includes(joining)),
  );

  async function connect(network: string, target: string, on: boolean) {
    const done = await docker.change(server.id, { do: 'connect', network, id: target, on });
    if (done) toasts.ok(`${on ? 'Connected' : 'Disconnected'}.`);
  }

  function remove() {
    const network = chosen;
    if (!network) return;
    ask({
      title: `Delete the network ${network.name} on ${server.name}?`,
      message: 'Containers that expect it cannot be started until it exists again.',
      confirmLabel: 'Delete',
      destructive: true,
      name: network.name,
      run: () =>
        void docker
          .change(server.id, { do: 'remove', kind: 'network', ids: [network.name] })
          .then((done) => {
            if (done) toasts.ok(`Deleted ${network.name}.`);
            return read();
          }),
    });
  }

  function leave(target: Container, network: string) {
    ask({
      title: `Disconnect ${target.name} from ${network} on ${server.name}?`,
      message: 'It can no longer reach the other containers of this network, nor they it.',
      confirmLabel: 'Disconnect',
      destructive: true,
      run: () => void connect(network, target.id, false),
    });
  }
</script>

<div class="actions">
  <TextField
    label="Filter"
    hideLabel
    type="search"
    placeholder="Filter networks"
    bind:value={search}
  />
  <Button disabled={server.read_only || !chosen} onclick={() => (joining = chosen?.name)}>
    Members
  </Button>
  <Button disabled={server.read_only} onclick={() => (creating = true)}>New network</Button>
  <Button
    variant="danger"
    disabled={server.read_only ||
      !chosen ||
      BUILT_IN.includes(chosen.name) ||
      users(chosen).length > 0}
    onclick={remove}
  >
    Delete
  </Button>
</div>
{#if failure}
  <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail} />
{:else if !networks}
  <div class="wait"><Skeleton rows={6} label="Reading networks" /></div>
{:else}
  <DataTable
    label="Networks"
    rows={found}
    columns={COLUMNS}
    rowKey={(network) => network.id}
    bind:sortBy
    bind:ascending
    bind:selected
    empty="No network matches."
    onopen={(network) => (inspecting = network.name)}
  >
    {#snippet cell(network, key)}
      {#if key === 'name'}{network.name}
      {:else if key === 'used'}
        {users(network)
          .map((entry) => entry.name)
          .join(', ')}
      {:else if key === 'subnets'}{network.subnets.join(', ')}
      {:else}{network.driver}{network.internal ? ', internal' : ''}{/if}
    {/snippet}
  </DataTable>
{/if}

{#if creating}
  <NameDialog
    title="New network on {server.name}"
    label="Name"
    confirmLabel="Create"
    onsubmit={async (name) => {
      await docker.call(server.id, { do: 'create', kind: 'network', name });
      await read();
    }}
    onclose={() => (creating = false)}
  />
{/if}
{#if inspecting}
  <InspectDialog
    {server}
    kind="network"
    name={inspecting}
    onclose={() => (inspecting = undefined)}
  />
{/if}
{#if joining}
  {const network = $derived(joining)}
  <Dialog open title="Members of {network}" onclose={() => (joining = undefined)}>
    <ul>
      {#each containers.filter((entry) => entry.networks.includes(network)) as member (member.id)}
        <li>
          <span>{member.name}</span>
          <Button onclick={() => leave(member, network)}>Disconnect</Button>
        </li>
      {:else}
        <li>No container is in this network.</li>
      {/each}
    </ul>
    {#if outside.length}
      <form
        onsubmit={(event) => {
          event.preventDefault();
          void connect(network, container || (outside[0]?.id ?? ''), true);
          container = '';
        }}
      >
        <Select
          label="Another container"
          bind:value={container}
          options={outside.map((entry) => ({ value: entry.id, label: entry.name }))}
        />
        <Button type="submit">Connect</Button>
      </form>
    {/if}
    {#snippet footer()}
      <Button variant="primary" onclick={() => (joining = undefined)}>Close</Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .wait {
    padding: var(--s-5);
  }
  ul {
    margin: 0 0 var(--s-4);
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--s-1) 0;
  }
  form {
    display: flex;
    align-items: end;
    gap: var(--s-2);
  }
  form > :global(.field) {
    flex: 1;
  }
</style>
