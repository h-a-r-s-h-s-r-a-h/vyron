<script lang="ts">
  import { untrack } from 'svelte';

  import { Badge, Button, EmptyState, Menu, type MenuItem, TextField } from '$lib/design';
  import { containerState, containerTone } from '$lib/docker';
  import { type Container, type Probe, type Server, serverCall, type Stack } from '$lib/ipc';
  import { baseName, parentOf } from '$lib/paths';
  import { docker, type StackTask } from '$lib/stores/docker.svelte';
  import { files } from '$lib/stores/files.svelte';

  import NameDialog from '../files/NameDialog.svelte';
  import type { Ask } from '../workspace/ask';

  interface Props {
    server: Server;
    probe: Probe;
    stacks: Stack[];
    containers: Container[];
    ask: Ask;
  }

  let { server, probe, stacks, containers, ask }: Props = $props();

  const STATES = {
    running: { label: 'Running', tone: 'ok' },
    partly: { label: 'Partly running', tone: 'warn' },
    stopped: { label: 'Stopped', tone: 'neutral' },
    new: { label: 'Not started yet', tone: 'neutral' },
  } as const;

  let search = $state('');
  /** Compose files on the server, also those that nothing was started from. */
  let found = $state.raw<string[]>([]);
  let added = $state.raw<string[]>([]);
  let adding = $state(false);
  let menu = $state<{ at: { x: number; y: number }; items: MenuItem[] }>();

  $effect(() => {
    const { id } = server;
    untrack(() =>
      serverCall<string[]>(id, 'docker', { do: 'find_stacks' })
        .then((list) => (found = list))
        .catch(() => undefined),
    );
  });

  const composes = $derived(
    probe.tools.includes('docker-compose-plugin') || docker.place(server.id).podman,
  );
  const all = $derived.by(() => {
    const known = stacks.flatMap((stack) => stack.files);
    const fresh = [...new Set([...added, ...found])]
      .filter((file) => !known.includes(file))
      .map((file): Stack => ({
        name: '',
        folder: parentOf(file),
        files: [file],
        env_files: [],
        state: 'new',
      }));
    return [...stacks, ...fresh];
  });
  const title = (stack: Stack) => stack.name || baseName(stack.folder) || stack.folder;
  const shown = $derived(
    all.filter((stack) =>
      `${title(stack)} ${stack.files.join(' ')}`.toLowerCase().includes(search.toLowerCase()),
    ),
  );
  const members = (stack: Stack) =>
    stack.name
      ? containers
          .filter((container) => container.stack === stack.name)
          .sort((a, b) => (a.service ?? '').localeCompare(b.service ?? ''))
      : [];

  function run(stack: Stack, task: StackTask, verb: string, service?: string) {
    const name = service ? `${title(stack)}/${service}` : title(stack);
    void docker.runStack(server.id, stack, task, `${verb} ${name}`, service ? [service] : []);
  }

  function askTo(stack: Stack, task: StackTask, verb: string, message: string, service?: string) {
    const name = service ? `${service} of ${title(stack)}` : title(stack);
    const deletes = task === 'down_with_volumes';
    ask({
      title: `${verb} ${name} on ${server.name}?`,
      message,
      confirmLabel: deletes ? 'Take down and delete volumes' : verb,
      destructive: task === 'stop' || task === 'down' || deletes,
      ...(deletes || task === 'down' ? { name: title(stack) } : {}),
      run: () => run(stack, task, verb, service),
    });
  }

  const AWAY = 'What it does is not available until it is started again.';
  const MOMENT = 'What it does may not be available for a moment.';

  function openMenu(event: MouseEvent, items: MenuItem[]) {
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
    menu = { at: { x: box.left, y: box.bottom + 4 }, items };
  }

  function stackMenu(stack: Stack): MenuItem[] {
    const off = server.read_only;
    const idle = off || stack.state === 'new';
    return [
      ...stack.files.map((file) => ({
        label: `Edit ${baseName(file)}`,
        run: () => void files.edit(server.id, file),
      })),
      {
        label: 'Restart',
        separator: true,
        disabled: idle,
        run: () => askTo(stack, 'restart', 'Restart', MOMENT),
      },
      { label: 'Pull images', disabled: off, run: () => run(stack, 'pull', 'Pull') },
      { label: 'Build', disabled: off, run: () => run(stack, 'build', 'Build') },
      {
        label: 'Build without the cache',
        disabled: off,
        run: () => run(stack, 'rebuild', 'Build'),
      },
      {
        label: 'Create the containers again',
        disabled: idle,
        run: () => askTo(stack, 'recreate', 'Create again', MOMENT),
      },
      {
        label: 'Take down',
        separator: true,
        danger: true,
        disabled: idle,
        run: () =>
          askTo(
            stack,
            'down',
            'Take down',
            'Removes its containers and networks. Volumes and images stay, so it can be started again.',
          ),
      },
      {
        label: 'Take down and delete volumes',
        danger: true,
        disabled: idle,
        run: () =>
          askTo(
            stack,
            'down_with_volumes',
            'Take down',
            'Removes its containers and networks, and deletes its volumes with all their data, such as databases. This cannot be undone.',
          ),
      },
    ];
  }

  function serviceMenu(stack: Stack, container: Container): MenuItem[] {
    const service = container.service ?? '';
    const off = server.read_only;
    return [
      { label: 'Log', run: () => docker.logs(server.id, container) },
      {
        label: 'Shell',
        disabled: off || container.state !== 'running',
        run: () => docker.shell(server.id, container),
      },
      {
        label: 'Start',
        separator: true,
        disabled: off || container.state === 'running',
        run: () => run(stack, 'up', 'Start', service),
      },
      {
        label: 'Restart',
        disabled: off,
        run: () => askTo(stack, 'restart', 'Restart', MOMENT, service),
      },
      {
        label: 'Stop',
        disabled: off || container.state !== 'running',
        run: () => askTo(stack, 'stop', 'Stop', AWAY, service),
      },
      {
        label: 'Update',
        disabled: off,
        run: () => run(stack, 'update', 'Update', service),
      },
      { label: 'Build', disabled: off, run: () => run(stack, 'build', 'Build', service) },
      {
        label: 'Create again',
        disabled: off,
        run: () => askTo(stack, 'recreate', 'Create again', MOMENT, service),
      },
    ];
  }
