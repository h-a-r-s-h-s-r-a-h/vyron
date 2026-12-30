<script lang="ts">
  import {
    Button,
    Checkbox,
    Dialog,
    ErrorState,
    Select,
    Skeleton,
    Tabs,
    TextField,
    toasts,
  } from '$lib/design';
  import { containerState, portText, shortId, variables } from '$lib/docker';
  import { formatBytes, formatTime } from '$lib/format';
  import {
    type Container,
    type ContainerStats,
    type IpcError,
    type Server,
    toIpcError,
  } from '$lib/ipc';
  import { formatPercent } from '$lib/metrics';
  import { docker } from '$lib/stores/docker.svelte';

  interface Props {
    server: Server;
    container: Container;
    stats: ContainerStats | undefined;
    onclose: () => void;
  }

  let { server, container, stats, onclose }: Props = $props();

  type View = 'overview' | 'variables' | 'programs' | 'limits' | 'files' | 'all';
  interface Inspected {
    Config?: { Env?: string[]; Cmd?: string[]; Entrypoint?: string[] | string; User?: string };
  }
  interface Table {
    titles: string[];
    rows: string[][];
  }

  let view = $state<View>('overview');
  let inspected = $state.raw<Inspected>();
  let programs = $state.raw<Table>();
  let failure = $state<IpcError>();
  let shownValues = $state(false);
  let busy = $state(false);

  // svelte-ignore state_referenced_locally
  let policy = $state(container.restart_policy.replaceAll('-', '_'));
  // svelte-ignore state_referenced_locally
  let memory = $state(container.memory_limit ? String(container.memory_limit / 1024 ** 2) : '');
  // svelte-ignore state_referenced_locally
  let cpus = $state(container.cpu_limit ? String(container.cpu_limit) : '');
  let inside = $state('');
  let outside = $state('');

  const { id } = $derived(container);

  $effect(() => {
    failure = undefined;
    const fail = (thrown: unknown) => (failure = toIpcError(thrown));
    if (view === 'programs')
      docker
        .call<Table>(server.id, { do: 'top', id })
        .then((table) => (programs = table))
        .catch(fail);
    else
      docker
        .call<Inspected>(server.id, { do: 'inspect', kind: 'container', id })
        .then((value) => (inspected = value))
        .catch(fail);
  });

  const env = $derived(variables(inspected?.Config?.Env ?? []));
  const command = $derived(
    [inspected?.Config?.Entrypoint ?? [], inspected?.Config?.Cmd ?? []].flat().join(' '),
  );
  const time = (text: string) => {
    const seconds = Date.parse(text) / 1000;
    return seconds > 0 ? formatTime(seconds) : 'never';
  };

  async function saveLimits() {
    const number = (text: string) => (text.trim() ? Number(text) : 0);
    busy = true;
    const changed = await docker.change(server.id, {
      do: 'update',
      id,
      policy,
      memory: number(memory) ? Math.round(number(memory)) : null,
      cpus: number(cpus) ? Math.round(number(cpus) * 100) : null,
    });
    busy = false;
    if (changed) toasts.ok(`${container.name} has new limits.`);
  }

  async function copy(out: boolean) {
    busy = true;
    if (await docker.change(server.id, { do: 'copy', id, inside, outside, out }))
      toasts.ok(out ? `Copied to ${outside}.` : `Copied into ${container.name}.`);
    busy = false;
  }
</script>

