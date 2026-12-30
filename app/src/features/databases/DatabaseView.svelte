<script lang="ts">
  import { untrack } from 'svelte';

  import {
    Button,
    DataTable,
    EmptyState,
    ErrorState,
    Skeleton,
    type TableColumn,
    toasts,
  } from '$lib/design';
  import { backupName, ENGINE_NAMES, type Entry, isFull } from '$lib/databases';
  import { formatBytes, formatDuration } from '$lib/format';
  import {
    type DatabaseInfo,
    type IpcError,
    pickFile,
    pickSavePath,
    type Probe,
    type Server,
    toIpcError,
  } from '$lib/ipc';
  import { databases } from '$lib/stores/databases.svelte';
  import { docker } from '$lib/stores/docker.svelte';
  import { tunnels } from '$lib/stores/tunnels.svelte';

  import type { Ask } from '../workspace/ask';
  import LoginDialog from './LoginDialog.svelte';

  interface Props {
    server: Server;
    probe: Probe;
    entry: Entry;
    ask: Ask;
  }

  let { server, probe, entry, ask }: Props = $props();

  type Size = DatabaseInfo['databases'][number];

  let info = $state.raw<DatabaseInfo>();
  let failure = $state<IpcError>();
  let loggingIn = $state(false);
  /** Adminer was asked for, and only the login is missing. */
  let opening = $state(false);
  let busy = $state<'open' | 'tunnel'>();
  let port = $state<number>();
  let sortBy = $state('name');
  let ascending = $state(true);
  let selected = $state<Set<string>>(new Set());

  const database = $derived(entry.database);
  const full = $derived(isFull(database.engine));
  const chosen = $derived(info?.databases.find((one) => selected.has(one.name)));
  const adminer = $derived(
    probe.tools.includes(docker.place(server.id).podman ? 'podman' : 'docker') ||
      probe.tools.includes('php'),
  );
  // Only what decides how it is reached; the list is read again and again.
  const signature = $derived(JSON.stringify([entry.ready, database, docker.place(server.id)]));

  async function read() {
    failure = undefined;
    if (!entry.ready) return;
    try {
      info = await databases.info(server.id, database);
    } catch (thrown) {
      info = undefined;
      failure = toIpcError(thrown);
    }
  }
  $effect(() => {
    void signature;
    void untrack(read);
  });

  async function open(target = database) {
    busy = 'open';
    opening = !(await databases.open(server.id, target));
    loggingIn = opening;
    busy = undefined;
  }

  async function tunnel() {
    busy = 'tunnel';
    port = await tunnels.open(server.id, database.name, database.host, database.port);
    busy = undefined;
  }

  async function copy(text: string) {
    await navigator.clipboard.writeText(text);
    toasts.ok('Copied.');
  }

  async function backup({ name }: Size) {
    const to = await pickSavePath(`Save a backup of ${name}`, backupName(name));
    if (to && (await databases.work(server.id, database, name, { task: 'backup', to })))
      toasts.ok(`Saved a backup of ${name}.`);
  }

  async function restore({ name }: Size) {
    const from = await pickFile(`Choose a backup for ${name}`);
    if (!from) return;
    ask({
      title: `Restore ${name} on ${server.name}?`,
      message: `${from}\n\nTables that are in the backup replace those in the database. What was written since then is lost. ${
        database.engine === 'postgres'
          ? 'If something goes wrong, nothing changes.'
          : 'If something goes wrong in the middle, a part is already replaced. Make a backup first.'
      }`,
      confirmLabel: 'Restore',
      destructive: true,
      name,
      run: () =>
        void databases.work(server.id, database, name, { task: 'restore', from }).then((done) => {
          if (done) toasts.ok(`Restored ${name}.`);
          return read();
        }),
    });
  }

  const COLUMNS: TableColumn<Size>[] = [
    { key: 'name', label: 'Database', width: 'minmax(0, 1fr)', sort: (one) => one.name },
    { key: 'size', label: 'Size', width: '96px', sort: (one) => one.bytes ?? -1, numeric: true },
  ];
</script>

