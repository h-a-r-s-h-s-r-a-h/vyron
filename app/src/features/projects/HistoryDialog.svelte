<script lang="ts">
  import { untrack } from 'svelte';

  import { plainText } from '$lib/ansi';
  import { Button, Dialog, EmptyState, ErrorState, Skeleton, toasts } from '$lib/design';
  import { formatDuration, formatTime } from '$lib/format';
  import {
    type IpcError,
    type Project,
    type ProjectHistory,
    type ProjectRun,
    serverCall,
    toIpcError,
  } from '$lib/ipc';
  import { projects, shortCommit } from '$lib/stores/projects.svelte';
  import { report, servers } from '$lib/stores/servers.svelte';

  import RunSteps from './RunSteps.svelte';

  interface Props {
    project: Project;
  }

  let props: Props = $props();
  const project = untrack(() => props.project);

  let history = $state.raw<ProjectHistory>();
  let failure = $state<IpcError>();
  let chosen = $state.raw<ProjectRun>();
  let output = $state.raw<string[] | null>();
  let step = $state(0);

  const LABELS = {
    waiting: '',
    running: 'Running',
    done: 'Done',
    warned: 'Done',
    failed: 'Failed',
    cancelled: 'Cancelled',
  };

  const call = <T,>(request: { do: string; id?: number }) =>
    serverCall<T>(project.server, 'projects', { project: project.id, ...request });

  async function load() {
    failure = undefined;
    try {
      history = await call<ProjectHistory>({ do: 'runs' });
      const [first] = history.runs;
      if (first) await choose(first);
    } catch (thrown) {
      failure = toIpcError(thrown);
    }
  }
  untrack(() => void load());

  async function choose(run: ProjectRun) {
    chosen = run;
    output = undefined;
    const failed = run.steps.findIndex((entry) => ['failed', 'cancelled'].includes(entry.state));
    step = failed < 0 ? run.steps.length - 1 : failed;
    if (!run.has_output) {
      output = null;
      return;
    }
    try {
      const found = await call<string[] | null>({ do: 'run_output', id: run.id });
      if (chosen === run) output = found;
    } catch (thrown) {
      report(thrown);
    }
  }

  async function clear() {
    try {
      await call({ do: 'clear_runs' });
      toasts.ok('The saved output was deleted.');
      await load();
    } catch (thrown) {
      report(thrown);
    }
  }

  const close = () => (projects.history = undefined);
  const text = $derived(plainText(output?.[step] ?? ''));
  const message = $derived(chosen?.steps[step]?.message);
  const readOnly = $derived(servers.get(project.server)?.read_only ?? false);

  function goBack(run: ProjectRun) {
    if (!run.after) return;
    close();
    projects.rollingBack = { project, commit: run.after, run: run.id };
  }
</script>

<Dialog open title="History of {project.name}" onclose={close} width="xl">
  <div class="history">
    {#if failure}
      <ErrorState message={failure.message}>
        {#snippet action()}<Button onclick={load}>Try again</Button>{/snippet}
      </ErrorState>
    {:else if !history}
      <Skeleton />
    {:else if !chosen}
      <EmptyState message="Nothing has run yet." detail="Every deploy and command appears here." />
    {:else}
      <ul aria-label="Runs">
        {#each history.runs as run (run.id)}
          <li>
            <button type="button" aria-current={run === chosen} onclick={() => choose(run)}>
              <span class="title">{run.title}</span>
              <span class={['state', run.state]}>{LABELS[run.state]}</span>
              <span class="note">{formatTime(run.time)}</span>
              <span class="note end">{formatDuration(run.millis / 1000)}</span>
            </button>
          </li>
        {/each}
      </ul>
      <div class="run">
        <div class="facts">
          <p>
            {#if chosen.before && chosen.after && chosen.before !== chosen.after}
              From <code>{shortCommit(chosen.before)}</code> to
              <code>{shortCommit(chosen.after)}</code>,
            {:else if chosen.after}
              At <code>{shortCommit(chosen.after)}</code>,
            {/if}
            as {chosen.user || 'unknown'}
          </p>
          {#if chosen.after && chosen.state === 'done' && project.pipeline.length}
            <Button disabled={readOnly} onclick={() => chosen && goBack(chosen)}>
              Go back to this version
            </Button>
          {/if}
        </div>
        <RunSteps run={chosen} selected={step} onselect={(index) => (step = index)} />
        {#if message}<p class="message selectable">{message}</p>{/if}
        {#if output === null}
          <p class="note">The output of this run was deleted.</p>
        {:else if output}
          <pre class="selectable">{text || 'This step printed nothing.'}</pre>
        {/if}
      </div>
    {/if}
  </div>
  {#snippet footer()}
    <Button disabled={!history?.runs.some((run) => run.has_output)} onclick={clear}>
      Delete saved output
    </Button>
    <Button variant="primary" onclick={close}>Close</Button>
  {/snippet}
</Dialog>

<style>
  .history {
    display: grid;
    grid-template-columns: 240px minmax(0, 1fr);
    height: calc(100vh - 220px);
    margin: calc(-1 * var(--s-5));
  }
  .history > :global(:only-child) {
    grid-column: 1 / -1;
  }
  ul {
    margin: 0;
    padding: var(--s-2);
    overflow-y: auto;
    border-right: var(--border);
    list-style: none;
  }
  li button {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 0 var(--s-2);
    width: 100%;
    padding: var(--s-2) var(--s-3);
    border: 0;
    border-radius: var(--r-1);
    background: none;
    color: var(--text-0);
    text-align: left;
  }
  li button:hover {
    background: var(--bg-2);
  }
  li button[aria-current='true'] {
    background: var(--bg-3);
  }
  .title {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .note,
  .state {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .end {
    text-align: right;
  }
  .done,
  .warned {
    color: var(--ok);
  }
  .failed,
  .cancelled {
    color: var(--danger);
  }
  .run {
    display: flex;
    flex-direction: column;
    gap: var(--s-3);
    min-width: 0;
    min-height: 0;
    padding: var(--s-4) var(--s-5);
  }
  .facts {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-2);
    min-height: var(--hit);
    color: var(--text-1);
  }
  .message {
    color: var(--danger);
  }
  code {
    font-size: var(--fs-12);
  }
  pre {
    flex: 1;
    min-height: 0;
    margin: 0;
    padding: var(--s-3);
    overflow: auto;
    border-radius: var(--r-1);
    background: var(--bg-0);
    font-size: var(--fs-12);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  @media (max-width: 1023px) {
    .history {
      height: calc(100vh - 131px);
    }
  }
</style>
