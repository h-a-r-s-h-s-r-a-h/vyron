<script lang="ts">
  import { untrack } from 'svelte';

  import { Button, ErrorState, Skeleton, toasts } from '$lib/design';
  import { formatBytes } from '$lib/format';
  import { type DockerUsage, type IpcError, type Server, toIpcError } from '$lib/ipc';
  import { docker } from '$lib/stores/docker.svelte';
  import { report } from '$lib/stores/servers.svelte';

  import type { Ask } from '../workspace/ask';

  interface Props {
    server: Server;
    ask: Ask;
  }

  let { server, ask }: Props = $props();

  let usage = $state.raw<DockerUsage[]>();
  let failure = $state<IpcError>();
  let busy = $state<string>();

  const NAMES: Record<string, string> = {
    Images: 'Images',
    Containers: 'Containers',
    'Local Volumes': 'Volumes',
    'Build Cache': 'Build cache',
  };

  interface CleanUp {
    what: string;
    hours?: number;
    label: string;
    explains: string;
    /** Data that cannot be made again. */
    data?: boolean;
  }
  const CLEAN_UPS: CleanUp[] = [
    {
      what: 'dangling',
      label: 'Images without a name',
      explains: 'Left behind when an image is built or pulled again.',
    },
    {
      what: 'build_cache',
      label: 'Build cache',
      explains: 'The next build takes longer.',
    },
    {
      what: 'images',
      hours: 720,
      label: 'Unused images older than 30 days',
      explains: 'No container uses them. They can be pulled or built again.',
    },
    {
      what: 'images',
      label: 'All unused images',
      explains: 'Also those of an earlier version, so going back needs a pull or a build.',
    },
    {
      what: 'containers',
      label: 'Stopped containers',
      explains: 'With the files in them that are not in a volume.',
    },
    {
      what: 'networks',
      label: 'Unused networks',
      explains: 'Compose creates its networks again.',
    },
    {
      what: 'system',
      label: 'All of the usual',
      explains:
        'Stopped containers, unused networks, images without a name and the build cache. No volumes.',
    },
    {
      what: 'volumes',
      label: 'Unused volumes',
      explains: 'With all data in them. A database whose container is taken down counts as unused.',
      data: true,
    },
  ];

  async function read() {
    try {
      usage = await docker.call<DockerUsage[]>(server.id, { do: 'usage' });
      failure = undefined;
    } catch (thrown) {
      failure = toIpcError(thrown);
    }
  }
  $effect(() => {
    void untrack(read);
  });

  function clean({ what, hours, label, explains, data }: CleanUp) {
    ask({
      title: `Delete ${label.charAt(0).toLowerCase()}${label.slice(1)} on ${server.name}?`,
      message: `${explains} This cannot be undone.`,
      confirmLabel: 'Delete',
      destructive: true,
      ...(data || what === 'system' || what === 'containers' ? { name: server.name } : {}),
      run: async () => {
        busy = label;
        try {
          const freed = await docker.call<number | null>(server.id, {
            do: 'prune',
            what,
            hours: hours ?? null,
          });
          toasts.ok(freed === null ? 'Done.' : `${formatBytes(freed)} are free again.`);
        } catch (thrown) {
          report(thrown);
        }
        busy = undefined;
        await Promise.all([read(), docker.read(server.id)]);
      },
    });
  }
</script>

<div class="actions">
  <Button onclick={() => docker.events(server.id)}>Follow events</Button>
  <Button onclick={read}>Read again</Button>
</div>
<div class="content">
  {#if failure}
    <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail} />
  {:else if !usage}
    <Skeleton label="Measuring" />
  {:else}
    <table>
      <thead>
        <tr>
          <th scope="col">What</th>
          <th scope="col">Number</th>
          <th scope="col">In use</th>
          <th scope="col">Size</th>
          <th scope="col">Can be freed</th>
        </tr>
      </thead>
      <tbody>
        {#each usage as entry (entry.kind)}
          <tr>
            <th scope="row">{NAMES[entry.kind] ?? entry.kind}</th>
            <td>{entry.total}</td>
            <td>{entry.active}</td>
            <td>{formatBytes(entry.size)}</td>
            <td>{formatBytes(entry.reclaimable)}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    <h2>Clean up</h2>
    <ul>
      {#each CLEAN_UPS as entry (entry.label)}
        <li>
          <div>
            <p>{entry.label}</p>
            <p class="note">{entry.explains}</p>
          </div>
          <Button
            variant={entry.data ? 'danger' : 'secondary'}
            aria-label="Delete {entry.label.toLowerCase()}"
            disabled={server.read_only || busy !== undefined}
            loading={busy === entry.label}
            onclick={() => clean(entry)}
          >
            Delete
          </Button>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .content {
    padding: var(--s-5);
    overflow-y: auto;
  }
  table,
  ul {
    width: 100%;
    max-width: 720px;
    margin: 0;
    padding: 0;
    border-spacing: 0;
    list-style: none;
  }
  th,
  td {
    padding: var(--s-2) 0;
    border-bottom: var(--border);
    font-weight: 400;
    font-variant-numeric: tabular-nums;
    text-align: right;
  }
  th:first-child {
    text-align: left;
  }
  thead th,
  .note {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  h2 {
    margin: var(--s-6) 0 var(--s-2);
    font-size: var(--fs-14);
  }
  li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-4);
    padding: var(--s-2) 0;
    border-bottom: var(--border);
  }
  p {
    margin: 0;
  }
</style>
