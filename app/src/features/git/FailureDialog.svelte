<script lang="ts">
  import { untrack } from 'svelte';

  import { Button, Dialog } from '$lib/design';
  import type { IpcErrorShape } from '$lib/ipc';
  import { git, type NetworkAction, type Repo } from '$lib/stores/git.svelte';

  interface Props {
    error: IpcErrorShape;
    repo?: Repo;
    action?: NetworkAction;
  }

  let props: Props = $props();
  // Kept, because the properties are gone when a fix runs after closing.
  const { error, repo, action } = untrack(() => props);

  interface Fix {
    label: string;
    run: () => void;
  }

  /** What helps against each failure; the first one is the usual choice. */
  const fixes = $derived.by((): Fix[] => {
    const again = () => action && git.ask(action);
    const url = repo?.status?.remote?.url;
    switch (error.code) {
      case 'git_auth':
        return action ? [{ label: 'Choose another account', run: () => void again() }] : [];
      case 'git_local_changes':
        if (!repo) return [];
        return [
          ...(action?.request.do === 'pull'
            ? [{ label: 'Pull and keep the changes', run: () => repo.pull({ stash: true }) }]
            : []),
          { label: 'Show the changes', run: () => git.show(repo, 'changes') },
        ];
      case 'git_diverged':
        if (!repo) return [];
        return [
          { label: 'Rebase', run: () => repo.pull({ mode: 'rebase' }) },
          { label: 'Reset to the remote', run: () => repo.resetToRemote() },
        ];
      case 'git_ownership':
        return repo
          ? [{ label: 'Trust this folder', run: () => void repo.change({ do: 'trust' }) }]
          : [];
      case 'git_conflict':
        if (!repo) return [];
        return [
          { label: 'Show the files', run: () => git.show(repo, 'changes') },
          ...(repo.status?.unfinished
            ? [
                {
                  label: `Abort the ${repo.status.unfinished}`,
                  run: () => void repo.change({ do: 'abort' }, 'Back to the state before.'),
                },
              ]
            : []),
        ];
      case 'git_password_in_url':
        if (!repo || !url) return [];
        return [
          {
            label: 'Remove the password',
            run: () =>
              void repo.change({ do: 'set_remote', url }).then((done) => done && void again()),
          },
        ];
      default:
        return action ? [{ label: 'Try again', run: () => void again() }] : [];
    }
  });

  const conflicts = $derived(
    error.code === 'git_conflict' ? repo?.status?.files.filter((file) => file.conflict) : [],
  );
  const close = () => (git.failed = undefined);
</script>

<Dialog open title={action ? `${action.title} failed` : 'Git could not do this'} onclose={close}>
  <p class="message">{error.message}</p>
  {#if error.hint}<p class="hint">{error.hint}</p>{/if}
  {#if conflicts?.length}
    <ul>
      {#each conflicts as file (file.path)}<li>{file.path}</li>{/each}
    </ul>
  {/if}
  {#if error.detail}
    <details>
      <summary>What git said</summary>
      <pre class="selectable">{error.detail}</pre>
    </details>
  {/if}
  {#snippet footer()}
    <Button onclick={close}>Close</Button>
    {#each [...fixes].reverse() as fix, index (fix.label)}
      <Button
        variant={index === fixes.length - 1 ? 'primary' : 'secondary'}
        onclick={() => {
          close();
          fix.run();
        }}
      >
        {fix.label}
      </Button>
    {/each}
  {/snippet}
</Dialog>

<style>
  .hint {
    margin-top: var(--s-2);
    color: var(--text-1);
  }
  ul {
    margin: var(--s-3) 0 0;
    padding-left: var(--s-5);
    font-family: var(--font-mono);
    font-size: var(--fs-12);
  }
  details {
    margin-top: var(--s-4);
    color: var(--text-1);
  }
  pre {
    max-height: 240px;
    margin: var(--s-2) 0 0;
    padding: var(--s-3);
    overflow: auto;
    border-radius: var(--r-1);
    background: var(--bg-0);
    font-size: var(--fs-12);
    white-space: pre-wrap;
  }
</style>
