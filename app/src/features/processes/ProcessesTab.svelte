<script lang="ts">
  import { untrack } from 'svelte';

  import {
    Button,
    ConfirmDialog,
    DataTable,
    ErrorState,
    Menu,
    Select,
    Skeleton,
    type TableColumn,
    Tabs,
    TextField,
    toasts,
  } from '$lib/design';
  import { formatBytes, formatDuration } from '$lib/format';
  import {
    type IpcError,
    type Port,
    type Probe,
    type Process,
    type Server,
    serverCall,
    toIpcError,
  } from '$lib/ipc';
  import { formatPercent } from '$lib/metrics';
  import { report } from '$lib/stores/servers.svelte';
  import { preferences } from '$lib/stores/settings.svelte';

  import ProcessDialog from './ProcessDialog.svelte';

  interface Props {
    server: Server;
    probe: Probe;
  }

  let { server, probe }: Props = $props();

  type View = 'programs' | 'ports';
  type Which = 'all' | 'mine' | 'waiting' | 'zombies';

  let view = $state<View>('programs');
  let search = $state('');
  let which = $state<Which>('all');
  let programs = $state.raw<Process[]>();
  let ports = $state.raw<Port[]>();
  let failure = $state<IpcError>();
  let root = $state(false);
  let sortBy = $state('cpu');
  let ascending = $state(false);
  let portSort = $state('port');
  let portAscending = $state(true);
  let selected = $state<Set<string>>(new Set());
  let selectedPorts = $state<Set<string>>(new Set());
  let detail = $state.raw<Process>();
  let menuAt = $state<{ x: number; y: number }>();
  let ending = $state.raw<{ process: Process; signal: 'term' | 'kill' }>();

  const isRoot = $derived(probe.uid === 0);
  const maySudo = $derived(!isRoot && server.sudo.kind !== 'none');
  /** Programs of other users need more rights. */
  const needsRoot = (process: Process) => !isRoot && process.user !== probe.user;
  const keyOf = (process: Process) => `${process.pid}:${process.start}`;
  const portKey = (port: Port) => `${port.protocol} ${port.address} ${port.port}`;

  async function read() {
    try {
      if (view === 'programs')
        programs = await serverCall<Process[]>(server.id, 'processes', { do: 'list' });
      else ports = await serverCall<Port[]>(server.id, 'processes', { do: 'ports', root });
      failure = undefined;
    } catch (thrown) {
      const error = toIpcError(thrown);
      if (error.code === 'cancelled' || error.code === 'sudo_refused') {
        root = false;
        report(error);
      } else failure = error;
    }
  }

  // Reads again after the last answer has arrived, so that a slow server is not flooded.
  $effect(() => {
    void [view, root];
    const seconds = Math.max(
      2,
      untrack(() => preferences.current?.metrics_interval ?? 2),
    );
    let timer: ReturnType<typeof setTimeout>;
    let over = false;
    const turn = async () => {
      if (!document.hidden) await read();
      if (!over) timer = setTimeout(turn, seconds * 1000);
    };
    void untrack(turn);
    return () => {
      over = true;
      clearTimeout(timer);
    };
  });

  const words = $derived(search.toLowerCase().split(/\s+/).filter(Boolean));
  const matches = (text: string) => words.every((word) => text.toLowerCase().includes(word));
  const found = $derived(
    (programs ?? []).filter(
      (process) =>
        (which === 'all' ||
          (which === 'mine' && process.user === probe.user) ||
          (which === 'waiting' && process.state === 'D') ||
          (which === 'zombies' && process.state === 'Z')) &&
        matches(`${process.pid} ${process.user} ${process.command}`),
    ),
  );
  const foundPorts = $derived(
    (ports ?? []).filter((port) =>
      matches(
        `${port.port} ${port.protocol} ${port.address} ${port.listeners.map((l) => l.name).join(' ')}`,
      ),
    ),
  );
  const hidden = $derived((ports ?? []).some((port) => !port.listeners.length));
  const chosen = $derived((programs ?? []).find((process) => selected.has(keyOf(process))));
  const chosenPort = $derived((ports ?? []).find((port) => selectedPorts.has(portKey(port))));

  const COLUMNS: TableColumn<Process>[] = [
    { key: 'pid', label: 'PID', width: '64px', sort: (p) => p.pid, numeric: true },
    { key: 'user', label: 'User', width: '96px', sort: (p) => p.user, from: 620 },
    { key: 'cpu', label: 'CPU', width: '56px', sort: (p) => p.cpu, numeric: true },
    { key: 'memory', label: 'Memory', width: '72px', sort: (p) => p.memory, numeric: true },
    { key: 'age', label: 'Runs for', width: '96px', sort: (p) => p.age, numeric: true, from: 760 },
    { key: 'command', label: 'Command', width: 'minmax(0, 1fr)', sort: (p) => p.command },
  ];
  const PORT_COLUMNS: TableColumn<Port>[] = [
    { key: 'port', label: 'Port', width: '64px', sort: (p) => p.port, numeric: true },
    { key: 'protocol', label: 'Protocol', width: '72px', sort: (p) => p.protocol },
    { key: 'address', label: 'Reachable from', width: 'minmax(0, 1fr)', sort: (p) => p.address },
    {
      key: 'program',
      label: 'Program',
      width: 'minmax(0, 1fr)',
      sort: (p) => p.listeners[0]?.name ?? '',
    },
  ];

  function reach(address: string): string {
    if (address === '0.0.0.0' || address === '::') return 'Everywhere';
    if (address.startsWith('127.') || address === '::1') return 'Only this server';
    return address;
  }

  /** Opens the program behind a port; the list may not have been read yet. */
  async function ownerOf(port: Port | undefined, then: (process: Process) => void) {
    const pid = port?.listeners[0]?.pid;
    if (pid === undefined) return;
    try {
      programs = await serverCall<Process[]>(server.id, 'processes', { do: 'list' });
      const process = programs.find((entry) => entry.pid === pid);
      if (process) then(process);
      else toasts.info('This program has already ended.');
    } catch (thrown) {
      report(thrown);
    }
  }

  async function end() {
    const target = ending;
    ending = undefined;
    if (!target) return;
    const { process, signal } = target;
    try {
      await serverCall(server.id, 'processes', {
        do: 'signal',
        pid: process.pid,
        start: process.start,
        signal,
        root: needsRoot(process),
      });
      toasts.ok(`${process.name} was told to ${signal === 'kill' ? 'die' : 'end'}.`);
      await read();
    } catch (thrown) {
      report(thrown);
    }
  }

  const blocked = (process: Process | undefined) =>
    !process || server.read_only || process.own || (needsRoot(process) && !maySudo);
  const menu = $derived(
    chosen
      ? [
          { label: 'Details', run: () => (detail = chosen) },
          {
            label: 'Copy command',
            run: () => void navigator.clipboard.writeText(chosen.command),
          },
          {
            label: 'Terminate',
            separator: true,
            danger: true,
            disabled: blocked(chosen),
            run: () => (ending = { process: chosen, signal: 'term' }),
          },
          {
            label: 'Kill',
            danger: true,
            disabled: blocked(chosen),
            run: () => (ending = { process: chosen, signal: 'kill' }),
          },
        ]
      : [],
  );
