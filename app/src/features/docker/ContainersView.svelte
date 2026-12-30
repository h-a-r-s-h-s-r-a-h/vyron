<script lang="ts">
  import { untrack } from 'svelte';

  import {
    Button,
    DataTable,
    Menu,
    type MenuItem,
    Select,
    type TableColumn,
    TextField,
    toasts,
  } from '$lib/design';
  import { containerState, containerTone, portText } from '$lib/docker';
  import { formatAgo, formatBytes } from '$lib/format';
  import type { Container, ContainerStats, Server } from '$lib/ipc';
  import { formatPercent } from '$lib/metrics';
  import { docker } from '$lib/stores/docker.svelte';
  import { tunnels } from '$lib/stores/tunnels.svelte';

  import NameDialog from '../files/NameDialog.svelte';
  import type { Ask } from '../workspace/ask';
  import ContainerDialog from './ContainerDialog.svelte';

  interface Props {
    server: Server;
    containers: Container[];
    ask: Ask;
  }

  let { server, containers, ask }: Props = $props();

  type Which = 'all' | 'running' | 'stopped' | 'trouble';
  type Action = 'start' | 'stop' | 'restart' | 'pause' | 'unpause' | 'kill';

  const PAUSE_MS = 3000;

  let search = $state('');
  let which = $state<Which>('all');
  let sortBy = $state('name');
  let ascending = $state(true);
  let selected = $state<Set<string>>(new Set());
  let stats = $state.raw<Record<string, ContainerStats>>({});
  let detail = $state<string>();
  let renaming = $state.raw<Container>();
  let menuAt = $state<{ x: number; y: number }>();
  let busy = $state(false);

  // Measuring takes the engine about two seconds, so it is done apart from the list.
  $effect(() => {
    const { id } = server;
    let timer: ReturnType<typeof setTimeout>;
    let over = false;
    const turn = async () => {
      if (!document.hidden) {
        try {
          const read = await docker.call<ContainerStats[]>(id, { do: 'stats' });
          stats = Object.fromEntries(read.map((entry) => [entry.id, entry]));
        } catch {
          // The list says what is wrong.
        }
      }
      if (!over) timer = setTimeout(turn, PAUSE_MS);
    };
    void untrack(turn);
    return () => {
      over = true;
      clearTimeout(timer);
    };
  });

  const words = $derived(search.toLowerCase().split(/\s+/).filter(Boolean));
  const found = $derived(
    containers.filter((container) => {
      const text = `${container.name} ${container.image} ${container.stack ?? ''} ${container.id}`;
      const tone = containerTone(container);
      return (
        (which === 'all' ||
          (which === 'running' && container.state === 'running') ||
          (which === 'stopped' && container.state !== 'running') ||
          (which === 'trouble' && (tone === 'danger' || tone === 'warn'))) &&
        words.every((word) => text.toLowerCase().includes(word))
      );
    }),
  );
  const chosen = $derived(containers.filter((container) => selected.has(container.id)));
  const one = $derived(chosen.length === 1 ? chosen[0] : undefined);
  const shown = $derived(containers.find((container) => container.id === detail));
  const load = (container: Container) =>
    container.state === 'running' ? stats[container.id] : undefined;

  const COLUMNS: TableColumn<Container>[] = [
    { key: 'name', label: 'Name', width: 'minmax(120px, 1.2fr)', sort: (c) => c.name },
    { key: 'state', label: 'State', width: 'minmax(110px, 0.8fr)', sort: (c) => containerState(c) },
    {
      key: 'cpu',
      label: 'CPU',
      width: '56px',
      sort: (c) => load(c)?.cpu ?? -1,
      numeric: true,
    },
    {
      key: 'memory',
      label: 'Memory',
      width: '72px',
      sort: (c) => load(c)?.memory ?? -1,
      numeric: true,
    },
    { key: 'image', label: 'Image', width: 'minmax(0, 1.2fr)', sort: (c) => c.image, from: 700 },
    {
      key: 'ports',
      label: 'Ports',
      width: 'minmax(0, 1fr)',
      sort: (c) => c.ports[0]?.port ?? 0,
      from: 860,
    },
    { key: 'created', label: 'Created', width: '104px', sort: (c) => c.created, from: 1000 },
  ];

  const names = (list: Container[]) =>
    list.length === 1 ? (list[0]?.name ?? '') : `${list.length} containers`;
  const DONE: Record<Action, string> = {
    start: 'Started',
    stop: 'Stopped',
    restart: 'Restarted',
    pause: 'Paused',
    unpause: 'Resumed',
    kill: 'Killed',
  };

  async function act(action: Action, list = chosen) {
    busy = true;
    const ids = list.map((container) => container.id);
    if (await docker.change(server.id, { do: 'act', action, ids }))
      toasts.ok(`${DONE[action]} ${names(list)}.`);
    busy = false;
  }

  /** Stopping is asked about, because something may depend on it. */
  function askTo(action: 'stop' | 'restart' | 'kill') {
    const list = chosen;
    const verb = { stop: 'Stop', restart: 'Restart', kill: 'Kill' }[action];
    ask({
      title: `${verb} ${names(list)} on ${server.name}?`,
      message: `${list.map((container) => container.name).join(', ')}\n\n${
        {
          stop: 'What it does is not available until it is started again.',
          restart: 'What it does is not available for a moment.',
          kill: 'It ends at once and cannot save anything.',
        }[action]
      }`,
      confirmLabel: verb,
      destructive: action !== 'restart',
      run: () => void act(action, list),
    });
  }

  function askToDelete() {
    const list = chosen;
    const runs = list.some((container) => container.state === 'running');
    ask({
      title: `Delete ${names(list)} on ${server.name}?`,
      message: `${list.map((container) => container.name).join(', ')}\n\n${
        runs ? 'Running containers are stopped at once. ' : ''
      }Files that are not in a volume or a folder of the server are lost.`,
      confirmLabel: 'Delete',
      destructive: true,
      option: 'Also delete the volumes without a name',
      name: list.length === 1 ? (list[0]?.name ?? server.name) : server.name,
      run: (volumes) =>
        void docker
          .change(server.id, {
            do: 'remove',
            kind: 'container',
            ids: list.map((container) => container.id),
            force: runs,
            volumes,
          })
          .then((done) => {
            if (done) toasts.ok(`Deleted ${names(list)}.`);
          }),
    });
  }

  /** Ports that may be web pages. They are opened through a tunnel. */
  const pages = (container: Container) =>
    container.ports
      .filter(({ inside, port }) => port && inside.endsWith('/tcp'))
      // Docker lists the same port once for each kind of address.
      .filter(({ port }, index, all) => all.findIndex((other) => other.port === port) === index)
      .slice(0, 4)
      .map(({ inside, address, port }) => ({
        address: ['', '0.0.0.0', '::'].includes(address) ? '127.0.0.1' : address,
        port,
        secure: /^(443|8443)\//.test(inside),
      }));

  const locked = $derived(server.read_only || busy || !chosen.length);
  const anyRuns = $derived(chosen.some((container) => container.state === 'running'));
  const allRun = $derived(chosen.every((container) => container.state === 'running'));
  const menu = $derived.by((): MenuItem[] => {
    const single: MenuItem[] = one
      ? [
          { label: 'Details', run: () => (detail = one.id) },
          { label: 'Follow the log', run: () => docker.logs(server.id, one) },
          {
            label: 'Open a shell',
            disabled: server.read_only || one.state !== 'running',
            run: () => docker.shell(server.id, one),
          },
          ...pages(one).map(({ address, port, secure }) => ({
            label: `Open port ${port} in the browser`,
            disabled: one.state !== 'running',
            run: () => void tunnels.browse(server.id, one.name, address, port, secure),
          })),
          { label: 'Rename', disabled: locked, run: () => (renaming = one) },
        ]
      : [];
    return [
      ...single,
      {
        label: 'Start',
        separator: single.length > 0,
        disabled: locked || allRun,
        run: () => void act('start'),
      },
      { label: 'Stop', disabled: locked || !anyRuns, run: () => askTo('stop') },
      { label: 'Restart', disabled: locked, run: () => askTo('restart') },
      { label: 'Pause', disabled: locked || !anyRuns, run: () => void act('pause') },
      {
        label: 'Resume',
        disabled: locked || !chosen.some((container) => container.state === 'paused'),
        run: () => void act('unpause'),
      },
      { label: 'Kill', danger: true, disabled: locked || !anyRuns, run: () => askTo('kill') },
      { label: 'Delete', separator: true, danger: true, disabled: locked, run: askToDelete },
    ];
  });

  function openMenu(event: MouseEvent) {
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
    menuAt = { x: box.left, y: box.bottom + 4 };
  }
