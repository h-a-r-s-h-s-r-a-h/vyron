<script lang="ts">
  import { untrack } from 'svelte';

  import {
    Button,
    ConfirmDialog,
    Dialog,
    ErrorState,
    Select,
    Skeleton,
    TextField,
    toasts,
  } from '$lib/design';
  import { formatBytes, formatDuration } from '$lib/format';
  import {
    type IpcError,
    type Process,
    type ProcessDetail,
    type Server,
    serverCall,
    toIpcError,
  } from '$lib/ipc';
  import { formatPercent } from '$lib/metrics';
  import { report } from '$lib/stores/servers.svelte';
  import { preferences } from '$lib/stores/settings.svelte';

  interface Props {
    server: Server;
    process: Process;
    needsRoot: boolean;
    maySudo: boolean;
    onclose: () => void;
    onchange: () => void;
  }

  let props: Props = $props();
  // Kept, because the list behind the dialog is read again all the time.
  const { server, process, needsRoot, maySudo } = untrack(() => ({ ...props }));

  const STATES: Record<string, string> = {
    R: 'Running',
    S: 'Sleeping',
    I: 'Idle',
    D: 'Waiting for a disk',
    Z: 'Zombie: ended, but its parent has not noticed',
    T: 'Stopped',
    t: 'Stopped by a debugger',
  };
  const SIGNALS = [
    { value: 'term', label: 'TERM: end' },
    { value: 'kill', label: 'KILL: end at once' },
    { value: 'hup', label: 'HUP: often reads its settings again' },
    { value: 'int', label: 'INT: like Ctrl-C' },
    { value: 'quit', label: 'QUIT: end and write a core file' },
    { value: 'usr1', label: 'USR1: depends on the program' },
    { value: 'usr2', label: 'USR2: depends on the program' },
    { value: 'stop', label: 'STOP: pause' },
    { value: 'cont', label: 'CONT: go on after a pause' },
  ];

  let detail = $state.raw<ProcessDetail>();
  let failure = $state<IpcError>();
  let signal = $state('term');
  let nice = $state(String(process.nice));
  let confirming = $state(false);

  async function load(root: boolean) {
    try {
      detail = await serverCall<ProcessDetail>(server.id, 'processes', {
        do: 'detail',
        pid: process.pid,
        root,
      });
      failure = undefined;
    } catch (thrown) {
      failure = toIpcError(thrown);
    }
  }
  untrack(() => void load(false));

  const locked = server.read_only || process.own || (needsRoot && !maySudo);
  const why = server.read_only
    ? 'This server is read-only.'
    : process.own
      ? 'This program carries the connection of VYRON.'
      : needsRoot && !maySudo
        ? 'It belongs to another user, and sudo is switched off for this server.'
        : needsRoot
          ? 'It belongs to another user, so changes use sudo.'
          : '';

  async function change(request: { do: string; [field: string]: unknown }, message: string) {
    try {
      await serverCall(server.id, 'processes', {
        pid: process.pid,
        start: process.start,
        root: needsRoot,
        ...request,
      });
      toasts.ok(message);
      props.onchange();
      return true;
    } catch (thrown) {
      report(thrown);
      return false;
    }
  }

  async function send() {
    confirming = false;
    const name = signal.toUpperCase();
    if (await change({ do: 'signal', signal }, `${name} was sent to ${process.name}.`))
      props.onclose();
  }

  const facts = $derived(
    [
      ['State', STATES[process.state] ?? process.state],
      ['User', process.user],
      ['Parent', String(process.parent)],
      ['CPU', formatPercent(process.cpu)],
      ['Memory', `${formatBytes(process.memory)} (${formatPercent(process.memory_percent)})`],
      ['Running for', formatDuration(process.age)],
      ['Threads', String(process.threads)],
      ['Service', detail?.service],
      ['Folder', detail?.folder],
      ['Program', detail?.program],
      [
        'Open files',
        detail?.open_files == null
          ? undefined
          : `${detail.open_files} of ${detail.max_open_files ?? '?'}`,
      ],
    ].filter((entry): entry is [string, string] => Boolean(entry[1])),
  );
</script>

<Dialog open title="{process.name} ({process.pid})" onclose={props.onclose} width="lg">
  <div class="detail">
    <pre class="selectable">{process.command}</pre>
    <dl>
      {#each facts as [name, value] (name)}
        <div>
          <dt>{name}</dt>
          <dd class="selectable">{value}</dd>
        </div>
      {/each}
    </dl>
    {#if failure}
      <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail} />
    {:else if !detail}
      <Skeleton rows={2} />
    {:else}
      {#if needsRoot && maySudo && detail.open_files === null}
        <div><Button onclick={() => load(true)}>Show more with sudo</Button></div>
      {/if}
      {#if detail.limits.length}
        <details>
          <summary>Limits</summary>
          <pre class="selectable">{detail.limits.join('\n')}</pre>
        </details>
      {/if}
      {#if detail.environment.length}
        <details>
          <summary>Environment variables ({detail.environment.length}), names only</summary>
          <pre class="selectable">{detail.environment.join('\n')}</pre>
        </details>
      {/if}
    {/if}
    {#if why}<p class="note">{why}</p>{/if}
    <div class="actions">
      <Select label="Signal" bind:value={signal} options={SIGNALS} disabled={locked} />
      <Button variant="danger" disabled={locked} onclick={() => (confirming = true)}>Send</Button>
      <TextField
        label="Priority: -20 is first, 19 is last"
        type="number"
        min={-20}
        max={19}
        bind:value={nice}
        disabled={locked}
      />
      <Button
        disabled={locked || nice === String(process.nice)}
        onclick={() => change({ do: 'renice', nice: Number(nice) }, 'The priority was changed.')}
      >
        Change
      </Button>
    </div>
  </div>
  {#snippet footer()}<Button variant="primary" onclick={props.onclose}>Close</Button>{/snippet}
</Dialog>

<ConfirmDialog
  open={confirming}
  destructive
  title="Send {signal.toUpperCase()} to {process.name} ({process.pid}) on {server.name}?"
  message={process.command}
  confirmLabel="Send"
  {...preferences.typedConfirmation(server) === undefined ? {} : { requireText: process.name }}
  onconfirm={send}
  oncancel={() => (confirming = false)}
/>

<style>
  .detail {
    display: grid;
    gap: var(--s-4);
  }
  pre {
    max-height: 160px;
    margin: 0;
    padding: var(--s-3);
    overflow: auto;
    border-radius: var(--r-1);
    background: var(--bg-0);
    font-size: var(--fs-12);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  dl {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
    gap: var(--s-3);
    margin: 0;
  }
  dt,
  .note {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  summary {
    min-height: var(--hit);
    color: var(--text-1);
    line-height: var(--hit);
  }
  .actions {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr) auto;
    align-items: end;
    gap: var(--s-2);
  }
  @media (max-width: 700px) {
    .actions {
      grid-template-columns: minmax(0, 1fr) auto;
    }
  }
</style>
