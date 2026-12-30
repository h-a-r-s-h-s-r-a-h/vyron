<script lang="ts">
  import { untrack } from 'svelte';

  import {
    Button,
    DataTable,
    ErrorState,
    Menu,
    Skeleton,
    type TableColumn,
    TextField,
    toasts,
  } from '$lib/design';
  import { shortId } from '$lib/docker';
  import { formatAgo, formatBytes } from '$lib/format';
  import { type Container, type Image, type IpcError, type Server, toIpcError } from '$lib/ipc';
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

  let images = $state.raw<Image[]>();
  let failure = $state<IpcError>();
  let search = $state('');
  let sortBy = $state('size');
  let ascending = $state(false);
  let selected = $state<Set<string>>(new Set());
  let pulling = $state(false);
  let inspecting = $state<string>();
  let menuAt = $state<{ x: number; y: number }>();

  async function read() {
    try {
      images = await docker.call<Image[]>(server.id, { do: 'images' });
      failure = undefined;
    } catch (thrown) {
      failure = toIpcError(thrown);
    }
  }
  $effect(() => {
    void untrack(read);
  });

  const nameOf = (image: Image) =>
    image.repository ? `${image.repository}:${image.tag ?? '?'}` : 'No name';
  /** One image can have several names. */
  const keyOf = (image: Image) => `${image.id} ${nameOf(image)}`;
  const users = (image: Image) => containers.filter((entry) => entry.image_id === image.id);
  /** Removing by name keeps the other names of the same image. */
  const handle = (image: Image) =>
    image.repository && image.tag ? `${image.repository}:${image.tag}` : image.id;
  const age = (image: Image) =>
    Date.parse(image.created.replace(' +0000 UTC', 'Z').replace(' ', 'T')) / 1000;

  const COLUMNS: TableColumn<Image>[] = [
    { key: 'name', label: 'Name', width: 'minmax(0, 2fr)', sort: nameOf },
    { key: 'size', label: 'Size', width: '80px', sort: (i) => i.size, numeric: true },
    {
      key: 'used',
      label: 'Used by',
      width: 'minmax(0, 1fr)',
      sort: (i) => users(i).length,
    },
    { key: 'created', label: 'Created', width: '104px', sort: (i) => i.created, from: 600 },
    { key: 'id', label: 'Id', width: '112px', from: 800 },
  ];

  const found = $derived(
    (images ?? []).filter((image) =>
      `${nameOf(image)} ${image.id}`.toLowerCase().includes(search.toLowerCase()),
    ),
  );
  const chosen = $derived((images ?? []).filter((image) => selected.has(keyOf(image))));

  function remove() {
    const list = chosen;
    ask({
      title: `Delete ${list.length === 1 && list[0] ? nameOf(list[0]) : `${list.length} images`} on ${server.name}?`,
      message:
        'Images from a registry can be pulled again. One that was only built here has to be built again.',
      confirmLabel: 'Delete',
      destructive: true,
      run: () =>
        void docker
          .change(server.id, { do: 'remove', kind: 'image', ids: list.map(handle) })
          .then((done) => {
            if (done) toasts.ok(`Deleted ${list.length === 1 ? 'the image' : 'the images'}.`);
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
    placeholder="Filter images"
    bind:value={search}
  />
  <Button disabled={server.read_only} onclick={() => (pulling = true)}>Pull an image</Button>
  <Button variant="danger" disabled={server.read_only || !chosen.length} onclick={remove}>
    Delete
  </Button>
</div>
{#if failure}
  <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail} />
{:else if !images}
  <div class="wait"><Skeleton rows={6} label="Reading images" /></div>
{:else}
  <DataTable
    label="Images"
    rows={found}
    columns={COLUMNS}
    rowKey={keyOf}
    multiple
    bind:sortBy
    bind:ascending
    bind:selected
    empty={images.length ? 'No image matches.' : 'There are no images yet.'}
    onopen={(image) => (inspecting = image.id)}
    onmenu={(at) => (menuAt = at)}
  >
    {#snippet cell(image, key)}
      {#if key === 'name'}<span title={nameOf(image)}>{nameOf(image)}</span>
      {:else if key === 'size'}{formatBytes(image.size)}
      {:else if key === 'used'}
        {users(image)
          .map((entry) => entry.name)
          .join(', ')}
      {:else if key === 'created'}{formatAgo(age(image))}
      {:else}<code>{shortId(image.id)}</code>{/if}
    {/snippet}
  </DataTable>
{/if}

<Menu
  at={menuAt}
  label="Actions for images"
  items={[
    {
      label: 'Inspect',
      disabled: chosen.length !== 1,
      run: () => (inspecting = chosen[0]?.id),
    },
    {
      label: 'Pull again',
      disabled: server.read_only || chosen.length !== 1 || !chosen[0]?.repository,
      run: () => chosen[0] && void docker.pull(server.id, handle(chosen[0])).then(read),
    },
    {
      label: 'Delete',
      separator: true,
      danger: true,
      disabled: server.read_only || !chosen.length,
      run: remove,
    },
  ]}
  onclose={() => (menuAt = undefined)}
/>
{#if pulling}
  <NameDialog
    title="Pull an image"
    label="Name, for example nginx:1.29"
    confirmLabel="Pull"
    onsubmit={(name) => {
      void docker.pull(server.id, name.trim()).then(read);
      return Promise.resolve();
    }}
    onclose={() => (pulling = false)}
  />
{/if}
{#if inspecting}
  <InspectDialog {server} kind="image" name={inspecting} onclose={() => (inspecting = undefined)} />
{/if}

<style>
  .wait {
    padding: var(--s-5);
  }
</style>
