<script lang="ts">
  import { untrack } from 'svelte';

  import {
    Button,
    Checkbox,
    DataTable,
    ErrorState,
    Select,
    Skeleton,
    type TableColumn,
    TextField,
    toasts,
  } from '$lib/design';
  import { formatAgo, formatBytes } from '$lib/format';
  import {
    type IpcError,
    type LogFile,
    type Probe,
    type Server,
    serverCall,
    toIpcError,
  } from '$lib/ipc';
  import { logs } from '$lib/stores/logs.svelte';
  import { placeOf } from '$lib/stores/projects.svelte';
  import { report, servers } from '$lib/stores/servers.svelte';

  import NameDialog from '../files/NameDialog.svelte';
  import type { Question } from '../workspace/ask';
  import AskDialog from '../workspace/AskDialog.svelte';
  import SummaryDialog from './SummaryDialog.svelte';

  interface Props {
    server: Server;
    probe: Probe;
  }

  let { server, probe }: Props = $props();

  type Row = LogFile & { project?: string };

  let common = $state.raw<LogFile[]>();
  let failure = $state<IpcError>();
  let unit = $state('');
  let level = $state('');
  let boot = $state(true);
  let path = $state('');
  let search = $state('');
  let sortBy = $state('path');
  let ascending = $state(true);
  let selected = $state<Set<string>>(new Set());
  let searching = $state.raw<Row>();
  let counting = $state.raw<Row>();
  let asking = $state.raw<Question>();

  const hasJournal = $derived(probe.tools.includes('journalctl'));
  const maySudo = $derived(probe.uid !== 0 && server.sudo.kind !== 'none');

  async function read() {
    try {
      common = await serverCall<LogFile[]>(server.id, 'logs', { do: 'common' });
      failure = undefined;
    } catch (thrown) {
      failure = toIpcError(thrown);
    }
  }
  $effect(() => {
    void untrack(read);
  });

  const rows = $derived.by((): Row[] => {
    const pinned = servers.projects
      .filter((project) => project.server === server.id)
      .flatMap((project) =>
        project.logs.map((file) => ({
          path: placeOf(project, file),
          project: project.name,
          size: -1,
          changed: 0,
          readable: true,
        })),
      );
    return [...pinned, ...(common ?? [])].filter((row) =>
      `${row.path} ${'project' in row ? row.project : ''}`
        .toLowerCase()
        .includes(search.toLowerCase()),
    );
  });
  const chosen = $derived(rows.find((row) => selected.has(row.path)));
  const asRoot = (row: Row) => !row.readable && maySudo;

  const COLUMNS: TableColumn<Row>[] = [
    { key: 'path', label: 'File', width: 'minmax(0, 1fr)', sort: (row) => row.path },
    { key: 'size', label: 'Size', width: '88px', sort: (row) => row.size, numeric: true },
    { key: 'changed', label: 'Written', width: '112px', sort: (row) => row.changed, from: 560 },
  ];

  const follow = (row: Row) =>
    logs.file(
      server.id,
      [row.path],
      row.project ? `${row.project}: ${row.path.split('/').pop() ?? ''}` : row.path,
      asRoot(row),
    );

  function openJournal() {
    const name = unit.trim();
    const words = [name || 'Journal', level && `${level} and worse`].filter(Boolean);
    logs.journal(server.id, words.join(', '), {
      ...(name ? { unit: name } : {}),
      ...(level ? { level } : {}),
      ...(boot ? { boot } : {}),
    });
  }

  function askToEmpty(row: Row) {
    asking = {
      title: `Empty ${row.path} on ${server.name}?`,
      message: `Everything in it is lost. The program that writes to it goes on.${
        asRoot(row) ? ' This uses sudo.' : ''
      }`,
      confirmLabel: 'Empty',
      destructive: true,
      name: row.path,
      run: () =>
        void serverCall(server.id, 'logs', { do: 'empty', path: row.path, root: asRoot(row) }).then(
          () => {
            toasts.ok(`Emptied ${row.path}.`);
            return read();
          },
          report,
        ),
    };
  }
</script>

