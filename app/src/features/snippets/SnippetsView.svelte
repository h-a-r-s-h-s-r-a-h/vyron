<script lang="ts">
  import { Button, ConfirmDialog, EmptyState, TextField } from '$lib/design';
  import { appCall, type Snippet } from '$lib/ipc';
  import { report, servers } from '$lib/stores/servers.svelte';
  import { snippets } from '$lib/stores/snippets.svelte';

  import ResultPane from './ResultPane.svelte';

  let search = $state('');
  let deleting = $state.raw<Snippet>();

  const words = $derived(search.toLowerCase().split(/\s+/).filter(Boolean));
  const list = $derived(
    servers.snippets.filter((snippet) => {
      const text = `${snippet.name} ${snippet.description} ${snippet.script}`.toLowerCase();
      return words.every((word) => text.includes(word));
    }),
  );

  async function remove(id: string) {
    try {
      await appCall({ do: 'delete_snippet', id });
      await servers.load();
    } catch (thrown) {
      report(thrown);
    }
  }
</script>

<section class="view" aria-labelledby="view-title">
  <header>
    <h1 id="view-title">Snippets</h1>
    {#if servers.snippets.length}
      <Button variant="primary" onclick={() => snippets.create()}>New snippet</Button>
    {/if}
  </header>
  <div class="body">
    {#if snippets.results}
      {const results = $derived(snippets.results)}
      <div class="heading">
        <h2>{results.name} on {results.runs.length} servers</h2>
        <Button onclick={() => snippets.clear()}>Close the results</Button>
      </div>
      <div class="results">
        {#each results.runs as run (run.key)}<ResultPane {run} />{/each}
      </div>
    {/if}
    {#if servers.snippets.length}
      <div class="filter">
        <TextField
          label="Filter"
          hideLabel
          type="search"
          placeholder="Filter snippets"
          bind:value={search}
        />
      </div>
      <ul>
        {#each list as snippet (snippet.id)}
          <li>
            <div class="text">
              <strong>{snippet.name}</strong>
              {#if snippet.server}
                <span class="note">only {servers.get(snippet.server)?.name ?? ''}</span>
              {/if}
              {#if snippet.root}<span class="note">sudo</span>{/if}
              {#if snippet.description}<p>{snippet.description}</p>{/if}
              <code>{snippet.script.split('\n')[0]}</code>
            </div>
            <div class="buttons">
              <Button aria-label="Run {snippet.name}" onclick={() => snippets.ask({ snippet })}>
                Run
              </Button>
              <Button aria-label="Edit {snippet.name}" onclick={() => (snippets.editing = snippet)}>
                Edit
              </Button>
              <Button
                variant="ghost"
                aria-label="Delete {snippet.name}"
                onclick={() => (deleting = snippet)}
              >
                Delete
              </Button>
            </div>
          </li>
        {:else}
          <li class="note">No snippet matches.</li>
        {/each}
      </ul>
    {:else}
      <EmptyState
        message="No snippets yet."
        detail="Save commands you run often and run them on one server or on several at once."
      >
        {#snippet action()}
          <Button variant="primary" onclick={() => snippets.create()}>New snippet</Button>
        {/snippet}
      </EmptyState>
    {/if}
  </div>
</section>

<ConfirmDialog
  open={deleting !== undefined}
  title="Delete the snippet {deleting?.name ?? ''}?"
  message="Nothing changes on your servers."
  confirmLabel="Delete"
  destructive
  onconfirm={() => {
    if (deleting) void remove(deleting.id);
    deleting = undefined;
  }}
  oncancel={() => (deleting = undefined)}
/>

<style>
  .view {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }
  header {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
    height: var(--header-h);
    padding: 0 var(--s-5);
    border-bottom: var(--border);
  }
  h1,
  h2 {
    font-size: var(--fs-14);
  }
  .body {
    flex: 1;
    min-height: 0;
    padding: var(--s-4) var(--s-5);
    overflow: auto;
  }
  .heading {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
  }
  .results {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 420px), 1fr));
    gap: var(--s-3);
    margin: var(--s-3) 0 var(--s-5);
  }
  .filter {
    max-width: 320px;
  }
  ul {
    margin: var(--s-2) 0 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2) var(--s-4);
    padding: var(--s-3) 0;
    border-bottom: var(--border);
  }
  .text {
    flex: 1 1 280px;
    min-width: 0;
  }
  p,
  .note {
    color: var(--text-2);
  }
  .note {
    margin-left: var(--s-2);
    font-size: var(--fs-12);
  }
  code {
    display: block;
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
</style>