<div class="view">
  <header>
    <div>
      <h2>{database.name}</h2>
      <p>
        {info ? `${ENGINE_NAMES[database.engine]} ${info.version}` : ENGINE_NAMES[database.engine]},
        {database.container
          ? `container ${database.container}`
          : `${database.host}:${database.port}`}
        {#if !entry.found && (database.container || ['127.0.0.1', 'localhost'].includes(database.host))}
          <span class="gone">Not running</span>
        {/if}
      </p>
    </div>
    <div class="buttons">
      {#if full}
        <Button
          variant="primary"
          disabled={server.read_only || !adminer || !database.host}
          loading={busy === 'open'}
          title={server.read_only
            ? 'This server is read-only in VYRON, and Adminer could change it.'
            : 'Adminer runs on the server only while its window is open'}
          onclick={() => open()}
        >
          Open in Adminer
        </Button>
      {/if}
      <Button loading={busy === 'tunnel'} disabled={!database.host} onclick={tunnel}>
        Open a tunnel
      </Button>
      <Button onclick={() => (loggingIn = true)}>Login</Button>
      {#if database.id}
        <Button onclick={() => databases.forget(server.id, database.id)}>Forget</Button>
      {/if}
    </div>
  </header>
  {#if port}
    <p class="tunnel" role="status">
      Database programs on this computer reach it at
      <code class="selectable">127.0.0.1:{port}</code>
      <Button onclick={() => copy(`127.0.0.1:${port}`)}>Copy</Button>
    </p>
  {/if}
  {#if full && !adminer}
    <p class="tunnel">
      Adminer needs Docker or PHP on the server, and there is neither. A tunnel works with a program
      on this computer.
    </p>
  {/if}
  {#if !entry.ready}
    <EmptyState
      message="VYRON has no login for this database yet."
      detail={full
        ? 'Open in Adminer tries the login of the server and asks when it does not fit.'
        : 'It is needed to see what is in it.'}
    >
      {#snippet action()}
        <Button variant="primary" onclick={() => (loggingIn = true)}>Log in</Button>
      {/snippet}
    </EmptyState>
  {:else if failure}
    <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail}>
      {#snippet action()}
        <Button onclick={read}>Try again</Button>
        <Button variant="primary" onclick={() => (loggingIn = true)}>Change the login</Button>
      {/snippet}
    </ErrorState>
  {:else if !info}
    <div class="wait"><Skeleton rows={5} label="Reading the database" /></div>
  {:else}
    <dl>
      <div>
        <dt>Running for</dt>
        <dd>{formatDuration(info.uptime)}</dd>
      </div>
      <div>
        <dt>Connections</dt>
        <dd>{info.connections} of {info.most_connections}</dd>
      </div>
    </dl>
    <div class="actions">
      {#if full}
        <Button disabled={!chosen} onclick={() => chosen && backup(chosen)}>Back up</Button>
        <Button disabled={!chosen || server.read_only} onclick={() => chosen && restore(chosen)}>
          Restore
        </Button>
        <span>{chosen ? chosen.name : 'Choose a database to back it up.'}</span>
      {:else}<span>VYRON does not back up this kind of database.</span>{/if}
    </div>
    <DataTable
      label="Databases"
      rows={info.databases}
      columns={COLUMNS}
      rowKey={(one) => one.name}
      bind:sortBy
      bind:ascending
      bind:selected
    >
      {#snippet cell(one, key)}
        {#if key === 'name'}{one.name}
        {:else}{one.bytes === null ? 'unknown' : formatBytes(one.bytes)}{/if}
      {/snippet}
    </DataTable>
  {/if}
</div>

{#if loggingIn}
  <LoginDialog
    {server}
    {probe}
    {database}
    toOpen={opening}
    onsaved={(next) => {
      if (opening) void open(next);
    }}
    onclose={() => {
      loggingIn = false;
      opening = false;
    }}
  />
{/if}

<style>
  .view {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  header {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
    padding: var(--s-4) var(--s-5);
  }
  h2 {
    font-size: var(--fs-16);
    overflow-wrap: anywhere;
  }
  header p,
  dt,
  .actions span {
    color: var(--text-2);
  }
  .gone {
    margin-left: var(--s-2);
    color: var(--warn);
  }
  .buttons,
  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
  }
  .actions {
    padding: var(--s-2) var(--s-5);
    border-bottom: var(--border);
  }
  .tunnel {
    padding: 0 var(--s-5) var(--s-3);
    color: var(--text-1);
  }
  dl {
    display: flex;
    gap: var(--s-6);
    margin: 0;
    padding: 0 var(--s-5) var(--s-3);
  }
  dd {
    margin: 0;
    font-variant-numeric: tabular-nums;
  }
  .wait {
    padding: var(--s-5);
  }
</style>
