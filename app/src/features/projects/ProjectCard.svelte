<script lang="ts">
  import { untrack } from 'svelte';

  import Ellipsis from '@lucide/svelte/icons/ellipsis';

  import { Badge, Button, IconButton, Menu } from '$lib/design';
  import { formatAgo, formatDuration } from '$lib/format';
  import { type EnvComparison, type GitStatus, type Project, serverCall } from '$lib/ipc';
  import { files } from '$lib/stores/files.svelte';
  import { layout } from '$lib/stores/layout.svelte';
  import { logs } from '$lib/stores/logs.svelte';
  import { placeOf, projects, shortCommit } from '$lib/stores/projects.svelte';
  import { report, servers } from '$lib/stores/servers.svelte';
  import { terminals } from '$lib/stores/terminals.svelte';

  import { iconOf } from './icons';
  import RunSteps from './RunSteps.svelte';

  interface Props {
    project: Project;
    readOnly: boolean;
  }

  let { project, readOnly }: Props = $props();

  const last = $derived(projects.last(project));
  const running = $derived(projects.running(project));
  let status = $state.raw<GitStatus | null>(null);
  let env = $state.raw<EnvComparison>();

  // Looks again when a run is over or the project was changed.
  $effect(() => {
    void last?.id;
    const { server, path, id, env_files } = project;
    let stopped = false;
    untrack(() => {
      // Neither is needed to use the project, so a failure is not shown.
      serverCall<GitStatus | null>(server, 'git', { do: 'status', path }).then(
        (found) => !stopped && (status = found),
        () => !stopped && (status = null),
      );
      if (env_files.length)
        serverCall<EnvComparison>(server, 'projects', { do: 'check_env', project: id }).then(
          (found) => !stopped && (env = found),
          () => !stopped && (env = undefined),
        );
    });
    return () => (stopped = true);
  });

  const LABELS = {
    waiting: '',
    running: 'is running',
    done: 'finished',
    warned: 'finished',
    failed: 'failed',
    cancelled: 'was cancelled',
  };

  let menuAt = $state<{ x: number; y: number }>();
  function openMenu(event: MouseEvent) {
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
    menuAt = { x: box.left, y: box.bottom + 4 };
  }

  function openFolder() {
    layout.openServer(project.server, 'files');
    void files.pane(project.server).open(project.path);
  }

  async function askRollBack() {
    try {
      const { rollback } = await serverCall<{ rollback: string | null }>(
        project.server,
        'projects',
        { do: 'runs', project: project.id },
      );
      if (rollback) projects.rollingBack = { project, commit: rollback };
      else projects.history = project;
    } catch (thrown) {
      report(thrown);
    }
  }

  const items = $derived([
    { label: 'History', run: () => (projects.history = project) },
    { label: 'Roll back', disabled: readOnly || !!running, run: () => void askRollBack() },
    { label: 'Open the folder', separator: true, run: openFolder },
    {
      label: 'Open a terminal',
      disabled: readOnly,
      run: () => void terminals.open(project.server, { kind: 'terminal', folder: project.path }),
    },
    ...project.env_files.slice(1).map((file) => ({
      label: `Edit ${file}`,
      run: () => void projects.editEnv(project, file),
    })),
    ...project.logs.map((file) => ({
      label: `Follow ${file}`,
      run: () => logs.file(project.server, [placeOf(project, file)], `${project.name}: ${file}`),
    })),
    { label: 'Edit project', separator: true, run: () => projects.edit(project) },
    {
      label: 'Remove project',
      danger: true,
      run: () => (projects.deleting = project),
    },
  ]);
</script>

