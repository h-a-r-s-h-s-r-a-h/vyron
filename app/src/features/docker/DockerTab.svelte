<script lang="ts">
  import { untrack } from 'svelte';

  import { Button, ConfirmDialog, ErrorState, Select, Skeleton, Tabs } from '$lib/design';
  import type { Probe, Server } from '$lib/ipc';
  import { docker } from '$lib/stores/docker.svelte';
  import { preferences } from '$lib/stores/settings.svelte';

  import type { Question } from './ask';
  import ContainersView from './ContainersView.svelte';
  import ImagesView from './ImagesView.svelte';
  import NetworksView from './NetworksView.svelte';
  import StacksView from './StacksView.svelte';
  import UsageView from './UsageView.svelte';
  import VolumesView from './VolumesView.svelte';

  interface Props {
    server: Server;
    probe: Probe;
  }

  let { server, probe }: Props = $props();

  type View = 'containers' | 'stacks' | 'images' | 'volumes' | 'networks' | 'usage';

  /** Between two readings of the list. */
  const PAUSE_MS = 4000;

  let view = $state<View>('containers');
  let asking = $state.raw<Question>();
  const ask = (question: Question) => (asking = question);

  const list = $derived(docker.list(server.id));
  const error = $derived(docker.error(server.id));
  const place = $derived(docker.place(server.id));
  const maySudo = $derived(probe.uid !== 0 && server.sudo.kind !== 'none');
  const engine = $derived(place.podman ? 'Podman' : 'Docker');
  const both = $derived(probe.tools.includes('docker') && probe.tools.includes('podman'));

  // Reads again after the last answer has arrived, so that a slow server is not flooded.
  $effect(() => {
    const { id } = server;
    let timer: ReturnType<typeof setTimeout>;
    let over = false;
    const turn = async () => {
      // A refusal does not change by asking again.
      const refused = docker.error(id)?.code === 'permission_denied';
      if (!document.hidden && !refused) await docker.read(id);
      if (!over) timer = setTimeout(turn, PAUSE_MS);
    };
    void untrack(turn);
    return () => {
      over = true;
      clearTimeout(timer);
    };
  });
</script>

<div class="tab">
  <div class="top">
    <Tabs
      tabs={[
        { id: 'containers', label: 'Containers' },
        { id: 'stacks', label: 'Stacks' },
        { id: 'images', label: 'Images' },
        { id: 'volumes', label: 'Volumes' },
        { id: 'networks', label: 'Networks' },
        { id: 'usage', label: 'Disk use' },
      ]}
      active={view}
      label="Parts of {engine}"
      onselect={(id) => (view = id)}
    />
    {#if both}
      <Select
        label="Engine"
        hideLabel
        value={place.podman ? 'podman' : 'docker'}
        options={[
          { value: 'docker', label: 'Docker' },
          { value: 'podman', label: 'Podman' },
        ]}
        onchange={(value) => docker.choose(server.id, { podman: value === 'podman' })}
      />
    {/if}
    {#if place.root}
      <Button
        title="Commands of this tab run with sudo"
        onclick={() => docker.choose(server.id, { root: false })}
      >
        Stop using sudo
      </Button>
    {:else if place.podman && maySudo && !error}
      <Button
        title="Containers that belong to root are separate from yours"
        onclick={() => docker.choose(server.id, { root: true })}
      >
        Show those of root
      </Button>
    {/if}
  </div>
  <div class="body">
    {#if error && (!list || error.code === 'permission_denied')}
      <ErrorState message={error.message} hint={error.hint} detail={error.detail}>
        {#snippet action()}
          {#if error.code === 'permission_denied' && maySudo && !place.root}
            <Button variant="primary" onclick={() => docker.choose(server.id, { root: true })}>
              Use sudo for {engine}
            </Button>
          {/if}
          <Button onclick={() => docker.read(server.id)}>Try again</Button>
        {/snippet}
      </ErrorState>
    {:else if !list}
      <div class="wait"><Skeleton rows={8} label="Reading containers" /></div>
    {:else}
      {#key `${place.podman} ${place.root}`}
        {#if view === 'containers'}
          <ContainersView {server} containers={list.containers} {ask} />
        {:else if view === 'stacks'}
          <StacksView {server} {probe} stacks={list.stacks} containers={list.containers} {ask} />
        {:else if view === 'images'}
          <ImagesView {server} containers={list.containers} {ask} />
        {:else if view === 'volumes'}
          <VolumesView {server} containers={list.containers} {ask} />
        {:else if view === 'networks'}
          <NetworksView {server} containers={list.containers} {ask} />
        {:else}
          <UsageView {server} {ask} />
        {/if}
      {/key}
    {/if}
  </div>
</div>

<ConfirmDialog
  open={asking !== undefined}
  title={asking?.title ?? ''}
  message={asking?.message ?? ''}
  confirmLabel={asking?.confirmLabel ?? ''}
  destructive={asking?.destructive ?? false}
  {...asking?.option ? { option: asking.option } : {}}
  {...asking?.name && preferences.typedConfirmation(server) !== undefined
    ? { requireText: asking.name }
    : {}}
  onconfirm={(option) => {
    const { run } = asking ?? {};
    asking = undefined;
    run?.(option);
  }}
  oncancel={() => (asking = undefined)}
/>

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
  .top > :global(*) {
    flex: none;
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
  /* The row of actions that every view starts with. */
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
</style>
