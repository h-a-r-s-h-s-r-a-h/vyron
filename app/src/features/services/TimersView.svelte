<script lang="ts">
  import { untrack } from 'svelte';

  import {
    Button,
    DataTable,
    ErrorState,
    Skeleton,
    type TableColumn,
    TextField,
  } from '$lib/design';
  import { type IpcError, type Server, serverCall, type Timer, toIpcError } from '$lib/ipc';
  import { logs } from '$lib/stores/logs.svelte';

  import type { Ask } from '../workspace/ask';

  interface Props {
    server: Server;
    mayAct: boolean;
    ask: Ask;
    act: (action: 'start' | 'stop' | 'enable' | 'disable', names: string[]) => Promise<void>;
  }

  let { server, mayAct, ask, act }: Props = $props();

  let timers = $state.raw<Timer[]>();
  let failure = $state<IpcError>();
  let search = $state('');
  let sortBy = $state('id');
  let ascending = $state(true);
  let selected = $state<Set<string>>(new Set());

  async function read() {
    try {
      timers = await serverCall<Timer[]>(server.id, 'services', { do: 'timers' });
      failure = undefined;
    } catch (thrown) {
      failure = toIpcError(thrown);
    }
  }
  $effect(() => {
    void untrack(read);
  });

  const found = $derived(
    (timers ?? []).filter((timer) =>
      `${timer.id} ${timer.description}`.toLowerCase().includes(search.toLowerCase()),
    ),
  );
  const chosen = $derived((timers ?? []).find((timer) => selected.has(timer.id)));

  const COLUMNS: TableColumn<Timer>[] = [
    { key: 'id', label: 'Timer', width: 'minmax(0, 1.2fr)', sort: (t) => t.id },
    { key: 'when', label: 'When', width: 'minmax(0, 1.2fr)', sort: (t) => t.when },
    { key: 'next', label: 'Next', width: 'minmax(0, 1.1fr)', sort: (t) => t.next },
    { key: 'last', label: 'Last', width: 'minmax(0, 1.1fr)', sort: (t) => t.last, from: 900 },
  ];

  async function change(action: 'start' | 'stop' | 'enable' | 'disable', name: string) {
    await act(action, [name]);
    await read();
  }
</script>

<div class="actions">
  <TextField
    label="Filter"
    hideLabel
    type="search"
    placeholder="Filter timers"
    bind:value={search}
  />
  <Button
    disabled={!chosen}
    onclick={() => chosen && logs.journal(server.id, chosen.unit, { unit: chosen.unit })}
  >
    Log
  </Button>
  <Button
    disabled={!chosen || !mayAct}
    onclick={() => {
      const timer = chosen;
      if (timer)
        ask({
          title: `Run ${timer.unit} now on ${server.name}?`,
          message: 'It runs once, apart from its schedule.',
          confirmLabel: 'Run now',
          run: () => void change('start', timer.unit),
        });
    }}
  >
    Run now
  </Button>
  <Button
    disabled={!chosen || !mayAct}
    onclick={() => chosen && change(chosen.active ? 'stop' : 'start', chosen.id)}
  >
    {chosen && !chosen.active ? 'Switch on' : 'Switch off'}
  </Button>
</div>
{#if failure}
  <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail} />
{:else if !timers}
  <div class="wait"><Skeleton rows={6} label="Reading timers" /></div>
{:else}
  <DataTable
    label="Timers"
    rows={found}
    columns={COLUMNS}
    rowKey={(timer) => timer.id}
    bind:sortBy
    bind:ascending
    bind:selected
    empty="No timer matches."
  >
    {#snippet cell(timer, key)}
      {#if key === 'id'}
        <span title={timer.description}>{timer.id.replace(/\.timer$/, '')}</span>
      {:else if key === 'when'}{timer.when}
      {:else if key === 'next'}{timer.active ? timer.next : 'switched off'}
      {:else}{timer.last || 'never'}{/if}
    {/snippet}
  </DataTable>
{/if}

<style>
  .wait {
    padding: var(--s-5);
  }
</style>
