<script lang="ts">
  import Ellipsis from '@lucide/svelte/icons/ellipsis';
  import GitBranch from '@lucide/svelte/icons/git-branch';

  import { Badge, Button, IconButton, Menu, type MenuItem } from '$lib/design';
  import { formatAgo, formatTime } from '$lib/format';
  import type { GitStatus, Server } from '$lib/ipc';
  import { commands } from '$lib/stores/commands.svelte';
  import { git, type Repo } from '$lib/stores/git.svelte';
  import { layout } from '$lib/stores/layout.svelte';

  interface Props {
    server: Server;
    repo: Repo;
    status: GitStatus;
  }

  let { server, repo, status }: Props = $props();

  let menu = $state<{ x: number; y: number }>();
  const locked = $derived(server.read_only || repo.run !== undefined);
  const noRemote = $derived(!status.remote);

  const items: MenuItem[] = $derived([
    { label: 'Changes', run: () => git.show(repo, 'changes') },
    { label: 'History', run: () => git.show(repo, 'history') },
    { label: 'Tags', run: () => git.show(repo, 'tags') },
    { label: 'Stashes', run: () => git.show(repo, 'stashes') },
    { label: 'Compare versions', run: () => git.show(repo, 'compare') },
    { label: 'Reflog', run: () => git.show(repo, 'reflog') },
    {
      label: 'Pull with rebase',
      separator: true,
      disabled: locked || noRemote,
      run: () => repo.pull({ mode: 'rebase' }),
    },
    {
      label: 'Pull and keep local changes',
      disabled: locked || noRemote,
      run: () => repo.pull({ stash: true }),
    },
    { label: 'Update submodules', disabled: locked || noRemote, run: () => repo.submodules() },
    { label: 'Push', disabled: locked || noRemote, run: () => repo.push() },
    {
      label: 'Remote address',
      separator: true,
      disabled: server.read_only,
      run: () => (git.remoteOf = repo),
    },
    {
      label: 'Undo the last pull',
      separator: true,
      danger: true,
      disabled: locked,
      run: () => void repo.undoPull(),
    },
    {
      label: 'Reset to the remote',
      danger: true,
      disabled: locked || !status.upstream,
      run: () => repo.resetToRemote(),
    },
  ]);

  $effect(() => {
    const group = `Git: ${repo.name}`;
    return commands.register([
      {
        id: 'git.pull',
        title: 'Pull',
        group,
        shortcut: 'mod+shift+p',
        keywords: 'git update deploy',
        run: () => {
          if (!locked && !noRemote) repo.pull();
        },
      },
      {
        id: 'git.fetch',
        title: 'Fetch',
        group,
        run: () => {
          if (!locked && !noRemote) repo.fetch();
        },
      },
      {
        id: 'git.branch',
        title: 'Switch branch',
        group,
        keywords: 'checkout',
        run: () => git.show(repo, 'branches'),
      },
      {
        id: 'git.changes',
        title: 'Changes',
        group,
        keywords: 'status diff stash commit',
        run: () => git.show(repo, 'changes'),
      },
      {
        id: 'git.history',
        title: 'History',
        group,
        keywords: 'log commits',
        run: () => git.show(repo, 'history'),
      },
    ]);
  });
</script>

<div class="git" role="group" aria-label="Git repository {repo.name}">
  <strong title={status.root}>{repo.name}</strong>
  <button
    type="button"
    class="branch"
    title="Switch branch"
    onclick={() => git.show(repo, 'branches')}
  >
    <GitBranch size={14} />
    <span>{status.branch ?? (status.described ? `at ${status.described}` : 'no branch')}</span>
  </button>
  {#if status.unfinished}
    <button type="button" class="count" onclick={() => git.show(repo, 'changes')}>
      <Badge tone="warn">{status.unfinished} not finished</Badge>
    </button>
  {/if}
  {#if status.behind}
    <button
      type="button"
      class="count"
      title="Commits of the remote that are not here yet"
      onclick={() => git.show(repo, 'compare')}
    >
      <Badge tone="info">{status.behind} to pull</Badge>
    </button>
  {/if}
  {#if status.ahead}
    <span title="Commits that exist only here"><Badge>{status.ahead} to push</Badge></span>
  {/if}
  {#if status.files.length}
    <button type="button" class="count" onclick={() => git.show(repo, 'changes')}>
      <Badge tone="warn">{status.files.length} changed</Badge>
    </button>
  {/if}
  <button
    type="button"
    class="last"
    title={status.head ? `${formatTime(status.head.time)}, ${status.head.author}` : ''}
    onclick={() => git.show(repo, 'history')}
  >
    {#if status.head}
      <code>{status.head.short}</code>
      {#if status.branch && status.described && !status.described.startsWith(status.head.short)}
        <span class="described">{status.described}</span>
      {/if}
      {status.head.subject}, {formatAgo(status.head.time)}
    {:else}No commits yet{/if}
  </button>
  {#if repo.run}
    <span class="running" role="status">{repo.run.title}…</span>
    <Button onclick={() => layout.openDock('output')}>Show output</Button>
    <Button onclick={() => repo.run?.cancel()}>Cancel</Button>
  {:else}
    <Button
      variant="primary"
      disabled={locked || noRemote}
      title={noRemote ? 'This repository has no remote' : 'Ctrl+Shift+P'}
      onclick={() => repo.pull()}
    >
      Pull
    </Button>
    <Button disabled={locked || noRemote} onclick={() => repo.fetch()}>Fetch</Button>
    <span class="switch">
      <Button onclick={() => git.show(repo, 'branches')}>Switch branch</Button>
    </span>
  {/if}
  <IconButton
    label="More git actions"
    aria-haspopup="menu"
    onclick={(event) => {
      const box = event.currentTarget.getBoundingClientRect();
      menu = { x: box.left, y: box.bottom + 4 };
    }}
  >
    <Ellipsis size={16} />
  </IconButton>
</div>
<Menu at={menu} {items} label="Git actions" onclose={() => (menu = undefined)} />

<style>
  .git {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--s-2);
    min-width: 0;
    padding: var(--s-1) var(--s-2) var(--s-1) var(--s-3);
    border-bottom: var(--border);
    background: var(--bg-1);
  }
  strong {
    flex: 0 1 auto;
    min-width: 40px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .branch,
  .count,
  .last {
    height: 28px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--text-1);
  }
  .branch {
    display: flex;
    flex: 0 1 auto;
    align-items: center;
    gap: var(--s-1);
    min-width: 48px;
    max-width: 260px;
    color: var(--accent-text);
    font-family: var(--font-mono);
    font-size: var(--fs-12);
  }
  .branch span,
  .last,
  .running {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .branch:hover,
  .last:hover {
    color: var(--text-0);
  }
  .last {
    flex: 1;
    min-width: 0;
    font-size: var(--fs-12);
    text-align: left;
  }
  .described {
    color: var(--accent-text);
  }
  .running {
    color: var(--info);
  }
  @container filestab (max-width: 860px) {
    .switch {
      display: none;
    }
  }
</style>
