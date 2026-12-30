<script lang="ts">
  import { untrack } from 'svelte';

  import { Button, ErrorState, Select, Skeleton, TextField, toasts } from '$lib/design';
  import { formatDuration } from '$lib/format';
  import { type HostInfo, type IpcError, type Runtime, serverCall, toIpcError } from '$lib/ipc';
  import { report } from '$lib/stores/servers.svelte';

  import type { PartProps } from './part';

  let { server, mayAct, ask }: PartProps = $props();

  let host = $state.raw<HostInfo>();
  let runtimes = $state.raw<Runtime[]>();
  let failure = $state<IpcError>();
  let name = $state('');
  let zone = $state('');

  async function read() {
    try {
      host = await serverCall<HostInfo>(server.id, 'host', { do: 'look' });
      ({ name, zone } = host);
      failure = undefined;
    } catch (thrown) {
      failure = toIpcError(thrown);
    }
  }
  $effect(() => {
    void untrack(async () => {
      await read();
      try {
        runtimes = await serverCall<Runtime[]>(server.id, 'host', { do: 'runtimes' });
      } catch (thrown) {
        report(thrown);
      }
    });
  });

  const change = (request: { do: string; [field: string]: string }, done: string) =>
    serverCall(server.id, 'host', request).then(() => {
      toasts.ok(done);
      return read();
    }, report);

  function askForName() {
    const next = name.trim();
    ask({
      title: `Call ${server.name} “${next}”?`,
      message: `The server now calls itself ${host?.name ?? ''}. Programs that remember the old name may need a restart. The name of it in VYRON stays.`,
      confirmLabel: 'Change the name',
      name: next,
      run: () => void change({ do: 'set_name', name: next }, `The server is called ${next}.`),
    });
  }
  function askForZone() {
    const next = zone;
    ask({
      title: `Set the time zone of ${server.name} to ${next}?`,
      message:
        'Cron jobs then run by the new time. Programs that are already running may need a restart to notice it.',
      confirmLabel: 'Change the time zone',
      name: next,
      run: () => void change({ do: 'set_zone', zone: next }, `The time zone is ${next}.`),
    });
  }
  const zones = $derived(
    host && !host.zones.includes(host.zone) ? [host.zone, ...host.zones] : (host?.zones ?? []),
  );
  const off = $derived(Math.abs(host?.ahead ?? 0));
</script>

{#if failure}
  <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail} />
{:else if !host}
  <Skeleton rows={6} label="Reading the settings" />
{:else}
  <section aria-label="Name and time">
    <h2>Name and time</h2>
    <form
      onsubmit={(event) => {
        event.preventDefault();
        askForName();
      }}
    >
      <div class="wide"><TextField label="Name of the server" mono bind:value={name} /></div>
      <Button type="submit" disabled={!mayAct || !name.trim() || name.trim() === host.name}>
        Change the name
      </Button>
    </form>
    <form
      onsubmit={(event) => {
        event.preventDefault();
        askForZone();
      }}
    >
      <Select
        label="Time zone"
        bind:value={zone}
        options={zones.map((value) => ({ value, label: value || 'Unknown' }))}
      />
      <Button type="submit" disabled={!mayAct || zone === host.zone}>Change the time zone</Button>
    </form>
    <div class="entry">
      <div class="text">
        <strong>Clock</strong>
        <span class={off > 5 ? 'warn' : 'quiet'}>
          {off <= 5
            ? 'The same time as on this computer.'
            : `${formatDuration(off)} ${host.ahead > 0 ? 'ahead of' : 'behind'} this computer. One of the two is wrong.`}
          {host.synchronized === true
            ? 'It is kept right over the network.'
            : host.synchronized === false
              ? 'It is not kept right over the network: switch on systemd-timesyncd or chrony.'
              : ''}
        </span>
        {#each host.source as line, index (index)}<span class="quiet">{line}</span>{/each}
      </div>
    </div>
  </section>
{/if}

<section aria-label="Installed tools">
  <h2>Installed tools</h2>
  {#if runtimes}
    <ul>
      {#each runtimes as tool, index (index)}
        <li class="entry tool">
          <strong>{tool.name}</strong>
          <span>{tool.version}</span>
          <span class="quiet selectable">{tool.path}</span>
        </li>
      {:else}
        <li class="entry quiet">None of those VYRON knows.</li>
      {/each}
    </ul>
    <p class="quiet">As a login of this user finds them.</p>
  {:else}
    <Skeleton rows={5} label="Looking for tools" />
  {/if}
</section>

<style>
  .tool strong {
    width: 112px;
  }
  .tool span {
    min-width: 0;
    overflow-wrap: anywhere;
  }
</style>
