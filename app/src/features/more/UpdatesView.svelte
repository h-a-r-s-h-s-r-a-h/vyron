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
  import { formatAgo } from '$lib/format';
  import {
    type IpcError,
    type PackageUpdate,
    serverCall,
    toIpcError,
    type Updates,
  } from '$lib/ipc';
  import { layout } from '$lib/stores/layout.svelte';
  import { metrics } from '$lib/stores/metrics.svelte';
  import { report } from '$lib/stores/servers.svelte';
  import { terminals } from '$lib/stores/terminals.svelte';

  import type { PartProps } from './part';

  let { server, isRoot, mayAct, ask }: PartProps = $props();

  let updates = $state.raw<Updates>();
  let failure = $state<IpcError>();
  let busy = $state(false);
  let sortBy = $state('security');
  let ascending = $state(true);
  let selected = $state<Set<string>>(new Set());

  async function read(root = false) {
    try {
      updates = await serverCall<Updates>(server.id, 'packages', { do: 'list', root });
      failure = undefined;
    } catch (thrown) {
      failure = toIpcError(thrown);
    }
  }
  $effect(() => {
    void untrack(read);
  });

  async function refresh() {
    busy = true;
    try {
      await serverCall(server.id, 'packages', { do: 'refresh' });
      // Which services need a restart is only known to root, and sudo was just allowed.
      await read(!isRoot);
      void metrics.loadFacts(server.id);
      toasts.ok('Asked the sources for new versions.');
    } catch (thrown) {
      report(thrown);
    } finally {
      busy = false;
    }
  }

  const security = $derived((updates?.packages ?? []).filter((update) => update.security).length);
  const COLUMNS = $derived.by((): TableColumn<PackageUpdate>[] => [
    { key: 'name', label: 'Package', width: 'minmax(0, 1fr)', sort: (p) => p.name },
    ...(updates?.knows_security
      ? [
          {
            key: 'security',
            label: 'Kind',
            width: '88px',
            sort: (p: PackageUpdate) => `${p.security ? 0 : 1}${p.name}`,
          },
        ]
      : []),
    { key: 'from', label: 'Now', width: 'minmax(0, 1fr)', sort: (p) => p.from, from: 700 },
    { key: 'to', label: 'New', width: 'minmax(0, 1fr)', sort: (p) => p.to },
  ]);
  const summary = $derived.by(() => {
    const count = updates?.packages.length ?? 0;
    if (!count) return 'Everything is up to date';
    const words = count === 1 ? '1 update' : `${count} updates`;
    return security ? `${words}, ${security} for security` : words;
  });
</script>

{#if failure}
  <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail}>
    {#snippet action()}<Button onclick={() => read()}>Try again</Button>{/snippet}
  </ErrorState>
{:else if !updates}
  <Skeleton rows={6} label="Looking for updates" />
{:else if !updates.manager}
  <EmptyState
    message="VYRON does not know how this server installs programs."
    detail="It knows apt, dnf and apk."
  />
{:else}
  {const found = $derived(updates)}
  <div class="bar">
    <div>
      <h2>{summary}</h2>
      <span class="quiet">
        {found.read ? `Sources asked ${formatAgo(found.read)}.` : ''}
        {found.automatic === null
          ? ''
          : found.automatic
            ? 'The server installs updates by itself.'
            : 'The server does not install updates by itself.'}
      </span>
    </div>
    <div class="buttons">
      <Button disabled={!mayAct} loading={busy} onclick={refresh}>Look for new ones</Button>
      <Button
        variant="primary"
        disabled={!mayAct || !found.packages.length}
        onclick={() =>
          ask({
            title: `Install ${found.packages.length} updates on ${server.name}?`,
            message: `A terminal opens and runs: ${found.command}\n\nYou watch it there and answer its questions. Services may restart.`,
            confirmLabel: 'Open the terminal',
            run: () =>
              void terminals.open(
                server.id,
                { kind: 'terminal', run: found.command },
                { name: `Updates of ${server.name}` },
              ),
          })}
      >
        Install
      </Button>
    </div>
  </div>
  {#if found.reboot}
    <p class="warn">
      The server has to be restarted to finish earlier updates.
      <Button onclick={() => (layout.more = 'power')}>Go to Power</Button>
    </p>
  {/if}
  {#if found.restarts.length}
    <p class="warn">
      Still running old versions: {found.restarts.join(', ')}. Restart them under Services.
    </p>
  {/if}
  {#if found.packages.length}
    <div class="table">
      <DataTable
        label="Updates"
        rows={found.packages}
        columns={COLUMNS}
        rowKey={(update) => update.name}
        bind:sortBy
        bind:ascending
        bind:selected
        empty="No updates."
      >
        {#snippet cell(update, key)}
          {#if key === 'name'}{update.name}
          {:else if key === 'security'}
            {#if update.security}<span class="warn">Security</span>{/if}
          {:else if key === 'from'}{update.from}
          {:else}{update.to}{/if}
        {/snippet}
      </DataTable>
    </div>
  {/if}
{/if}

<style>
  .table {
    height: max(240px, calc(100% - 100px));
    margin: 0 calc(-1 * var(--s-5));
  }
</style>