</script>

<div class="tab">
  <div class="bar">
    <div class="views">
      <Tabs
        tabs={[
          { id: 'programs', label: 'Programs' },
          { id: 'ports', label: 'Open ports' },
        ]}
        active={view}
        label="Programs and ports"
        onselect={(id) => {
          view = id;
          failure = undefined;
        }}
      />
    </div>
    <TextField
      label="Filter"
      hideLabel
      type="search"
      placeholder={view === 'programs' ? 'Filter by name, user or PID' : 'Port or program'}
      bind:value={search}
    />
    {#if view === 'programs'}
      <Select
        label="Show"
        hideLabel
        bind:value={which}
        options={[
          { value: 'all', label: 'All programs' },
          { value: 'mine', label: `Of ${probe.user}` },
          { value: 'waiting', label: 'Waiting for disks' },
          { value: 'zombies', label: 'Zombies' },
        ]}
      />
      <Button disabled={!chosen} onclick={() => (detail = chosen)}>Details</Button>
      <Button
        variant="danger"
        disabled={blocked(chosen)}
        onclick={() => chosen && (ending = { process: chosen, signal: 'term' })}
      >
        Terminate
      </Button>
    {:else}
      {#if hidden && maySudo && !root}
        <Button onclick={() => (root = true)}>Show all programs with sudo</Button>
      {/if}
      <Button
        disabled={!chosenPort?.listeners.length}
        onclick={() => ownerOf(chosenPort, (process) => (detail = process))}
      >
        Details
      </Button>
      <Button
        variant="danger"
        disabled={!chosenPort?.listeners.length || server.read_only}
        onclick={() =>
          ownerOf(chosenPort, (process) => {
            if (process.own) toasts.info('This program carries the connection of VYRON.');
            else ending = { process, signal: 'term' };
          })}
      >
        Terminate
      </Button>
    {/if}
  </div>

  {#if failure}
    <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail} />
  {:else if view === 'programs'}
    {#if !programs}
      <div class="wait"><Skeleton rows={8} label="Reading programs" /></div>
    {:else}
      <DataTable
        label="Programs"
        rows={found}
        columns={COLUMNS}
        rowKey={keyOf}
        bind:sortBy
        bind:ascending
        bind:selected
        empty="No program matches."
        onopen={(process) => (detail = process)}
        onmenu={(at) => (menuAt = at)}
      >
        {#snippet cell(process, key)}
          {#if key === 'pid'}{process.pid}
          {:else if key === 'user'}{process.user}
          {:else if key === 'cpu'}{formatPercent(process.cpu)}
          {:else if key === 'memory'}{formatBytes(process.memory)}
          {:else if key === 'age'}{formatDuration(process.age)}
          {:else}<code title={process.command}>{process.command}</code>{/if}
        {/snippet}
      </DataTable>
    {/if}
  {:else if !ports}
    <div class="wait"><Skeleton rows={8} label="Reading ports" /></div>
  {:else}
    <DataTable
      label="Open ports"
      rows={foundPorts}
      columns={PORT_COLUMNS}
      rowKey={portKey}
      bind:sortBy={portSort}
      bind:ascending={portAscending}
      bind:selected={selectedPorts}
      empty={search ? `Nothing listens on “${search}”.` : 'No port is open.'}
      onopen={(port) => ownerOf(port, (process) => (detail = process))}
    >
      {#snippet cell(port, key)}
        {#if key === 'port'}{port.port}
        {:else if key === 'protocol'}{port.protocol.toUpperCase()}
        {:else if key === 'address'}<span title={port.address}>{reach(port.address)}</span>
        {:else if port.listeners.length}
          {port.listeners.map((listener) => `${listener.name} (${listener.pid})`).join(', ')}
        {:else}<span class="note">belongs to another user</span>{/if}
      {/snippet}
    </DataTable>
  {/if}
</div>

<Menu
  at={menuAt}
  items={menu}
  label="Actions for this program"
  onclose={() => (menuAt = undefined)}
/>
{#if detail}
  <ProcessDialog
    {server}
    process={detail}
    needsRoot={needsRoot(detail)}
    {maySudo}
    onclose={() => (detail = undefined)}
    onchange={read}
  />
{/if}
<ConfirmDialog
  open={ending !== undefined}
  destructive
  title={ending
    ? `${ending.signal === 'kill' ? 'Kill' : 'Terminate'} ${ending.process.name} (${ending.process.pid}) on ${server.name}?`
    : ''}
  message={ending
    ? `${ending.process.command}\n\n${
        ending.signal === 'kill'
          ? 'It ends at once and cannot save anything.'
          : 'It is asked to end and may finish its work first.'
      }${needsRoot(ending.process) ? ' It belongs to another user, so this uses sudo.' : ''}`
    : ''}
  confirmLabel={ending?.signal === 'kill' ? 'Kill' : 'Terminate'}
  {...preferences.typedConfirmation(server) !== undefined && ending
    ? { requireText: ending.process.name }
    : {}}
  onconfirm={end}
  oncancel={() => (ending = undefined)}
/>

<style>
  .tab {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }
  .bar {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    flex: none;
    padding: 0 var(--s-5);
    border-bottom: var(--border);
  }
  .views {
    flex: none;
    height: var(--header-h);
  }
  .bar :global(.field:first-of-type) {
    flex: 1;
    min-width: 80px;
  }
  .bar > :global(:nth-child(2)) {
    max-width: 320px;
    margin-inline: var(--s-2) auto;
  }
  .wait {
    padding: var(--s-5);
  }
  code {
    display: block;
    overflow: hidden;
    font-size: var(--fs-12);
    text-overflow: ellipsis;
  }
  .note {
    color: var(--text-2);
  }
</style>
