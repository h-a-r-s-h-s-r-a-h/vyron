<script lang="ts">
  import { untrack } from 'svelte';

  import {
    Button,
    DataTable,
    ErrorState,
    Menu,
    type MenuItem,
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
    type Probe,
    type Server,
    serverCall,
    type Service,
    type ServiceAction,
    type ServiceManager,
    toIpcError,
  } from '$lib/ipc';
  import { formatPercent } from '$lib/metrics';
  import { logs } from '$lib/stores/logs.svelte';
  import { report } from '$lib/stores/servers.svelte';

  import type { Question } from '../workspace/ask';
  import AskDialog from '../workspace/AskDialog.svelte';
  import ServiceDialog from './ServiceDialog.svelte';
  import TimersView from './TimersView.svelte';

  interface Props {
    server: Server;
    probe: Probe;
  }

  let { server, probe }: Props = $props();

  type View = ServiceManager | 'timers';
  type Which = 'all' | 'running' | 'failed' | 'stopped';

  const PAUSE_MS = 4000;
  const LABELS: Record<View, string> = {
    systemd: 'Services',
    timers: 'Timers',
    openrc: 'Services',
    sysv: 'Services',
    supervisor: 'Supervisor',
    pm2: 'PM2',
  };

  let managers = $state.raw<ServiceManager[]>();
  let picked = $state<View>();
  let list = $state.raw<Service[]>();
  let failure = $state<IpcError>();
  /** For Supervisor and PM2: theirs of root. */
  let root = $state(false);
  let search = $state('');
  let which = $state<Which>('all');
  let sortBy = $state('name');
  let ascending = $state(true);
  let selected = $state<Set<string>>(new Set());
  let detail = $state.raw<Service>();
  let menuAt = $state<{ x: number; y: number }>();
  let asking = $state.raw<Question>();
  let busy = $state(false);

  const view = $derived(picked ?? managers?.[0]);
  const views = $derived(
    (managers ?? []).flatMap((manager): View[] =>
      manager === 'systemd' ? ['systemd', 'timers'] : [manager],
    ),
  );
  const isRoot = $derived(probe.uid === 0);
  const maySudo = $derived(!isRoot && server.sudo.kind !== 'none');
  /** Services of the system can only be changed as root. */
  const ofSystem = $derived(view !== 'supervisor' && view !== 'pm2');
  const mayAct = $derived(!server.read_only && (!ofSystem || isRoot || maySudo));

  $effect(() => {
    const { id } = server;
    serverCall<ServiceManager[]>(id, 'services', { do: 'managers' }).then(
      (found) => (managers = found),
      (thrown: unknown) => (failure = toIpcError(thrown)),
    );
  });

  async function read() {
    const manager = view;
    if (!manager || manager === 'timers') return;
    try {
      const found = await serverCall<Service[]>(server.id, 'services', {
        do: 'list',
        manager,
        root,
      });
      if (manager !== view) return;
      list = found;
      failure = undefined;
    } catch (thrown) {
      const error = toIpcError(thrown);
      if (error.code === 'cancelled' || error.code === 'sudo_refused') {
        root = false;
        report(error);
      } else if (manager === view) failure = error;
    }
  }

  // Reads again after the last answer has arrived, so that a slow server is not flooded.
  $effect(() => {
    void [view, root];
    let timer: ReturnType<typeof setTimeout>;
    let over = false;
    const turn = async () => {
      // A refusal does not change by asking again.
      if (!document.hidden && failure?.code !== 'permission_denied') await read();
      if (!over) timer = setTimeout(turn, PAUSE_MS);
    };
    untrack(() => {
      list = failure = undefined;
      selected = new Set();
      void turn();
    });
    return () => {
      over = true;
      clearTimeout(timer);
    };
  });

  const words = $derived(search.toLowerCase().split(/\s+/).filter(Boolean));
  const found = $derived(
    (list ?? []).filter((service) => {
      const text = `${service.name} ${service.description}`.toLowerCase();
      return (
        (which === 'all' ||
          (which === 'running' && service.state === 'running') ||
          (which === 'failed' && service.state === 'failed') ||
          (which === 'stopped' && ['stopped', 'done'].includes(service.state))) &&
        words.every((word) => text.includes(word))
      );
    }),
  );
  const failed = $derived((list ?? []).filter((service) => service.state === 'failed').length);
  const chosen = $derived((list ?? []).filter((service) => selected.has(service.id)));
  const one = $derived(chosen.length === 1 ? chosen[0] : undefined);
  const anyRuns = $derived(chosen.some((service) => service.state === 'running'));

  const STATES: Record<Service['state'], string> = {
    running: 'Running',
    done: 'Finished',
    stopped: 'Stopped',
    failed: 'Failed',
    changing: 'Changing',
    unknown: 'Unknown',
  };
  const ORDER = ['failed', 'changing', 'running', 'done', 'unknown', 'stopped'];
  const start = (service: Service) =>
    service.enabled === null ? (service.fixed ? 'By others' : '') : service.enabled ? 'Yes' : 'No';

  const COLUMNS = $derived.by((): TableColumn<Service>[] => [
    { key: 'name', label: 'Name', width: 'minmax(120px, 1.2fr)', sort: (s) => s.name },
    { key: 'state', label: 'State', width: '96px', sort: (s) => ORDER.indexOf(s.state) },
    ...(ofSystem
      ? [{ key: 'start', label: 'Starts with server', width: '128px', sort: start, from: 640 }]
      : [
          {
            key: 'restarts',
            label: 'Restarts',
            width: '80px',
            sort: (s: Service) => s.restarts,
            numeric: true,
            from: 640,
          },
        ]),
    ...(view === 'pm2'
      ? [
          {
            key: 'cpu',
            label: 'CPU',
            width: '56px',
            sort: (s: Service) => s.cpu ?? -1,
            numeric: true,
          },
        ]
      : []),
    {
      key: 'memory',
      label: 'Memory',
      width: '72px',
      sort: (s) => s.memory ?? -1,
      numeric: true,
      from: 560,
    },
    {
      key: 'age',
      label: 'Running for',
      width: '104px',
      sort: (s) => s.age ?? -1,
      numeric: true,
      from: 760,
    },
    {
      key: 'description',
      label: 'Description',
      width: 'minmax(0, 1.4fr)',
      sort: (s) => s.description,
      from: 900,
    },
  ]);

  const DONE: Record<ServiceAction, string> = {
    start: 'Started',
    stop: 'Stopped',
    restart: 'Restarted',
    reload: 'Reloaded',
    enable: 'Starts with the server:',
    disable: 'No longer starts with the server:',
    delete: 'Removed',
    reset: 'Forgot the failures of',
    refresh: 'Read the configuration again',
    save: 'Saved the list',
  };
  const namesOf = (services: Service[]) =>
    services.length === 1 ? (services[0]?.name ?? '') : `${services.length} services`;

  async function send(action: ServiceAction, names: string[], text = '') {
    busy = true;
    const manager = view === 'timers' ? 'systemd' : view;
    try {
      await serverCall(server.id, 'services', { do: 'act', manager, action, names, root });
      toasts.ok(`${DONE[action]}${text ? ` ${text}` : ''}.`);
    } catch (thrown) {
      report(thrown);
    } finally {
      busy = false;
      await read();
    }
  }
  const act = (action: ServiceAction, services = chosen) =>
    send(
      action,
      services.map((service) => service.id),
      namesOf(services),
    );

  /** Stopping is asked about, because something may depend on it. */
  function askTo(action: 'stop' | 'restart' | 'delete') {
    const services = chosen;
    const verb = { stop: 'Stop', restart: 'Restart', delete: 'Remove' }[action];
    // Without it nobody gets in again.
    const isLogin = services.some((service) =>
      /^(ssh|sshd|dropbear)(\.service)?$/.test(service.id),
    );
    ask({
      title: `${verb} ${namesOf(services)} on ${server.name}?`,
      message: `${services.map((service) => service.name).join(', ')}\n\n${
        isLogin && action === 'stop'
          ? 'This is the SSH server. When it stops, VYRON and everybody else can no longer log in.'
          : {
              stop: 'What it does is not available until it is started again.',
              restart: 'What it does is not available for a moment.',
              delete: 'PM2 stops it and takes it off its list. Its files stay.',
            }[action]
      }`,
      confirmLabel: verb,
      destructive: action !== 'restart',
      ...(isLogin && action === 'stop' ? { name: server.name } : {}),
      run: () => void act(action, services),
    });
  }
  const ask = (question: Question) => (asking = question);

  function openLog(service: Service) {
    if (view === 'systemd') logs.journal(server.id, service.name, { unit: service.id }, root);
    else if (view === 'supervisor') logs.program(server.id, service.id, root);
    else if (view === 'pm2') logs.file(server.id, service.logs, service.name, root);
  }
  const hasLog = $derived(
    !!one &&
      ((view === 'systemd' && probe.tools.includes('journalctl')) ||
        view === 'supervisor' ||
        one.logs.length > 0),
  );

  const locked = $derived(!mayAct || busy || !chosen.length);
  const menu = $derived.by((): MenuItem[] => {
    const items: MenuItem[] = [
      { label: 'Status and files', disabled: !one, run: () => (detail = one) },
      { label: 'Follow the log', disabled: !hasLog, run: () => one && openLog(one) },
      { label: 'Start', separator: true, disabled: locked, run: () => void act('start') },
      { label: 'Stop', disabled: locked || !anyRuns, run: () => askTo('stop') },
      { label: 'Restart', disabled: locked, run: () => askTo('restart') },
    ];
    if (view !== 'supervisor')
      items.push({
        label: 'Reload the configuration',
        disabled: locked || !anyRuns,
        run: () => void act('reload'),
      });
    if (ofSystem)
      items.push(
        {
          label: 'Start with the server',
          separator: true,
          disabled: locked || chosen.every((service) => service.enabled !== false),
          run: () => void act('enable'),
        },
        {
          label: 'Do not start with the server',
          disabled: locked || chosen.every((service) => !service.enabled),
          run: () => void act('disable'),
        },
      );
    if (view === 'systemd')
      items.push(
        {
          label: 'Forget failures',
          separator: true,
          disabled: locked || chosen.every((service) => service.state !== 'failed'),
          run: () => void act('reset'),
        },
        {
          label: 'Read unit files again',
          disabled: !mayAct || busy,
          run: () => void send('refresh', []),
        },
      );
    if (view === 'supervisor')
      items.push({
        label: 'Apply changed configuration',
        separator: true,
        disabled: !mayAct || busy,
        run: () => void send('refresh', []),
      });
    if (view === 'pm2')
      items.push(
        {
          label: 'Save the list for the next start',
          separator: true,
          disabled: !mayAct || busy,
          run: () => void send('save', []),
        },
        { label: 'Remove from PM2', danger: true, disabled: locked, run: () => askTo('delete') },
      );
    return items;
  });
