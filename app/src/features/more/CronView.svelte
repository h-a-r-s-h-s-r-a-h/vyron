<script lang="ts">
  import { untrack } from 'svelte';

  import {
    Button,
    Dialog,
    EmptyState,
    ErrorState,
    Menu,
    type MenuItem,
    Skeleton,
    Tabs,
    TextArea,
    toasts,
  } from '$lib/design';
  import { type CronJob, type Crontab, type IpcError, serverCall, toIpcError } from '$lib/ipc';
  import { files } from '$lib/stores/files.svelte';
  import { layout } from '$lib/stores/layout.svelte';
  import { runs } from '$lib/stores/runs.svelte';

  import CronDialog from './CronDialog.svelte';
  import type { PartProps } from './part';

  let { server, probe, isRoot, mayAct, ask }: PartProps = $props();

  let whose = $state<'user' | 'root'>('user');
  let list = $state.raw<Crontab>();
  let failure = $state<IpcError>();
  let editing = $state.raw<{ job: CronJob | undefined }>();
  let menuFor = $state.raw<{ at: { x: number; y: number }; job: CronJob }>();
  let raw = $state<string>();
  let rawFailure = $state<IpcError>();

  const root = $derived(whose === 'root' && !isRoot);
  const may = $derived(root ? mayAct : !server.read_only);

  async function read() {
    const asked = root;
    try {
      const found = await serverCall<Crontab>(server.id, 'cron', { do: 'list', root: asked });
      if (asked !== root) return;
      list = found;
      failure = undefined;
    } catch (thrown) {
      if (asked === root) failure = toIpcError(thrown);
    }
  }
  $effect(() => {
    void root;
    untrack(() => {
      list = undefined;
      void read();
    });
  });

  /** Throws when it was not saved. */
  async function save(text: string) {
    await serverCall(server.id, 'cron', { do: 'save', root, text, before: list?.text ?? '' });
    toasts.ok('Cron uses the new list.');
    await read();
  }
  async function saveLines(change: (lines: string[]) => void) {
    const lines = list?.text ? list.text.split('\n') : [];
    change(lines);
    await save(lines.join('\n'));
  }
  const lineOf = (schedule: string, command: string, enabled = true) =>
    `${enabled ? '' : '#'}${schedule} ${command}`;

  async function quickly(change: (lines: string[]) => void) {
    try {
      await saveLines(change);
    } catch (thrown) {
      failure = toIpcError(thrown);
    }
  }
  const toggle = (job: CronJob) =>
    quickly((lines) => (lines[job.line] = lineOf(job.schedule, job.command, !job.enabled)));

  async function runNow(job: CronJob) {
    await runs.start(server.id, job.command, {
      kind: 'cron_job',
      root,
      text: list?.text ?? '',
      line: job.line,
    });
    layout.openDock('output');
  }

  const actions = (job: CronJob): MenuItem[] => [
    { label: 'Run now', disabled: !may, run: () => void runNow(job) },
    { label: 'Change', disabled: !may, run: () => (editing = { job }) },
    {
      label: 'Delete',
      danger: true,
      separator: true,
      disabled: !may,
      run: () =>
        ask({
          title: `Delete this job of ${root ? 'root' : probe.user} on ${server.name}?`,
          message: `${job.command}\n\nTo stop it for a while, switch it off instead.`,
          confirmLabel: 'Delete',
          destructive: true,
          run: () => void quickly((lines) => lines.splice(job.line, 1)),
        }),
    },
  ];
</script>

