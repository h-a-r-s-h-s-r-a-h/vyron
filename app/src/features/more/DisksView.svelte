<script lang="ts">
  import { untrack } from 'svelte';

  import { Button, ErrorState, Skeleton, TextField, toasts } from '$lib/design';
  import { formatBytes } from '$lib/format';
  import {
    type Disks,
    type IpcError,
    type LargeItem,
    type Largest,
    serverCall,
    toIpcError,
    type Waste,
  } from '$lib/ipc';
  import { baseName, parentOf } from '$lib/paths';
  import { files } from '$lib/stores/files.svelte';
  import { layout } from '$lib/stores/layout.svelte';
  import { report } from '$lib/stores/servers.svelte';

  import type { PartProps } from './part';

  let { server, isRoot, mayAct, ask }: PartProps = $props();

  const WASTE: Record<Waste, { title: string; detail: string; command: string }> = {
    packages: {
      title: 'Downloaded packages',
      detail: 'Installed programs stay. They are only downloaded again when needed.',
      command: 'apt-get clean, dnf clean packages, or the same for apk',
    },
    journal: {
      title: 'Journal',
      detail: 'Keeps the newest 100 MB. Older messages are lost.',
      command: 'journalctl --vacuum-size=100M',
    },
    logs: {
      title: 'Old packed logs',
      detail: 'Deletes the packed older versions in /var/log. The current logs stay.',
      command: 'deletes *.gz, *.xz, *.bz2 and *.zst in /var/log',
    },
  };

  const sudo = $derived(!isRoot && server.sudo.kind !== 'none');
  let disks = $state.raw<Disks>();
  let failure = $state<IpcError>();
  let waste = $state.raw<{ what: Waste; size: number }[]>();
  let path = $state('/');
  let shown = $state('');
  let largest = $state.raw<Largest>();
  let busy = $state<'look' | 'waste' | 'all' | Waste>();

  async function read(root: boolean) {
    try {
      disks = await serverCall<Disks>(server.id, 'disks', { do: 'list', root });
      failure = undefined;
    } catch (thrown) {
      failure = toIpcError(thrown);
    }
  }
  $effect(() => {
    void untrack(() => read(isRoot));
  });

  async function work(name: NonNullable<typeof busy>, action: () => Promise<unknown>) {
    busy = name;
    try {
      await action();
    } catch (thrown) {
      report(thrown);
    } finally {
      busy = undefined;
    }
  }

  const look = (folder: string, root = false) =>
    work('look', async () => {
      path = folder;
      largest = await serverCall<Largest>(server.id, 'disks', {
        do: 'largest',
        path: folder,
        root,
      });
      shown = folder;
    });
  const findWaste = () =>
    work('waste', async () => {
      waste = await serverCall<typeof waste>(server.id, 'disks', { do: 'waste' });
    });

  const askToClean = (what: Waste, size: number) =>
    ask({
      title: `${WASTE[what].title}: make room on ${server.name}?`,
      message: `${WASTE[what].detail}\n\nRuns${isRoot ? '' : ' with sudo'}: ${WASTE[what].command}`,
      confirmLabel: 'Make room',
      destructive: true,
      name: server.name,
      run: () =>
        void work(what, async () => {
          await serverCall(server.id, 'disks', { do: 'clean', what });
          await findWaste();
          const left = waste?.find((entry) => entry.what === what)?.size ?? 0;
          toasts.ok(`${formatBytes(Math.max(0, size - left))} are free again.`);
          await read(isRoot);
        }),
    });

  async function show(item: LargeItem) {
    layout.openServer(server.id, 'files');
    await files.pane(server.id).open(parentOf(item.path), baseName(item.path));
  }
  const isReadOnly = (options: string) => options.split(',').includes('ro');
  const percent = (used: number, size: number) => (size ? Math.round((used / size) * 100) : 0);
</script>

