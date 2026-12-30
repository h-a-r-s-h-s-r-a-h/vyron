<script lang="ts">
  import Ban from '@lucide/svelte/icons/ban';
  import Check from '@lucide/svelte/icons/check';
  import Circle from '@lucide/svelte/icons/circle';
  import LoaderCircle from '@lucide/svelte/icons/loader-circle';
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
  import X from '@lucide/svelte/icons/x';

  import { formatDuration } from '$lib/format';
  import type { ProjectRun, ProjectRunState } from '$lib/ipc';

  interface Props {
    run: ProjectRun;
    /** Position of the step whose output is shown. */
    selected?: number;
    onselect?: (index: number) => void;
  }

  let { run, selected, onselect }: Props = $props();

  const STATES: Record<ProjectRunState, { icon: typeof Check; label: string }> = {
    waiting: { icon: Circle, label: 'not run' },
    running: { icon: LoaderCircle, label: 'running' },
    done: { icon: Check, label: 'done' },
    warned: { icon: TriangleAlert, label: 'failed, which is allowed' },
    failed: { icon: X, label: 'failed' },
    cancelled: { icon: Ban, label: 'cancelled' },
  };
</script>

<ol aria-label="Steps of {run.title}">
  {#each run.steps as step, index (index)}
    {const { icon: Icon, label } = $derived(STATES[step.state])}
    <li class={[step.state, { selected: selected === index }]}>
      <button
        type="button"
        disabled={!onselect}
        aria-pressed={onselect ? selected === index : undefined}
        title={step.message ?? undefined}
        onclick={() => onselect?.(index)}
      >
        <span class="icon"><Icon size={14} /></span>
        <span class="name">{step.name}</span>
        <span class="visually-hidden">{label}</span>
        {#if step.state !== 'waiting' && step.state !== 'running'}
          <span class="time">{formatDuration(step.millis / 1000)}</span>
        {/if}
      </button>
    </li>
  {/each}
</ol>

<style>
  ol {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-1) 0;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    min-width: 0;
  }
  /* A line joins each step with the next, filled as far as the run has come. */
  li:not(:last-child)::after {
    width: var(--s-4);
    height: 2px;
    background: var(--line-strong);
    content: '';
  }
  li.done:not(:last-child)::after,
  li.warned:not(:last-child)::after {
    background: var(--ok);
  }
  button {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    height: 28px;
    min-width: 0;
    padding: 0 var(--s-2);
    border: 1px solid transparent;
    border-radius: var(--r-1);
    background: none;
    color: var(--text-1);
    font-size: var(--fs-12);
  }
  button:not(:disabled):hover {
    background: var(--bg-3);
  }
  .selected button {
    border-color: var(--accent-hover);
    background: var(--accent-soft);
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .time {
    color: var(--text-2);
    white-space: nowrap;
  }
  .icon {
    display: flex;
    color: var(--text-2);
  }
  .done .icon {
    color: var(--ok);
  }
  .warned .icon {
    color: var(--warn);
  }
  .failed .icon,
  .cancelled .icon {
    color: var(--danger);
  }
  .failed .name {
    color: var(--danger);
  }
  .running .icon {
    color: var(--info);
    animation: turn 1s linear infinite;
  }
  .running .name {
    color: var(--text-0);
  }
  .waiting button {
    color: var(--text-2);
  }
  @keyframes turn {
    to {
      transform: rotate(1turn);
    }
  }
</style>
