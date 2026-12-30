<script lang="ts">
  import { untrack } from 'svelte';

  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import ChevronUp from '@lucide/svelte/icons/chevron-up';
  import X from '@lucide/svelte/icons/x';

  import { Button, Checkbox, Dialog, IconButton, Select, TextField } from '$lib/design';
  import {
    appCall,
    type IpcError,
    type Project,
    type ProjectHealth,
    type ProjectProposal,
    type ProjectStep,
    toIpcError,
  } from '$lib/ipc';
  import { layout } from '$lib/stores/layout.svelte';
  import { projects } from '$lib/stores/projects.svelte';
  import { servers } from '$lib/stores/servers.svelte';

  import CommandFields from './CommandFields.svelte';

  interface Props {
    /** What VYRON proposes; one entry when a saved project is edited. */
    proposals: ProjectProposal[];
  }

  let { proposals }: Props = $props();

  // A copy: closing the dialog changes nothing.
  const copy = (index: number) => structuredClone(proposals[index]?.project) as Project;
  let stack = $state('0');
  let project = $state(untrack(() => copy(0)));
  let envFiles = $state(untrack(() => project.env_files.join(', ')));
  let logFiles = $state(untrack(() => project.logs.join(', ')));
  const isNew = untrack(() => !project.id);

  const NO_HEALTH: ProjectHealth = {
    url: '',
    status: 200,
    text: '',
    wait_seconds: 0,
    timeout_seconds: 10,
    attempts: 5,
  };
  let health = $state(untrack(() => project.health ?? NO_HEALTH));
  const numbers = $state(
    untrack(() => ({
      status: String(health.status),
      wait_seconds: String(health.wait_seconds),
      timeout_seconds: String(health.timeout_seconds),
      attempts: String(health.attempts),
    })),
  );

  let opened = $state<string>();
  let busy = $state(false);
  let failure = $state<IpcError>();
  const close = () => (projects.editing = undefined);

  function choose(index: string) {
    // What the user already typed about the folder itself stays.
    const { name, path } = project;
    project = { ...copy(Number(index)), name, path };
    opened = undefined;
  }

  function addCommand() {
    const id = crypto.randomUUID();
    project.commands.push({
      id,
      name: '',
      script: '',
      icon: 'play',
      color: '',
      confirm: false,
      folder: '',
      timeout_seconds: 0,
      pull_first: false,
      follow: false,
    });
    project.restart ||= id;
    opened = id;
  }

  function move<T>(list: T[], index: number, by: number) {
    const [item] = list.splice(index, 1);
    if (item !== undefined) list.splice(index + by, 0, item);
  }

  function removeCommand(id: string) {
    project.commands = project.commands.filter((command) => command.id !== id);
    project.pipeline = project.pipeline.filter((step) => step.kind !== 'command' || step.id !== id);
    if (project.restart === id) project.restart = '';
  }

  const nameOf = (step: ProjectStep) =>
    step.kind === 'pull'
      ? 'Pull'
      : step.kind === 'health'
        ? 'Health check'
        : (project.commands.find((command) => command.id === step.id)?.name ?? '');

  /** Everything that is not yet a step. */
  const offered = $derived.by(() => {
    const has = (kind: string, id?: string) =>
      project.pipeline.some(
        (step) => step.kind === kind && (step.kind !== 'command' || step.id === id),
      );
    return [
      ...(has('pull') ? [] : [{ value: 'pull', label: 'Pull' }]),
      ...project.commands
        .filter((command) => !command.follow && command.name && !has('command', command.id))
        .map((command) => ({ value: `command:${command.id}`, label: command.name })),
      ...(has('health') ? [] : [{ value: 'health', label: 'Health check' }]),
    ];
  });
  let adding = $state('');
  function addStep(value: string) {
    adding = '';
    if (value === 'pull') project.pipeline.unshift({ kind: 'pull', may_fail: false });
    else if (value === 'health') project.pipeline.push({ kind: 'health', may_fail: false });
    else if (value)
      project.pipeline.push({
        kind: 'command',
        id: value.slice('command:'.length),
        may_fail: false,
      });
  }

  const listOf = (text: string) =>
    text
      .split(',')
      .map((file) => file.trim())
      .filter(Boolean);

  async function save() {
    busy = true;
    failure = undefined;
    const { server } = project;
    try {
      await appCall<string>({
        do: 'save_project',
        project: {
          ...$state.snapshot(project),
          env_files: listOf(envFiles),
          logs: listOf(logFiles),
          health: health.url.trim()
            ? {
                ...$state.snapshot(health),
                status: Number(numbers.status) || 0,
                wait_seconds: Number(numbers.wait_seconds) || 0,
                timeout_seconds: Number(numbers.timeout_seconds) || 0,
                attempts: Number(numbers.attempts) || 0,
              }
            : null,
        },
      });
      await servers.load();
      if (isNew) layout.openServer(server, 'projects');
      close();
    } catch (thrown) {
      failure = toIpcError(thrown);
      // Shows the command that is not finished yet.
      opened = project.commands.find((c) => !c.name.trim() || !c.script.trim())?.id ?? opened;
    } finally {
      busy = false;
    }
  }
</script>

