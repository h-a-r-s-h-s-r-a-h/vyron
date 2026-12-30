<script lang="ts">
  import { untrack } from 'svelte';

  import { Button, Checkbox, Dialog, Select, TextField } from '$lib/design';
  import { type FileMatch, type IpcError, toIpcError } from '$lib/ipc';
  import { baseName, parentOf } from '$lib/paths';
  import type { FilePane } from '$lib/stores/files.svelte';

  interface Props {
    pane: FilePane;
    /** Searches for this name at once. */
    name: string | undefined;
    onclose: () => void;
  }

  let { pane, name, onclose }: Props = $props();

  // svelte-ignore state_referenced_locally
  let where = $state<'content' | 'names'>(name ? 'names' : 'content');
  // svelte-ignore state_referenced_locally
  let text = $state(name ?? '');
  let regex = $state(false);
  let ignoreCase = $state(true);
  let found = $state.raw<FileMatch[]>();
  let failure = $state<IpcError>();
  let busy = $state(false);

  async function search() {
    if (!text) return;
    busy = true;
    failure = undefined;
    try {
      found = await pane.call<FileMatch[]>(
        where === 'names'
          ? { do: 'search_names', path: pane.path, text }
          : { do: 'search_content', path: pane.path, text, regex, ignore_case: ignoreCase },
      );
    } catch (thrown) {
      failure = toIpcError(thrown);
    } finally {
      busy = false;
    }
  }

  $effect(() => {
    if (name) void untrack(search);
  });

  function show(match: FileMatch) {
    onclose();
    if (match.line === null) void pane.open(parentOf(match.path), baseName(match.path));
    else void pane.openDocument(match.path, match.line);
  }

  const inFolder = (path: string) => path.slice(pane.path === '/' ? 1 : pane.path.length + 1);
</script>

<Dialog open title="Search in {pane.path}" {onclose} width="lg">
  <form
    onsubmit={(event) => {
      event.preventDefault();
      void search();
    }}
  >
    <TextField label="Search for" mono bind:value={text} autofocus />
    <Select
      label="In"
      bind:value={where}
      options={[
        { value: 'content', label: 'File contents' },
        { value: 'names', label: 'Names' },
      ]}
    />
    <Button type="submit" variant="primary" loading={busy}>Search</Button>
  </form>
  {#if where === 'content'}
    <div class="options">
      <Checkbox label="Ignore upper and lower case" bind:checked={ignoreCase} />
      <Checkbox label="Regular expression" bind:checked={regex} />
    </div>
  {/if}
  <p class="note">
    Leaves out .git, node_modules and vendor{found && found.length >= 500
      ? '. Only the first 500 results are shown'
      : ''}.
  </p>
  {#if failure}
    <p class="failure" role="alert">{failure.message} {failure.hint ?? ''}</p>
  {:else if found}
    <ul>
      {#each found as match, index (index)}
        <li>
          <button type="button" onclick={() => show(match)}>
            <span class="where">{inFolder(match.path)}{match.line ? `:${match.line}` : ''}</span>
            {#if match.text}<code>{match.text.trim()}</code>{/if}
          </button>
        </li>
      {:else}
        <li>Nothing found.</li>
      {/each}
    </ul>
  {/if}
</Dialog>

<style>
  form {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 160px auto;
    align-items: end;
    gap: var(--s-3);
  }
  .options {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-5);
  }
  .note {
    margin: var(--s-2) 0;
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .failure {
    color: var(--danger);
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li button {
    display: grid;
    width: 100%;
    padding: var(--s-2);
    border: 0;
    border-bottom: var(--border);
    background: none;
    color: var(--text-0);
    text-align: left;
  }
  li button:hover {
    background: var(--bg-3);
  }
  .where {
    overflow-wrap: anywhere;
  }
  code {
    overflow: hidden;
    color: var(--text-1);
    font-size: var(--fs-12);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