{#snippet about(job: CronJob)}
  <div class="text">
    <code>{job.command}</code>
    <span class="quiet">
      {job.words}{job.user ? `, as ${job.user}` : ''}{job.enabled && job.next[0]
        ? `. Next: ${job.next[0]}`
        : ''}
    </span>
  </div>
{/snippet}

{#if !isRoot}
  <div class="whose">
    <Tabs
      tabs={[
        { id: 'user' as const, label: probe.user },
        { id: 'root' as const, label: 'root, with sudo' },
      ]}
      active={whose}
      label="Whose jobs"
      onselect={(id) => (whose = id)}
    />
  </div>
{/if}
{#if failure}
  <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail}>
    {#snippet action()}<Button onclick={read}>Read again</Button>{/snippet}
  </ErrorState>
{:else if !list}
  <Skeleton rows={5} label="Reading cron jobs" />
{:else}
  <div class="bar">
    <span class="quiet">Clock of the server: {list.now} {list.zone}</span>
    <div class="buttons">
      <Button onclick={() => (raw = list?.text ?? '')}>Edit as text</Button>
      <Button variant="primary" disabled={!may} onclick={() => (editing = { job: undefined })}>
        New job
      </Button>
    </div>
  </div>
  <ul>
    {#each list.jobs as job (job.line)}
      <li class={['entry', { off: !job.enabled }]}>
        {@render about(job)}
        {#if !job.enabled}<span class="quiet">Off</span>{/if}
        <div class="buttons">
          <Button
            disabled={!may}
            aria-label="{job.enabled ? 'Switch off' : 'Switch on'} {job.command}"
            onclick={() => toggle(job)}
          >
            {job.enabled ? 'Switch off' : 'Switch on'}
          </Button>
          <Button
            aria-haspopup="menu"
            aria-label="More for {job.command}"
            onclick={(event: MouseEvent) => {
              const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
              menuFor = { at: { x: box.left, y: box.bottom + 4 }, job };
            }}
          >
            More
          </Button>
        </div>
      </li>
    {:else}
      <li>
        <EmptyState message="No jobs yet." detail="Cron runs commands at the times you choose." />
      </li>
    {/each}
  </ul>
  {#each list.files as file (file.path)}
    <div class="bar">
      <h2>{file.path}</h2>
      <Button aria-label="Edit {file.path}" onclick={() => files.editSystem(server.id, file.path)}>
        Edit
      </Button>
    </div>
    <ul>
      {#each file.jobs as job (job.line)}<li class="entry">{@render about(job)}</li>{/each}
    </ul>
  {/each}
{/if}

<Menu
  at={menuFor?.at}
  label="Actions for the job"
  items={menuFor ? actions(menuFor.job) : []}
  onclose={() => (menuFor = undefined)}
/>
{#if editing && list}
  {const { job } = $derived(editing)}
  <CronDialog
    {server}
    {job}
    now={list.now}
    onsave={(schedule, command) =>
      saveLines((lines) => {
        if (job) lines[job.line] = lineOf(schedule, command, job.enabled);
        else lines.push(lineOf(schedule, command));
      })}
    onclose={() => (editing = undefined)}
  />
{/if}
{#if raw !== undefined}
  <Dialog
    open
    title="Jobs of {root ? 'root' : probe.user} on {server.name}"
    onclose={() => (raw = rawFailure = undefined)}
    width="lg"
  >
    <TextArea
      label="Crontab"
      mono
      rows={14}
      readonly={!may}
      bind:value={() => raw ?? '', (text) => (raw = text)}
      hint="Minute, hour, day, month, day of the week, command. Each line is checked before anything is saved."
    />
    {#if rawFailure}
      <p class="bad" role="alert">{rawFailure.message} {rawFailure.hint ?? ''}</p>
    {/if}
    {#snippet footer()}
      <Button onclick={() => (raw = rawFailure = undefined)}>Cancel</Button>
      <Button
        variant="primary"
        disabled={!may}
        onclick={async () => {
          try {
            await save(raw ?? '');
            raw = rawFailure = undefined;
          } catch (thrown) {
            rawFailure = toIpcError(thrown);
          }
        }}
      >
        Save
      </Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .whose {
    height: 40px;
    margin: calc(-1 * var(--s-2)) 0 var(--s-3) calc(-1 * var(--s-3));
  }
  .off code {
    color: var(--text-2);
  }
  .bad {
    margin-top: var(--s-3);
    color: var(--danger);
  }
</style>