<Dialog open title={isNew ? 'Add project' : `Edit ${project.name}`} onclose={close} width="lg">
  <form
    id="project-form"
    onsubmit={(event) => {
      event.preventDefault();
      void save();
    }}
  >
    {#if proposals.length > 1}
      <Select
        label="What VYRON found here"
        bind:value={stack}
        onchange={choose}
        options={proposals.map((proposal, index) => ({
          value: String(index),
          label: proposal.stack,
        }))}
        hint="The commands below are proposals. Change them as you like."
      />
    {/if}
    <div class="columns">
      <TextField label="Name" bind:value={project.name} />
      <TextField label="Folder" mono bind:value={project.path} />
      <TextField
        label="Branch"
        mono
        bind:value={project.branch}
        placeholder="any"
        hint="A deploy stops when another branch is checked out."
      />
      <TextField label="Env files" mono bind:value={envFiles} hint="Separate with commas." />
      <TextField
        label="Log files"
        mono
        bind:value={logFiles}
        hint="Separate with commas. Of a folder, the newest file is shown."
      />
      <Select
        label="Git account"
        value={project.account ?? ''}
        onchange={(id) => (project.account = id || null)}
        options={[
          { value: '', label: 'The one used last' },
          ...servers.gitAccounts.map((account) => ({
            value: account.id,
            label: `${account.label} (${account.host})`,
          })),
        ]}
      />
      <div class="check">
        <Checkbox
          label="Don't ask for the account"
          checked={!project.ask_account}
          onchange={() => (project.ask_account = !project.ask_account)}
        />
      </div>
    </div>

    <section>
      <h3>Commands</h3>
      <ul>
        {#each project.commands as command, index (command.id)}
          <CommandFields
            bind:command={() => command, (value) => (project.commands[index] = value)}
            restarts={project.restart === command.id}
            first={index === 0}
            last={index === project.commands.length - 1}
            open={opened === command.id}
            ontoggle={() => (opened = opened === command.id ? undefined : command.id)}
            onrestart={() => (project.restart = command.id)}
            onmove={(by) => move(project.commands, index, by)}
            onremove={() => removeCommand(command.id)}
          />
        {/each}
      </ul>
      <Button onclick={addCommand}>Add command</Button>
    </section>

    <section>
      <h3>Deploy</h3>
      {#if project.pipeline.length}
        <ol>
          {#each project.pipeline as step, index (step)}
            {const name = $derived(nameOf(step))}
            <li class="step">
              <span class="name">{name}</span>
              <Checkbox label="May fail" bind:checked={step.may_fail} />
              <IconButton
                label="Run {name} earlier"
                disabled={index === 0}
                onclick={() => move(project.pipeline, index, -1)}
              >
                <ChevronUp size={14} />
              </IconButton>
              <IconButton
                label="Run {name} later"
                disabled={index === project.pipeline.length - 1}
                onclick={() => move(project.pipeline, index, 1)}
              >
                <ChevronDown size={14} />
              </IconButton>
              <IconButton
                label="Remove the step {name}"
                onclick={() => project.pipeline.splice(index, 1)}
              >
                <X size={14} />
              </IconButton>
            </li>
          {/each}
        </ol>
      {:else}
        <p class="hint">Without steps there is no Deploy button.</p>
      {/if}
      {#if offered.length}
        <Select
          label="Add a step"
          bind:value={adding}
          onchange={addStep}
          options={[{ value: '', label: 'Choose…' }, ...offered]}
        />
      {/if}
    </section>

    <section>
      <h3>Health check</h3>
      <TextField
        label="Web address"
        mono
        bind:value={health.url}
        placeholder="http://localhost:3000/health"
        hint="The server itself asks for it. Add the health check as the last step of the deploy."
      />
      {#if health.url}
        <div class="numbers">
          <TextField label="Expected status" inputmode="numeric" bind:value={numbers.status} />
          <TextField label="Expected text" bind:value={health.text} placeholder="anything" />
          <TextField label="Wait first (s)" inputmode="numeric" bind:value={numbers.wait_seconds} />
          <TextField label="Attempts" inputmode="numeric" bind:value={numbers.attempts} />
          <TextField
            label="Time limit (s)"
            inputmode="numeric"
            bind:value={numbers.timeout_seconds}
          />
        </div>
      {/if}
    </section>
    {#if failure}
      <p class="error" role="alert">
        {[failure.message, failure.hint].filter(Boolean).join(' ')}
      </p>
    {/if}
  </form>
  {#snippet footer()}
    <Button onclick={close}>Cancel</Button>
    <Button type="submit" form="project-form" variant="primary" loading={busy}>
      {isNew ? 'Add project' : 'Save'}
    </Button>
  {/snippet}
</Dialog>

<style>
  form,
  section {
    display: grid;
    gap: var(--s-3);
  }
  form {
    gap: var(--s-6);
  }
  section > :global(button) {
    justify-self: start;
  }
  h3 {
    font-size: var(--fs-14);
  }
  .columns {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--s-4);
  }
  .check {
    align-self: center;
  }
  .numbers {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(120px, 1fr));
    gap: var(--s-3);
  }
  ul,
  ol {
    margin: 0;
    padding: 0;
    border-top: var(--border);
    list-style: none;
  }
  .step {
    display: flex;
    align-items: center;
    gap: var(--s-1);
    min-height: 36px;
    padding-left: var(--s-2);
    border-bottom: var(--border);
  }
  .step .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .hint {
    color: var(--text-2);
  }
  .error {
    color: var(--danger);
  }
</style>