</script>

<div class="tab">
  <div class="top">
    {#if views.length}
      <Tabs
        tabs={views.map((id) => ({ id, label: LABELS[id] }))}
        active={view ?? 'systemd'}
        label="Kinds of services"
        onselect={(id) => (picked = id)}
      />
    {/if}
    {#if ofSystem && maySudo && !server.read_only}
      <span class="note">Changes use sudo</span>
    {:else if !ofSystem && maySudo && !failure}
      <Button onclick={() => (root = !root)}>
        {root ? 'Stop using sudo' : 'Show those of root'}
      </Button>
    {/if}
  </div>
  <div class="body">
    {#if view === 'timers'}
      <TimersView
        {server}
        {mayAct}
        {ask}
        act={(action, names) => send(action, names, names.join(', '))}
      />
    {:else if failure && (!list || failure.code === 'permission_denied')}
      <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail}>
        {#snippet action()}
          {#if failure?.code === 'permission_denied' && maySudo && !root}
            <Button variant="primary" onclick={() => (root = true)}>Use sudo</Button>
          {/if}
          <Button
            onclick={() => {
              failure = undefined;
              void read();
            }}
          >
            Try again
          </Button>
        {/snippet}
      </ErrorState>
    {:else if !list}
      <div class="wait"><Skeleton rows={8} label="Reading services" /></div>
    {:else}
      <div class="actions">
        <TextField
          label="Filter"
          hideLabel
          type="search"
          placeholder="Filter services"
          bind:value={search}
        />
        <Select
          label="Show"
          hideLabel
          bind:value={which}
          options={[
            { value: 'all', label: 'All' },
            { value: 'running', label: 'Running' },
            { value: 'failed', label: `Failed (${failed})` },
            { value: 'stopped', label: 'Stopped' },
          ]}
        />
        <Button disabled={!hasLog} onclick={() => one && openLog(one)}>Log</Button>
        {#if anyRuns}
          <Button disabled={locked} onclick={() => askTo('stop')}>Stop</Button>
        {:else}
          <Button disabled={locked} onclick={() => act('start')}>Start</Button>
        {/if}
        <Button disabled={locked} onclick={() => askTo('restart')}>Restart</Button>
        <Button
          aria-haspopup="menu"
          onclick={(event: MouseEvent) => {
            const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
            menuAt = { x: box.left, y: box.bottom + 4 };
          }}
        >
          More
        </Button>
      </div>
      <DataTable
        label="Services"
        rows={found}
        columns={COLUMNS}
        rowKey={(service) => service.id}
        multiple
        bind:sortBy
        bind:ascending
        bind:selected
        empty={list.length ? 'No service matches.' : 'There is nothing here yet.'}
        onopen={(service) => (detail = service)}
        onmenu={(at) => (menuAt = at)}
      >
        {#snippet cell(service, key)}
          {#if key === 'name'}
            <span class={['dot', service.state]} aria-hidden="true"></span>{service.name}
          {:else if key === 'state'}<span title={service.said}>{STATES[service.state]}</span>
          {:else if key === 'start'}{start(service)}
          {:else if key === 'restarts'}{service.restarts}
          {:else if key === 'cpu'}{service.cpu === null ? '' : formatPercent(service.cpu)}
          {:else if key === 'memory'}{service.memory === null ? '' : formatBytes(service.memory)}
          {:else if key === 'age'}{service.age === null ? '' : formatDuration(service.age)}
          {:else}<span title={service.description}>{service.description}</span>{/if}
        {/snippet}
      </DataTable>
    {/if}
  </div>
</div>

<Menu at={menuAt} items={menu} label="Actions for services" onclose={() => (menuAt = undefined)} />
{#if detail && view && view !== 'timers'}
  <ServiceDialog
    {server}
    manager={view}
    service={detail}
    {root}
    onclose={() => (detail = undefined)}
  />
{/if}
<AskDialog {server} question={asking} onclose={() => (asking = undefined)} />

<style>
  .tab {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }
  .top {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--s-2);
    height: var(--header-h);
    padding: 0 var(--s-5) 0 var(--s-2);
    border-bottom: var(--border);
  }
  .top > :global(:first-child) {
    flex: 1;
    min-width: 0;
    height: 100%;
  }
  .note {
    flex: none;
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .body {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }
  .wait {
    padding: var(--s-5);
  }
  .body :global(.actions) {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
    padding: var(--s-2) var(--s-5);
    border-bottom: var(--border);
  }
  .body :global(.actions > .field:first-child) {
    flex: 1 1 140px;
    max-width: 320px;
    margin-right: auto;
  }
  .dot {
    display: inline-block;
    width: 8px;
    height: 8px;
    margin-right: var(--s-2);
    border-radius: var(--r-round);
    box-shadow: inset 0 0 0 1.5px var(--text-2);
  }
  .running {
    background: var(--ok);
    box-shadow: none;
  }
  .changing {
    background: var(--warn);
    box-shadow: none;
  }
  .failed {
    border-radius: 2px;
    background: var(--danger);
    box-shadow: none;
  }
</style>