<Dialog open title={container.name} width="lg" {onclose}>
  <div class="tabs">
    <Tabs
      tabs={[
        { id: 'overview', label: 'Overview' },
        { id: 'variables', label: 'Variables' },
        { id: 'programs', label: 'Programs' },
        { id: 'limits', label: 'Limits' },
        { id: 'files', label: 'Copy files' },
        { id: 'all', label: 'Everything' },
      ]}
      active={view}
      label="About {container.name}"
      onselect={(to) => (view = to)}
    />
  </div>
  <div class="view">
    {#if failure}
      <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail} />
    {:else if view === 'overview'}
      <dl class="selectable">
        <div>
          <dt>State</dt>
          <dd>{containerState(container)}</dd>
        </div>
        {#if stats}
          <div>
            <dt>CPU</dt>
            <dd>{formatPercent(stats.cpu)}</dd>
          </div>
          <div>
            <dt>Memory</dt>
            <dd>
              {formatBytes(stats.memory)}{stats.memory_limit
                ? ` of ${formatBytes(stats.memory_limit)} (${formatPercent((stats.memory / stats.memory_limit) * 100)})`
                : ''}
            </dd>
          </div>
          <div>
            <dt>Network in, out</dt>
            <dd>{formatBytes(stats.received)}, {formatBytes(stats.sent)}</dd>
          </div>
          <div>
            <dt>Read, written</dt>
            <dd>{formatBytes(stats.read)}, {formatBytes(stats.written)}</dd>
          </div>
          <div>
            <dt>Programs</dt>
            <dd>{stats.processes}</dd>
          </div>
        {/if}
        <div>
          <dt>Started</dt>
          <dd>{time(container.started)}</dd>
        </div>
        {#if container.state !== 'running'}
          <div>
            <dt>Ended</dt>
            <dd>{time(container.finished)}</dd>
          </div>
        {/if}
        <div>
          <dt>Restarts by itself</dt>
          <dd>{container.restarts}</dd>
        </div>
        <div>
          <dt>Restart policy</dt>
          <dd>{container.restart_policy}</dd>
        </div>
        <div>
          <dt>Id</dt>
          <dd><code>{shortId(container.id)}</code></dd>
        </div>
        {#if container.stack}
          <div>
            <dt>Stack, service</dt>
            <dd>{container.stack}, {container.service ?? ''}</dd>
          </div>
        {/if}
        <div class="wide">
          <dt>Image</dt>
          <dd><code>{container.image}</code></dd>
        </div>
        {#if command}<div class="wide">
            <dt>Command</dt>
            <dd><code>{command}</code></dd>
          </div>{/if}
        {#if container.error}<div class="wide">
            <dt>Error</dt>
            <dd>{container.error}</dd>
          </div>{/if}
        <div class="wide">
          <dt>Ports</dt>
          <dd>{container.ports.map(portText).join(', ') || 'None can be reached from outside.'}</dd>
        </div>
        <div class="wide">
          <dt>Networks</dt>
          <dd>{container.networks.join(', ') || 'None'}</dd>
        </div>
      </dl>
      {#if container.mounts.length}
        <h3>Volumes and folders</h3>
        <ul class="selectable">
          {#each container.mounts as mount (mount.target)}
            <li>
              <code>{mount.target}</code> is
              {mount.kind === 'volume' ? 'the volume' : 'the folder'}
              <code>{mount.kind === 'volume' ? mount.name : mount.source}</code>{mount.writable
                ? ''
                : ', read-only'}
            </li>
          {/each}
        </ul>
      {/if}
    {:else if view === 'variables'}
      {#if !inspected}
        <Skeleton label="Reading variables" />
      {:else if !env.length}
        <p>This container has no environment variables.</p>
      {:else}
        <Checkbox label="Show values. They may be secret." bind:checked={shownValues} />
        <table class="selectable">
          <tbody>
            {#each env as variable, index (index)}
              <tr>
                <th scope="row"><code>{variable.name}</code></th>
                <td><code>{shownValues ? variable.value : '••••••'}</code></td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    {:else if view === 'programs'}
      {#if !programs}
        <Skeleton label="Reading programs" />
      {:else}
        <table class="selectable">
          <thead>
            <tr>
              {#each programs.titles as title (title)}<th scope="col">{title}</th>{/each}
            </tr>
          </thead>
          <tbody>
            {#each programs.rows as row, index (index)}
              <tr>
                {#each row as text, column (column)}<td>{text}</td>{/each}
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    {:else if view === 'limits'}
      <form
        class="fields"
        onsubmit={(event) => {
          event.preventDefault();
          void saveLimits();
        }}
      >
        <Select
          label="Restart policy"
          bind:value={policy}
          options={[
            { value: 'no', label: 'Never restart' },
            { value: 'on_failure', label: 'Restart after a failure' },
            { value: 'unless_stopped', label: 'Restart unless it was stopped' },
            { value: 'always', label: 'Always restart' },
          ]}
        />
        <TextField label="Memory in MB" bind:value={memory} placeholder="No limit" />
        <TextField label="Processors" bind:value={cpus} placeholder="No limit" />
        <p class="note">
          This changes the container as it is now.
          {container.stack
            ? 'It belongs to a stack: write the same into the compose file, or it is lost with the next update.'
            : 'A limit can be changed, but not removed again without creating the container anew.'}
        </p>
        <Button type="submit" variant="primary" disabled={server.read_only} loading={busy}>
          Apply
        </Button>
      </form>
    {:else if view === 'files'}
      <form class="fields" onsubmit={(event) => event.preventDefault()}>
        <TextField
          label="Path in the container"
          mono
          bind:value={inside}
          placeholder="/app/config"
        />
        <TextField
          label="Path on {server.name}"
          mono
          bind:value={outside}
          placeholder="/home/deploy/config"
        />
        <p class="note">Files with the same name are replaced.</p>
        <div class="row">
          <Button
            disabled={server.read_only || !inside || !outside}
            loading={busy}
            onclick={() => copy(true)}
          >
            Copy out of the container
          </Button>
          <Button
            disabled={server.read_only || !inside || !outside}
            loading={busy}
            onclick={() => copy(false)}
          >
            Copy into the container
          </Button>
        </div>
      </form>
    {:else if !inspected}
      <Skeleton label="Reading everything" />
    {:else}
      <p class="note">This includes the values of all variables.</p>
      <pre class="selectable">{JSON.stringify(inspected, null, 2)}</pre>
    {/if}
  </div>
  {#snippet footer()}
    <Button onclick={() => docker.logs(server.id, container)}>Logs</Button>
    <Button variant="primary" onclick={onclose}>Close</Button>
  {/snippet}
</Dialog>

<style>
  .tabs {
    height: 36px;
    border-bottom: var(--border);
  }
  .view {
    min-height: 300px;
    padding-top: var(--s-4);
  }
  dl {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
    gap: var(--s-3) var(--s-4);
    margin: 0;
  }
  dl > div {
    min-width: 0;
  }
  .wide {
    grid-column: 1 / -1;
  }
  dt,
  .note,
  thead th {
    color: var(--text-2);
    font-size: var(--fs-12);
    font-weight: 400;
  }
  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  h3 {
    margin: var(--s-5) 0 var(--s-2);
    font-size: var(--fs-13);
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    padding: var(--s-1) 0;
    overflow-wrap: anywhere;
  }
  table {
    width: 100%;
    border-spacing: 0;
  }
  th,
  td {
    padding: var(--s-1) var(--s-3) var(--s-1) 0;
    font-weight: 400;
    text-align: left;
    vertical-align: top;
    overflow-wrap: anywhere;
  }
  pre {
    margin: 0;
    font-size: var(--fs-12);
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }
  .fields {
    display: grid;
    justify-items: start;
    gap: var(--s-4);
    max-width: 480px;
  }
  .fields > :global(.field) {
    width: 100%;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
  }
</style>
