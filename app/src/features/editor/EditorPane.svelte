<script lang="ts">
  import { untrack } from 'svelte';

  import { Button, Checkbox, Dialog, EmptyState, ErrorState, toasts } from '$lib/design';
  import { formatBytes, formatTime } from '$lib/format';
  import { isComposeFile } from '$lib/docker';
  import { type FileVersion, serverCall } from '$lib/ipc';
  import { docker } from '$lib/stores/docker.svelte';
  import type { OpenDocument } from '$lib/stores/documents.svelte';
  import { reloadWeb, WEB_NAMES } from '$lib/web';
  import { projects } from '$lib/stores/projects.svelte';
  import { report } from '$lib/stores/servers.svelte';
  import { preferences } from '$lib/stores/settings.svelte';

  import CompareDialog from './CompareDialog.svelte';
  import Editor from './Editor.svelte';

  interface Props {
    document: OpenDocument;
    ondownload: () => void;
  }

  let { document, ondownload }: Props = $props();

  let wrap = $state(untrack(() => preferences.current?.editor_word_wrap ?? false));
  let comparing = $state(false);
  let versions = $state<FileVersion[]>();
  let older = $state<{ time: number; text: string }>();

  /** What Docker says against the text; saving waits for a decision. */
  let complaint = $state<string>();

  /** Asks Docker about a compose file. No answer is no reason against saving. */
  async function check(): Promise<string | undefined> {
    if (!isComposeFile(document.path) || !docker.list(document.server)) return undefined;
    try {
      const said = await docker.call<string | null>(document.server, {
        do: 'validate',
        path: document.path,
        text: document.text(),
      });
      return said ?? undefined;
    } catch {
      return undefined;
    }
  }

  async function save(overwrite = false, checked = false, test = true) {
    complaint = checked ? undefined : await check();
    if (complaint) return;
    if (await document.save(overwrite, test)) {
      comparing = false;
      const project = projects.ofEnv(document.server, document.path);
      if (project)
        toasts.ok(`${document.name} saved.`, {
          hint: `${project.name} uses the new values after a restart.`,
          action: { label: 'Restart now', run: () => projects.restart(project) },
          duration: 15_000,
        });
      else if (document.tested) {
        const kind = document.tested;
        toasts.ok(`${document.name} saved. The test found no mistake.`, {
          hint: `${WEB_NAMES[kind]} uses it after a reload.`,
          action: { label: 'Reload now', run: () => void reloadWeb(document.server, kind) },
          duration: 15_000,
        });
      } else toasts.ok(`${document.name} saved.`);
    }
  }

  async function showVersions() {
    try {
      versions = await serverCall<FileVersion[]>(document.server, 'files', {
        do: 'versions',
        path: document.path,
      });
    } catch (thrown) {
      report(thrown);
    }
  }

  async function showVersion(version: FileVersion) {
    try {
      const text = await serverCall<string>(document.server, 'files', {
        do: 'version_text',
        id: version.id,
      });
      versions = undefined;
      older = { time: version.time, text };
    } catch (thrown) {
      report(thrown);
    }
  }
</script>

