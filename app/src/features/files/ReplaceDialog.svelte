<script lang="ts">
  import { Button, Checkbox, Dialog, TextField, toasts } from '$lib/design';
  import {
    type IpcError,
    type IpcErrorShape,
    type ReplacePreview,
    type Server,
    toIpcError,
  } from '$lib/ipc';
  import type { FilePane } from '$lib/stores/files.svelte';

  interface Props {
    pane: FilePane;
    server: Server;
    onclose: () => void;
  }

  let { pane, server, onclose }: Props = $props();

  type What = { text: string; with: string; ignore_case: boolean };
  let text = $state('');
  let to = $state('');
  let ignoreCase = $state(false);
  /** What the preview was made for; the fields may have changed since. */
  let shown = $state.raw<{ what: What; preview: ReplacePreview }>();
  let left = $state.raw<string[]>([]);
  let failure = $state<IpcError>();
  let failed = $state.raw<{ path: string; error: IpcErrorShape | null }[]>([]);
  let busy = $state(false);

  const chosen = $derived(shown?.preview.files.filter((file) => !left.includes(file.path)) ?? []);
  const places = $derived(chosen.reduce((sum, file) => sum + file.count, 0));
  const inFolder = (path: string) => path.slice(pane.path === '/' ? 1 : pane.path.length + 1);

  async function work(action: () => Promise<void>) {
    busy = true;
    failure = undefined;
    failed = [];
    try {
      await action();
    } catch (thrown) {
      failure = toIpcError(thrown);
    } finally {
      busy = false;
    }
  }
  const look = () =>
    work(async () => {
      const what = { text, with: to, ignore_case: ignoreCase };
      const preview = await pane.call<ReplacePreview>({
        do: 'replace_preview',
        path: pane.path,
        ...what,
      });
      shown = { what, preview };
      left = [];
    });
  const replace = () =>
    work(async () => {
      if (!shown) return;
      const done = await pane.call<typeof failed>({
        do: 'replace',
        files: chosen.map(({ path, version }) => ({ path, version })),
        ...shown.what,
      });
      failed = done.filter((file) => file.error);
      const good = done.length - failed.length;
      toasts.ok(
        `Changed ${good} ${good === 1 ? 'file' : 'files'}. The old versions are in their history.`,
      );
      for (const document of pane.documents)
        if (!document.dirty && done.some((file) => file.path === document.path && !file.error))
          void document.load();
      await pane.refresh();
      if (failed.length) shown = undefined;
      else onclose();
    });
</script>

<Dialog open title="Find and replace in {pane.path}" {onclose} width="xl">
  <form
    id="replace"
    onsubmit={(event) => {
      event.preventDefault();
      void look();
    }}
  >
    <TextField label="Find" mono bind:value={text} autofocus />
    <TextField label="Replace with" mono bind:value={to} />
    <Button type="submit" loading={busy && !shown} disabled={!text}>Show the changes</Button>
  </form>
  <Checkbox label="Ignore upper and lower case" bind:checked={ignoreCase} />
  <p class="note">
    Leaves out .git, node_modules and vendor, and files over 10 MB. Nothing changes until you agree.
  </p>
  {#if failure}
    <p class="failure" role="alert">{failure.message} {failure.hint ?? ''}</p>
  {/if}
  {#each failed as file (file.path)}
    <p class="failure" role="alert">{file.path}: {file.error?.message} {file.error?.hint ?? ''}</p>
  {/each}
  {#if shown}
    {#if shown.preview.more}
      <p class="warn">There are more files. These are the first 300; repeat it afterwards.</p>
    {/if}
    <ul>
      {#each shown.preview.files as file (file.path)}
        <li>
          <div class="file">
            <Checkbox
              label={inFolder(file.path)}
              checked={!left.includes(file.path)}
              onchange={() =>
                (left = left.includes(file.path)
                  ? left.filter((path) => path !== file.path)
                  : [...left, file.path])}
            />
            <span class="note">{file.count}</span>
          </div>
          {#each file.changes as change (change.line)}
            <div class="change selectable">
              <span class="note">{change.line}</span>
              <div>
                <code class="old"><span aria-label="Before">−</span> {change.before}</code>
                <code class="new"><span aria-label="After">+</span> {change.after}</code>
              </div>
            </div>
          {/each}
        </li>
      {:else}
        <li>Nothing found.</li>
      {/each}
    </ul>
  {/if}
  {#snippet footer()}
    <Button onclick={onclose}>Close</Button>
    <Button
      variant="primary"
      disabled={!chosen.length || server.read_only}
      loading={busy && !!shown}
      onclick={replace}
    >
      {chosen.length
        ? `Replace ${places} in ${chosen.length} ${chosen.length === 1 ? 'file' : 'files'} on ${server.name}`
        : 'Replace'}
    </Button>
  {/snippet}
</Dialog>

<style>
  form {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr)) auto;
    align-items: end;
    gap: var(--s-3);
    margin-bottom: var(--s-2);
  }
  .note {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .failure {
    color: var(--danger);
  }
  .warn {
    color: var(--warn);
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    padding: var(--s-2) 0;
    border-top: var(--border);
  }
  .file {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
    overflow-wrap: anywhere;
  }
  .change {
    display: grid;
    grid-template-columns: 48px minmax(0, 1fr);
    margin-bottom: var(--s-2);
  }
  code {
    display: block;
    padding: 0 var(--s-2);
    font-size: var(--fs-12);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .old {
    color: var(--danger);
  }
  .new {
    color: var(--ok);
  }
</style>