<article aria-label={project.name}>
  <header>
    <div class="title">
      <h2>{project.name}</h2>
      <button type="button" class="path" onclick={openFolder}>{project.path}</button>
    </div>
    {#if status}
      <span class="version">
        <Badge>{status.branch ?? 'no branch'}</Badge>
        {#if status.head}<code title={status.head.subject}>{status.head.short}</code>{/if}
        {#if status.behind}<Badge tone="info">{status.behind} to pull</Badge>{/if}
      </span>
    {/if}
    <div class="main">
      {#if project.env_files[0]}
        <Button onclick={() => projects.editEnv(project)}>Edit {project.env_files[0]}</Button>
      {/if}
      {#if project.pipeline.length}
        <Button
          variant="primary"
          disabled={readOnly || !!running}
          onclick={() => projects.deploy(project)}
        >
          Deploy
        </Button>
      {/if}
      <IconButton label="More for {project.name}" aria-haspopup="menu" onclick={openMenu}>
        <Ellipsis size={16} />
      </IconButton>
    </div>
  </header>

  <div class="commands">
    {#each project.commands as command (command.id)}
      {const Icon = $derived(iconOf(command.icon))}
      <Button
        disabled={readOnly || (!!running && !command.follow)}
        onclick={() => projects.command(project, command)}
      >
        <span class="icon" data-color={command.color}><Icon size={14} /></span>
        {command.name}
      </Button>
    {/each}
  </div>

  {#if env?.missing.length}
    <p class="warning">
      {project.env_files[0]} lacks {env.missing.slice(0, 5).join(', ')}{env.missing.length > 5
        ? ` and ${env.missing.length - 5} more`
        : ''}, which the example has.
    </p>
  {/if}

  {#if last}
    <footer>
      <p class={['last', last.state]} role="status">
        <span class="what">{last.title} {LABELS[last.state]}</span>
        {#if last.state === 'running'}
          {#if running}<Button onclick={() => running.cancel()}>Cancel</Button>{/if}
        {:else}
          <span>{formatAgo(last.time)}, {formatDuration(last.millis / 1000)}</span>
          {#if last.after && last.kind !== 'command'}
            <span>at <code>{shortCommit(last.after)}</code></span>
          {/if}
        {/if}
      </p>
      {#if last.steps.length > 1}<RunSteps run={last} />{/if}
    </footer>
  {/if}
</article>

<Menu
  at={menuAt}
  {items}
  label="More for {project.name} on {servers.get(project.server)?.name ?? ''}"
  onclose={() => (menuAt = undefined)}
/>

<style>
  article {
    display: grid;
    gap: var(--s-4);
    min-width: 0;
    padding: var(--s-4) var(--s-5);
    border: var(--border);
    border-radius: var(--r-2);
    background: var(--bg-1);
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2) var(--s-4);
  }
  .title {
    flex: 1;
    min-width: 160px;
  }
  h2 {
    overflow: hidden;
    font-size: var(--fs-16);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .path {
    display: block;
    max-width: 100%;
    padding: 0;
    overflow: hidden;
    border: 0;
    background: none;
    color: var(--text-2);
    font-family: var(--font-mono);
    font-size: var(--fs-12);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .path:hover {
    color: var(--accent-text);
  }
  .version,
  .main,
  .commands,
  .last {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
  }
  code {
    font-size: var(--fs-12);
  }
  .icon {
    display: flex;
    color: var(--text-2);
  }
  .icon[data-color='violet'] {
    color: var(--brand-violet);
  }
  .icon[data-color='indigo'] {
    color: var(--accent-text);
  }
  .icon[data-color='blue'] {
    color: var(--ansi-blue);
  }
  .icon[data-color='sky'] {
    color: var(--brand-sky);
  }
  .warning {
    color: var(--warn);
    font-size: var(--fs-12);
    overflow-wrap: anywhere;
  }
  footer {
    display: grid;
    gap: var(--s-2);
    padding-top: var(--s-3);
    border-top: var(--border);
  }
  .last {
    min-height: 24px;
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .what {
    color: var(--text-1);
  }
  .failed .what {
    color: var(--danger);
  }
  .running .what {
    color: var(--info);
  }
  .done .what {
    color: var(--ok);
  }
</style>