{#if document.failure}
  <ErrorState message={document.failure}>
    {#snippet action()}
      {#if document.missing}
        <Button variant="primary" onclick={() => document.create()}>Create the file</Button>
      {/if}
      <Button onclick={() => document.load()}>Try again</Button>
    {/snippet}
  </ErrorState>
{:else if document.saved?.binary}
  <EmptyState
    message="{document.name} is not a text file."
    detail={formatBytes(document.saved.size)}
  >
    {#snippet action()}<Button variant="primary" onclick={ondownload}>Download</Button>{/snippet}
  </EmptyState>
{:else}
  <div class="pane">
    <div class="bar">
      <code class="path selectable">{document.path}</code>
      {#if document.root}<span class="note">with sudo</span>{/if}
      {#if document.isEnv}
        <Checkbox label="Mask values" bind:checked={document.maskValues} />
      {/if}
      <Checkbox label="Wrap" bind:checked={wrap} />
      <Button variant="ghost" onclick={showVersions}>Earlier versions</Button>
      <Button
        variant="primary"
        disabled={!document.dirty || document.readOnly}
        loading={document.saving}
        onclick={() => save()}
      >
        Save
      </Button>
    </div>
    {#if document.saved?.truncated || (document.saved && document.readOnly)}
      <p class="warning">
        This file is {formatBytes(document.saved.size)}, so it opens read-only{document.saved
          .truncated
          ? ', and only its beginning is shown'
          : ''}.
      </p>
    {/if}
    {#if complaint}
      <div class="warning" role="alert">
        <span class="selectable">Not saved, because Docker does not accept it: {complaint}</span>
        <Button onclick={() => (complaint = undefined)}>Edit</Button>
        <Button variant="danger" onclick={() => save(false, true)}>Save anyway</Button>
      </div>
    {/if}
    {#if document.refused}
      <div class="warning" role="alert">
        <span class="selectable">
          The old content was put back. {document.refused}
        </span>
        <Button onclick={() => (document.refused = undefined)}>Edit</Button>
        <Button variant="danger" onclick={() => save(false, true, false)}>Save anyway</Button>
      </div>
    {/if}
    {#if document.theirs && !comparing}
      <div class="warning" role="alert">
        <span>Somebody changed this file on the server after you opened it.</span>
        <Button onclick={() => (comparing = true)}>Compare</Button>
        <Button onclick={() => document.takeTheirs()}>Reload theirs</Button>
        <Button variant="danger" onclick={() => save(true)}>Overwrite with mine</Button>
      </div>
    {/if}
    <div class="text">
      <Editor {document} {wrap} onsave={() => void save()} />
    </div>
  </div>
{/if}

{#if comparing && document.theirs}
  <CompareDialog
    title="Changes to {document.name}"
    left={{ label: 'On the server now', text: document.theirs.text }}
    right={{ label: 'Yours', text: document.text() }}
    mask={document.maskValues}
    confirmLabel="Overwrite with mine"
    onconfirm={() => save(true)}
    onclose={() => (comparing = false)}
  />
{/if}

{#if versions}
  <Dialog
    open
    title="Earlier versions of {document.name}"
    onclose={() => (versions = undefined)}
    width="sm"
  >
    {#each versions as version (version.id)}
      <div class="version">
        <span>{formatTime(version.time)}</span>
        <span class="note">{formatBytes(version.size)}</span>
        <Button onclick={() => showVersion(version)}>Compare</Button>
      </div>
    {:else}
      <p>
        None yet. VYRON keeps the previous version each time you save, encrypted on this computer.
      </p>
    {/each}
  </Dialog>
{/if}

{#if older}
  <CompareDialog
    title="{document.name}, {formatTime(older.time)}"
    left={{ label: 'Earlier version', text: older.text }}
    right={{ label: 'Now', text: document.text() }}
    mask={document.maskValues}
    confirmLabel="Put this version into the editor"
    onconfirm={() => {
      if (older) document.restore(older.text);
      older = undefined;
    }}
    onclose={() => (older = undefined)}
  />
{/if}

<style>
  .pane {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }
  .bar {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    padding: var(--s-1) var(--s-3);
    border-bottom: var(--border);
  }
  .path {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--text-1);
    font-size: var(--fs-12);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .note {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .warning {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
    padding: var(--s-2) var(--s-3);
    background: var(--warn-soft);
    color: var(--warn);
  }
  .text {
    flex: 1;
    min-height: 0;
  }
  .version {
    display: grid;
    grid-template-columns: 1fr auto auto;
    align-items: center;
    gap: var(--s-3);
    padding: var(--s-1) 0;
    border-bottom: var(--border);
  }
</style>