</script>

<div class="actions">
  <TextField
    label="Filter"
    hideLabel
    type="search"
    placeholder="Filter by name, image or stack"
    bind:value={search}
  />
  <Select
    label="Show"
    hideLabel
    bind:value={which}
    options={[
      { value: 'all', label: 'All containers' },
      { value: 'running', label: 'Running' },
      { value: 'stopped', label: 'Not running' },
      { value: 'trouble', label: 'With problems' },
    ]}
  />
  <Button disabled={!one} onclick={() => one && docker.logs(server.id, one)}>Logs</Button>
  <Button
    disabled={server.read_only || one?.state !== 'running'}
    onclick={() => one && docker.shell(server.id, one)}
  >
    Shell
  </Button>
  {#if anyRuns}
    <Button disabled={locked} onclick={() => askTo('stop')}>Stop</Button>
  {:else}
    <Button disabled={locked} onclick={() => act('start')}>Start</Button>
  {/if}
  <Button disabled={locked} onclick={() => askTo('restart')}>Restart</Button>
  <Button disabled={!chosen.length} aria-haspopup="menu" onclick={openMenu}>More</Button>
</div>
<DataTable
  label="Containers"
  rows={found}
  columns={COLUMNS}
  rowKey={(container) => container.id}
  multiple
  bind:sortBy
  bind:ascending
  bind:selected
  empty={containers.length ? 'No container matches.' : 'There are no containers yet.'}
  onopen={(container) => (detail = container.id)}
  onmenu={(at) => (menuAt = at)}
>
  {#snippet cell(container, key)}
    {const now = $derived(load(container))}
    {#if key === 'name'}
      <span class={['dot', containerTone(container)]} aria-hidden="true"></span>{container.name}
    {:else if key === 'state'}{containerState(container)}
    {:else if key === 'cpu'}{now ? formatPercent(now.cpu) : ''}
    {:else if key === 'memory'}{now ? formatBytes(now.memory) : ''}
    {:else if key === 'image'}<span title={container.image}>{container.image}</span>
    {:else if key === 'ports'}{container.ports.map(portText).join(', ')}
    {:else}{formatAgo(Date.parse(container.created) / 1000)}{/if}
  {/snippet}
</DataTable>

<Menu
  at={menuAt}
  items={menu}
  label="Actions for containers"
  onclose={() => (menuAt = undefined)}
/>
{#if shown}
  <ContainerDialog
    {server}
    container={shown}
    stats={load(shown)}
    onclose={() => (detail = undefined)}
  />
{/if}
{#if renaming}
  {const target = $derived(renaming)}
  <NameDialog
    title="Rename {target.name}"
    label="New name"
    value={target.name}
    confirmLabel="Rename"
    onsubmit={async (name) => {
      await docker.call(server.id, { do: 'rename', id: target.id, name });
      await docker.read(server.id);
    }}
    onclose={() => (renaming = undefined)}
  />
{/if}

<style>
  .dot {
    display: inline-block;
    width: 8px;
    height: 8px;
    margin-right: var(--s-2);
    border-radius: var(--r-round);
    background: transparent;
    box-shadow: inset 0 0 0 1.5px var(--text-2);
  }
  .ok {
    background: var(--ok);
    box-shadow: none;
  }
  .warn {
    background: var(--warn);
    box-shadow: none;
  }
  .danger {
    border-radius: 2px;
    background: var(--danger);
    box-shadow: none;
  }
</style>
