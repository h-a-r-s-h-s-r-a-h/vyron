<script lang="ts">
  import { Dialog, Tabs, type TabItem } from '$lib/design';
  import { git, type GitView, type Repo } from '$lib/stores/git.svelte';
  import { servers } from '$lib/stores/servers.svelte';

  import BlameView from './BlameView.svelte';
  import BranchesView from './BranchesView.svelte';
  import ChangesView from './ChangesView.svelte';
  import CompareView from './CompareView.svelte';
  import EntriesView from './EntriesView.svelte';
  import HistoryView from './HistoryView.svelte';

  interface Props {
    repo: Repo;
    view: GitView;
    /** For views about one file; its path in the repository. */
    file?: string;
  }

  let { repo, view, file }: Props = $props();

  const tabs: TabItem<GitView>[] = $derived([
    { id: 'changes', label: 'Changes', count: repo.status?.files.length ?? 0 },
    { id: 'history', label: 'History' },
    { id: 'branches', label: 'Branches' },
    { id: 'tags', label: 'Tags' },
    { id: 'stashes', label: 'Stashes', count: repo.status?.stashes ?? 0 },
    { id: 'compare', label: 'Compare' },
    { id: 'reflog', label: 'Reflog' },
  ]);
  const where = $derived(`${repo.name} on ${servers.get(repo.server)?.name ?? ''}`);
</script>

<Dialog
  open
  title={file === undefined ? where : `${file} in ${where}`}
  onclose={() => (git.view = undefined)}
  width="xl"
>
  <div class="repository">
    {#if file === undefined}
      <div class="tabs">
        <Tabs
          {tabs}
          active={view}
          label="Views of {repo.name}"
          onselect={(id) => git.show(repo, id)}
        />
      </div>
    {/if}
    <div class="view">
      {#if view === 'changes'}<ChangesView {repo} />
      {:else if view === 'history'}{#key file}<HistoryView {repo} {file} />{/key}
      {:else if view === 'branches'}<BranchesView {repo} />
      {:else if view === 'compare'}<CompareView {repo} />
      {:else if view === 'blame'}<BlameView {repo} file={file ?? ''} />
      {:else}{#key view}<EntriesView {repo} {view} />{/key}{/if}
    </div>
  </div>
</Dialog>

<style>
  .repository {
    display: flex;
    flex-direction: column;
    height: min(640px, calc(100vh - 160px));
    /* The views reach the edge of the dialog. */
    margin: calc(-1 * var(--s-5));
  }
  @media (max-width: 1023px) {
    .repository {
      height: calc(100vh - 66px);
    }
  }
  .tabs {
    flex: none;
    height: 40px;
    padding: 0 var(--s-3);
    border-bottom: var(--border);
  }
  .view {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }
</style>