</script>

<div class="actions">
  <TextField
    label="Filter"
    hideLabel
    type="search"
    placeholder="Filter stacks"
    bind:value={search}
  />
  <Button onclick={() => (adding = true)}>Open a compose file</Button>
</div>
{#if !composes}
  <EmptyState
    message="Compose is not installed on this server."
    detail="Install the package docker-compose-plugin to work with stacks. Containers of stacks are still listed under Containers."
  />
{:else if !shown.length}
  <EmptyState
    message={search ? 'No stack matches.' : 'No compose file was found.'}
    detail="VYRON looks in home folders, /opt, /srv, /var/www and the folders of your projects."
  />
{:else}
  <ul>
    {#each shown as stack (stack.name || stack.files[0])}
      {const list = $derived(members(stack))}
      <li>
        <article aria-label={title(stack)}>
          <header>
            <div class="name">
              <h2>{title(stack)}</h2>
              <Badge tone={STATES[stack.state].tone}>{STATES[stack.state].label}</Badge>
              <code class="selectable" title={stack.files.join(', ')}>
                {stack.files.join(', ')}
              </code>
            </div>
            <div class="buttons">
              {#if stack.state !== 'new'}
                <Button onclick={() => run(stack, 'logs', 'Logs')}>Logs</Button>
              {/if}
              {#if stack.state === 'running' || stack.state === 'partly'}
                <Button
                  disabled={server.read_only}
                  onclick={() =>
                    askTo(
                      stack,
                      'update',
                      'Update',
                      `Pulls the images, creates the containers again whose image changed, and removes images without a name. ${MOMENT}`,
                    )}
                >
                  Update
                </Button>
                <Button
                  disabled={server.read_only}
                  onclick={() => askTo(stack, 'stop', 'Stop', AWAY)}
                >
                  Stop
                </Button>
              {/if}
              {#if stack.state !== 'running'}
                <Button
                  variant="primary"
                  disabled={server.read_only}
                  onclick={() => run(stack, 'up', 'Start')}
                >
                  Start
                </Button>
              {/if}
              <Button
                aria-haspopup="menu"
                aria-label="More for {title(stack)}"
                onclick={(event) => openMenu(event, stackMenu(stack))}
              >
                More
              </Button>
            </div>
          </header>
          {#if list.length}
            <ul class="services">
              {#each list as container (container.id)}
                <li>
                  <span class="service">{container.service ?? container.name}</span>
                  <span class={containerTone(container)}>{containerState(container)}</span>
                  <span class="image" title={container.image}>{container.image}</span>
                  <Button
                    variant="ghost"
                    aria-haspopup="menu"
                    aria-label="Actions for {container.service ?? container.name}"
                    onclick={(event) => openMenu(event, serviceMenu(stack, container))}
                  >
                    Actions
                  </Button>
                </li>
              {/each}
            </ul>
          {/if}
        </article>
      </li>
    {/each}
  </ul>
{/if}

<Menu
  at={menu?.at}
  items={menu?.items ?? []}
  label="Actions for this stack"
  onclose={() => (menu = undefined)}
/>
{#if adding}
  <NameDialog
    title="Open a compose file"
    label="Path on {server.name}"
    value="/"
    confirmLabel="Open"
    onsubmit={async (path) => {
      await serverCall(server.id, 'files', { do: 'read', path, root: false });
      added = [...added, path];
    }}
    onclose={() => (adding = false)}
  />
{/if}

<style>
  ul {
    margin: 0;
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }
  article {
    padding: var(--s-4) var(--s-5);
    border-bottom: var(--border);
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-2) var(--s-4);
  }
  .name {
    display: flex;
    flex: 1 1 260px;
    align-items: center;
    gap: var(--s-2);
    min-width: 0;
  }
  h2 {
    flex: none;
    font-size: var(--fs-14);
  }
  .name code,
  .image {
    min-width: 0;
    overflow: hidden;
    color: var(--text-2);
    font-size: var(--fs-12);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .buttons {
    display: flex;
    gap: var(--s-2);
  }
  .services {
    margin-top: var(--s-2);
    overflow: visible;
  }
  .services li {
    display: grid;
    grid-template-columns: minmax(80px, 1fr) minmax(120px, 1fr) minmax(0, 2fr) auto;
    align-items: center;
    gap: var(--s-3);
  }
  .service {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ok {
    color: var(--ok);
  }
  .warn {
    color: var(--warn);
  }
  .danger {
    color: var(--danger);
  }
  .off {
    color: var(--text-2);
  }
</style>