<div class="tab">
  {#if hasJournal}
    <form
      onsubmit={(event) => {
        event.preventDefault();
        openJournal();
      }}
    >
      <TextField label="Journal of a service" placeholder="all services" mono bind:value={unit} />
      <Select
        label="Level"
        bind:value={level}
        options={[
          { value: '', label: 'Everything' },
          { value: 'notice', label: 'Notices and worse' },
          { value: 'warning', label: 'Warnings and worse' },
          { value: 'error', label: 'Errors only' },
        ]}
      />
      <div class="check"><Checkbox label="Since the last start" bind:checked={boot} /></div>
      <Button variant="primary" type="submit">Follow the journal</Button>
      <Button onclick={() => logs.kernel(server.id)}>Kernel</Button>
    </form>
  {/if}
  <form
    onsubmit={(event) => {
      event.preventDefault();
      if (path.trim()) logs.file(server.id, [path.trim()]);
    }}
  >
    <TextField
      label="Any file"
      placeholder="/srv/app/storage/logs/app.log"
      mono
      bind:value={path}
    />
    <Button type="submit" disabled={!path.trim().startsWith('/')}>Follow</Button>
    {#if !hasJournal}<Button onclick={() => logs.kernel(server.id)}>Kernel</Button>{/if}
  </form>
  <div class="actions">
    <TextField
      label="Filter"
      hideLabel
      type="search"
      placeholder="Filter files"
      bind:value={search}
    />
    <Button disabled={!chosen} onclick={() => chosen && follow(chosen)}>Follow</Button>
    <Button
      disabled={!chosen || (chosen.project !== undefined && !/\.\w+$/.test(chosen.path))}
      onclick={() => (searching = chosen)}
    >
      Search older ones too
    </Button>
    <Button disabled={!chosen} onclick={() => (counting = chosen)}>Count visits</Button>
    <Button
      disabled={!chosen || server.read_only || !!chosen.project}
      onclick={() => chosen && askToEmpty(chosen)}
    >
      Empty
    </Button>
  </div>
  {#if failure}
    <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail} />
  {:else if !common}
    <div class="wait"><Skeleton rows={6} label="Looking for logs" /></div>
  {:else}
    <DataTable
      label="Log files"
      {rows}
      columns={COLUMNS}
      rowKey={(row) => row.path}
      bind:sortBy
      bind:ascending
      bind:selected
      empty="No log files were found in the usual places. Enter the path of one above."
      onopen={follow}
    >
      {#snippet cell(row, key)}
        {#if key === 'path'}
          <span title={row.path}>{row.path}</span>
          {#if row.project}<span class="note">{row.project}</span>
          {:else if !row.readable}<span class="note">
              {maySudo ? 'uses sudo' : 'not readable'}
            </span>{/if}
        {:else if key === 'size'}{row.size < 0 ? '' : formatBytes(row.size)}
        {:else}{row.changed ? formatAgo(row.changed) : ''}{/if}
      {/snippet}
    </DataTable>
  {/if}
</div>

{#if searching}
  {const row = $derived(searching)}
  <NameDialog
    title="Search {row.path} and its older versions"
    label="Words"
    confirmLabel="Search"
    onsubmit={(words) => {
      logs.older(server.id, row.path, words, asRoot(row));
      return Promise.resolve();
    }}
    onclose={() => (searching = undefined)}
  />
{/if}
{#if counting}
  <SummaryDialog
    {server}
    path={counting.path}
    root={asRoot(counting)}
    onclose={() => (counting = undefined)}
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
  form,
  .actions {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: end;
    gap: var(--s-2);
    padding: var(--s-2) var(--s-5);
  }
  form > :global(.field:first-child) {
    flex: 1 1 200px;
    max-width: 520px;
  }
  .check {
    display: flex;
    align-items: center;
    min-height: var(--hit);
  }
  .actions {
    border-top: var(--border);
    border-bottom: var(--border);
  }
  .actions > :global(.field:first-child) {
    flex: 1 1 140px;
    max-width: 320px;
    margin-right: auto;
  }
  .note {
    margin-left: var(--s-2);
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .wait {
    padding: var(--s-5);
  }
</style>
