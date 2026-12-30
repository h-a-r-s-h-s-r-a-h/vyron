<script lang="ts">
  import { Button, Checkbox, Dialog, ErrorState, Skeleton, TextField } from '$lib/design';
  import { formatBytes, formatTime } from '$lib/format';
  import { type FileProperties, type IpcError, toIpcError } from '$lib/ipc';
  import { baseName, parentOf } from '$lib/paths';
  import type { FilePane } from '$lib/stores/files.svelte';
  import { report } from '$lib/stores/servers.svelte';

  interface Props {
    pane: FilePane;
    path: string;
    onclose: () => void;
  }

  let { pane, path, onclose }: Props = $props();

  let found = $state<FileProperties>();
  let failure = $state<IpcError>();
  let mode = $state('');
  let owner = $state('');
  let recursive = $state(false);
  let busy = $state(false);
  let size = $state<number>();
  let sums = $state<{ sha256: string; md5: string }>();

  const isFolder = $derived(found?.kind.includes('directory') ?? false);
  const bits = $derived(Number.parseInt(mode || '0', 8));

  async function load() {
    try {
      const properties = await pane.call<FileProperties>({ do: 'properties', path });
      found = properties;
      mode = properties.mode.padStart(3, '0');
      owner = `${properties.owner}:${properties.group}`;
    } catch (thrown) {
      failure = toIpcError(thrown);
    }
  }
  $effect(() => void load());

  function flip(bit: number) {
    mode = (bits ^ bit).toString(8).padStart(3, '0');
  }

  async function measure(what: 'size' | 'checksums') {
    busy = true;
    try {
      if (what === 'size') size = await pane.call<number>({ do: 'size', path });
      else sums = await pane.call({ do: 'checksums', path });
    } catch (thrown) {
      report(thrown);
    } finally {
      busy = false;
    }
  }

  async function save() {
    if (!found) return;
    busy = true;
    failure = undefined;
    try {
      const changes = { paths: [path], recursive: recursive && isFolder };
      // The owner first: changing it can clear special permission bits.
      if (owner !== `${found.owner}:${found.group}`)
        await pane.call({ do: 'set_owner', owner, ...changes });
      if (mode !== found.mode.padStart(3, '0') || changes.recursive)
        await pane.call({ do: 'set_mode', mode, ...changes });
      await pane.touched(parentOf(path));
      onclose();
    } catch (thrown) {
      const error = toIpcError(thrown);
      failure = error;
    } finally {
      busy = false;
    }
  }

  const WHO = [
    ['Owner', 6],
    ['Group', 3],
    ['Others', 0],
  ] as const;
  const RIGHTS = [
    ['Read', 4],
    ['Write', 2],
    ['Execute', 1],
  ] as const;
</script>

<Dialog open title="Properties of {baseName(path) || '/'}" {onclose}>
  {#if !found}
    {#if failure}<ErrorState message={failure.message} hint={failure.hint} />{:else}<Skeleton
      />{/if}
  {:else}
    <dl>
      <dt>Path</dt>
      <dd><code class="selectable">{path}</code></dd>
      {#if found.target !== null}
        <dt>Points to</dt>
        <dd><code class="selectable">{found.target}</code></dd>
      {/if}
      <dt>Kind</dt>
      <dd>{found.description || found.kind}</dd>
      <dt>Size</dt>
      <dd>
        {#if !isFolder}{formatBytes(found.size)} ({found.size.toLocaleString()} bytes)
        {:else if size !== undefined}{formatBytes(size)}
        {:else}<Button loading={busy} onclick={() => measure('size')}>Measure</Button>{/if}
      </dd>
      <dt>Changed</dt>
      <dd>{formatTime(found.modified)}</dd>
      <dt>Opened</dt>
      <dd>{formatTime(found.accessed)}</dd>
      {#if !isFolder}
        <dt>Checksums</dt>
        <dd>
          {#if sums}
            <code class="selectable">SHA-256 {sums.sha256}</code><br />
            <code class="selectable">MD5 {sums.md5}</code>
          {:else}
            <Button loading={busy} onclick={() => measure('checksums')}>Compute</Button>
          {/if}
        </dd>
      {/if}
    </dl>
    <fieldset>
      <legend>Permissions</legend>
      <table>
        <tbody>
          {#each WHO as [who, shift] (who)}
            <tr>
              <th scope="row">{who}</th>
              {#each RIGHTS as [right, value] (right)}
                <td>
                  <label>
                    <input
                      type="checkbox"
                      checked={(bits & (value << shift)) !== 0}
                      onchange={() => flip(value << shift)}
                    />
                    <span class="visually-hidden">{who}:</span>
                    {right}
                  </label>
                </td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
      <div class="fields">
        <TextField label="As a number" mono bind:value={mode} />
        <TextField label="Owner and group" mono bind:value={owner} />
      </div>
      {#if isFolder}
        <Checkbox label="Also for everything inside" bind:checked={recursive} />
      {/if}
    </fieldset>
    {#if failure}<p class="failure" role="alert">{failure.message} {failure.hint ?? ''}</p>{/if}
    {#if failure?.code === 'permission_denied' && !pane.root}
      <Button
        onclick={async () => {
          await pane.useSudo(true);
          await save();
        }}
      >
        Retry with sudo
      </Button>
    {/if}
  {/if}
  {#snippet footer()}
    <Button onclick={onclose}>Cancel</Button>
    <Button variant="primary" loading={busy} disabled={!found} onclick={save}>Save</Button>
  {/snippet}
</Dialog>

<style>
  dl {
    display: grid;
    grid-template-columns: 100px minmax(0, 1fr);
    gap: var(--s-2);
    align-items: baseline;
    margin: 0 0 var(--s-5);
  }
  dt {
    color: var(--text-2);
  }
  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  fieldset {
    display: grid;
    gap: var(--s-3);
    margin: 0;
    padding: 0;
    border: 0;
  }
  legend {
    padding: 0 0 var(--s-1);
    font-weight: 600;
  }
  th {
    padding-right: var(--s-5);
    color: var(--text-1);
    font-weight: 400;
    text-align: left;
  }
  label {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    min-height: var(--hit);
    padding-right: var(--s-5);
  }
  .fields {
    display: grid;
    grid-template-columns: 1fr 2fr;
    gap: var(--s-3);
  }
  .failure {
    margin: var(--s-3) 0;
    color: var(--danger);
  }
</style>
