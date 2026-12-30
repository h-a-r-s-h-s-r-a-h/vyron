<script lang="ts">
  import { untrack } from 'svelte';

  import { Button, Checkbox, Dialog, Select, TextArea, TextField } from '$lib/design';
  import { appCall, type IpcError, type Snippet, toIpcError } from '$lib/ipc';
  import { servers } from '$lib/stores/servers.svelte';
  import { snippets } from '$lib/stores/snippets.svelte';

  interface Props {
    snippet: Snippet;
  }

  let { snippet }: Props = $props();

  let draft = $state(untrack(() => ({ ...snippet })));
  let busy = $state(false);
  let failure = $state<IpcError>();
  const close = () => (snippets.editing = undefined);

  async function save() {
    busy = true;
    failure = undefined;
    try {
      await appCall<string>({ do: 'save_snippet', snippet: $state.snapshot(draft) });
      await servers.load();
      close();
    } catch (thrown) {
      failure = toIpcError(thrown);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog open title={snippet.id ? `Edit ${snippet.name}` : 'New snippet'} onclose={close}>
  <form
    id="snippet-form"
    onsubmit={(event) => {
      event.preventDefault();
      void save();
    }}
  >
    <TextField label="Name" bind:value={draft.name} />
    <TextArea
      label="Command"
      mono
      rows={5}
      bind:value={draft.script}
      hint={'{{name}} is filled in when it runs, {{name=value}} proposes a value, {{files}} are the files chosen in Files. Write no quotes around them.'}
    />
    <TextField label="Description" bind:value={draft.description} />
    <div class="pair">
      <Select
        label="For"
        value={draft.server ?? ''}
        onchange={(id) => (draft.server = id || null)}
        options={[
          { value: '', label: 'All servers' },
          ...servers.list.map((server) => ({ value: server.id, label: server.name })),
        ]}
      />
      <TextField label="Folder" mono placeholder="home folder" bind:value={draft.folder} />
    </div>
    <div>
      <Checkbox label="Run with sudo" bind:checked={draft.root} />
      <p class="note">
        {draft.root
          ? 'Runs without a terminal, so it cannot ask anything.'
          : 'Runs in a terminal with your login shell.'}
      </p>
    </div>
  </form>
  {#if failure}
    <p class="failure" role="alert">{failure.message} {failure.hint ?? ''}</p>
  {/if}
  {#snippet footer()}
    <Button onclick={close}>Cancel</Button>
    <Button type="submit" form="snippet-form" variant="primary" loading={busy}>Save</Button>
  {/snippet}
</Dialog>

<style>
  form {
    display: grid;
    gap: var(--s-4);
  }
  .pair {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--s-4);
  }
  .note {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .failure {
    margin-top: var(--s-4);
    color: var(--danger);
  }
</style>