{#snippet amount(used: number, size: number)}
  {const share = $derived(percent(used, size))}
  <span class="meter" aria-hidden="true">
    <span class={{ high: share >= 80, full: share >= 90 }} style:width="{share}%"></span>
  </span>
  <span class={['share', share >= 90 ? 'bad' : share >= 80 ? 'warn' : 'quiet']}>
    {formatBytes(used)} of {formatBytes(size)}, {share} %
  </span>
{/snippet}

{#if failure}
  <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail} />
{:else if !disks}
  <Skeleton rows={6} label="Looking at the disks" />
{:else}
  <section aria-label="File systems">
    <div class="bar">
      <h2>File systems</h2>
      <Button onclick={() => files.editSystem(server.id, '/etc/fstab')}>Edit fstab</Button>
    </div>
    <ul>
      {#each disks.mounts as mount (mount.folder)}
        <li class="entry">
          <div class="text">
            <strong>{mount.folder}</strong>
            <span class="quiet">
              {mount.device}, {mount.kind}{isReadOnly(mount.options) ? ', read-only' : ''}
            </span>
          </div>
          {@render amount(mount.used, mount.size)}
        </li>
      {/each}
      {#each disks.swap as swap (swap.name)}
        <li class="entry">
          <div class="text">
            <strong>Swap</strong>
            <span class="quiet">{swap.name}</span>
          </div>
          {@render amount(swap.used, swap.size)}
        </li>
      {:else}
        <li class="entry quiet">There is no swap.</li>
      {/each}
    </ul>
    {#if disks.fstab}
      <p class="warn">fstab has mistakes. The server may not start again with them.</p>
      <pre class="selectable" data-scroll-x>{disks.fstab}</pre>
    {/if}
  </section>

  <section aria-label="What is large">
    <h2>What is large</h2>
    <form
      onsubmit={(event) => {
        event.preventDefault();
        void look(path.trim());
      }}
    >
      <div class="wide"><TextField label="Folder" mono bind:value={path} /></div>
      <Button
        type="submit"
        variant="primary"
        loading={busy === 'look'}
        disabled={!path.trim().startsWith('/')}
      >
        Measure
      </Button>
      {#if shown && shown !== '/'}
        <Button disabled={busy !== undefined} onclick={() => look(parentOf(shown))}>
          Folder above
        </Button>
      {/if}
    </form>
    {#if largest}
      {#if largest.hidden}
        <div class="bar">
          <span class="warn">Some folders could not be read, so the sizes are too small.</span>
          {#if sudo}
            <Button disabled={busy !== undefined} onclick={() => look(shown, true)}>
              Measure with sudo
            </Button>
          {/if}
        </div>
      {/if}
      <div class="columns">
        {#each [['Inside', largest.inside.slice(0, 20)], ['Largest files', largest.files]] as const as [title, items] (title)}
          <div>
            <h3>{title}</h3>
            <ul>
              {#each items as item (item.path)}
                <li class="item">
                  <button
                    type="button"
                    title={item.path}
                    onclick={() => (item.folder ? look(item.path) : show(item))}
                  >
                    <span class="path">
                      {item.path.slice(shown === '/' ? 1 : shown.length + 1)}{item.folder
                        ? '/'
                        : ''}
                    </span>
                    <span class="quiet">{formatBytes(item.size)}</span>
                  </button>
                </li>
              {:else}
                <li class="quiet">Nothing.</li>
              {/each}
            </ul>
          </div>
        {/each}
      </div>
    {/if}
  </section>

  <section aria-label="Make room">
    <div class="bar">
      <h2>Make room</h2>
      <Button disabled={!isRoot && !sudo} loading={busy === 'waste'} onclick={findWaste}>
        {isRoot ? 'Look what can go' : 'Look what can go with sudo'}
      </Button>
    </div>
    {#if waste}
      <ul>
        {#each waste as { what, size } (what)}
          <li class="entry">
            <div class="text">
              <strong>{WASTE[what].title}</strong>
              <span class="quiet">{WASTE[what].detail}</span>
            </div>
            <span>{formatBytes(size)}</span>
            <Button
              variant="danger"
              disabled={!mayAct || size === 0}
              loading={busy === what}
              aria-label="Make room: {WASTE[what].title}"
              onclick={() => askToClean(what, size)}
            >
              Make room
            </Button>
          </li>
        {/each}
      </ul>
      <p class="quiet">Unused images and volumes of Docker are under Docker.</p>
    {/if}
  </section>

  <section aria-label="Deleted files that still take room">
    <div class="bar">
      <h2>Deleted files that still take room</h2>
      {#if sudo}
        <Button loading={busy === 'all'} onclick={() => work('all', () => read(true))}>
          Look with sudo
        </Button>
      {/if}
    </div>
    <ul>
      {#each disks.held as held, index (index)}
        <li class="entry">
          <div class="text">
            <strong>{held.path}</strong>
            <span class="quiet">
              Held by {held.program} ({held.pid}). Restart it to get the room back.
            </span>
          </div>
          <span>{formatBytes(held.size)}</span>
        </li>
      {:else}
        <li class="entry quiet">None{sudo ? ' that this user can see' : ''}.</li>
      {/each}
    </ul>
  </section>

  {#each [['Disks and partitions', disks.devices], ['Partition tables', disks.partitions]] as const as [title, text] (title)}
    {#if text}
      <section aria-label={title}>
        <h2>{title}</h2>
        <pre class="selectable" data-scroll-x>{text}</pre>
      </section>
    {/if}
  {/each}
{/if}

<style>
  .meter {
    flex: 0 1 140px;
    height: 6px;
    overflow: hidden;
    border-radius: var(--r-round);
    background: var(--bg-3);
  }
  .meter span {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  .meter .high {
    background: var(--warn);
  }
  .meter .full {
    background: var(--danger);
  }
  .share {
    min-width: 176px;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .columns {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 280px), 1fr));
    gap: var(--s-5);
  }
  h3 {
    font-size: var(--fs-12);
    color: var(--text-1);
  }
  .columns > div {
    min-width: 0;
  }
  .item button {
    display: flex;
    gap: var(--s-3);
    width: 100%;
    min-height: var(--hit);
    align-items: center;
    padding: 0 var(--s-2);
    border: 0;
    border-radius: var(--r-1);
    background: none;
    color: var(--text-0);
    text-align: left;
  }
  .item button:hover {
    background: var(--bg-2);
  }
  .path {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
