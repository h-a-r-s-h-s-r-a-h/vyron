<script lang="ts">
  import { Button, Checkbox, Dialog, Select, TextField } from '$lib/design';
  import { formatBytes } from '$lib/format';
  import {
    type IpcError,
    type Server,
    serverCall,
    type SyncNames,
    type SyncPlan,
    toIpcError,
  } from '$lib/ipc';
  import { baseName, parentOf } from '$lib/paths';
  import { type FilePane, files, needsSudo } from '$lib/stores/files.svelte';
  import { layout } from '$lib/stores/layout.svelte';
  import { runs } from '$lib/stores/runs.svelte';
  import { servers } from '$lib/stores/servers.svelte';

  import type { Question } from '../workspace/ask';
  import AskDialog from '../workspace/AskDialog.svelte';

  interface Props {
    pane: FilePane;
    server: Server;
    paths: string[];
    onclose: () => void;
  }

  let { pane, server, paths, onclose }: Props = $props();

  const others = $derived(
    servers.connected.filter((other) => other.id !== server.id && !other.read_only),
  );
  let chosen = $state('');
  // svelte-ignore state_referenced_locally
  const folder = parentOf(paths[0] ?? '/');
  let to = $state(folder);
  let sudo = $state(false);
  let mirror = $state(false);
  let plan = $state.raw<SyncPlan>();
  let failure = $state<IpcError>();
  let busy = $state(false);
  let asking = $state.raw<Question>();

  const target = $derived(others.find((other) => other.id === chosen) ?? others[0]);
  const request = $derived({
    folder,
    names: paths.map(baseName),
    root: pane.root,
    to_server: target?.id ?? '',
    to: to.trim(),
    to_root: sudo && !!target && needsSudo(target.id),
    delete: mirror,
  });
  // What was compared is only true for these answers.
  $effect(() => {
    void request;
    plan = undefined;
  });

  async function compare() {
    busy = true;
    failure = undefined;
    try {
      plan = await serverCall<SyncPlan>(server.id, 'sync', { do: 'compare', ...request });
    } catch (thrown) {
      failure = toIpcError(thrown);
    } finally {
      busy = false;
    }
  }

  async function start() {
    // The dialog and what it computes are gone after this.
    const [from, name, wanted] = [server.id, target?.name ?? '', { ...request }];
    onclose();
    const run = await runs.start(from, `Copy to ${name}`, { kind: 'sync', ...wanted });
    layout.openDock('output');
    await run.over;
    files.touched(wanted.to_server, wanted.to);
  }

  function copy() {
    if (!plan || !target) return;
    const { changed, extra } = plan;
    if (!changed.count && !(mirror && extra.count)) return void start();
    asking = {
      title: `Copy to ${request.to} on ${target.name}?`,
      message: [
        changed.count && `${changed.count} files there are replaced. Their old content is lost.`,
        mirror && extra.count && `${extra.count} are moved to the trash there.`,
      ]
        .filter(Boolean)
        .join('\n'),
      confirmLabel: 'Copy',
      destructive: true,
      name: target.name,
      run: () => void start(),
    };
  }
  const nothing = $derived(
    plan && !plan.new.count && !plan.changed.count && !(mirror && plan.extra.count),
  );
</script>

{#snippet names(title: string, list: SyncNames)}
  {#if list.count}
    <details>
      <summary>{title}: {list.count}</summary>
      <ul class="selectable">
        {#each list.names as name (name)}<li>{name.replace(/^\.\//, '')}</li>{/each}
        {#if list.count > list.names.length}<li>…</li>{/if}
      </ul>
    </details>
  {/if}
{/snippet}

<Dialog
  open
  title="Copy {paths.length === 1
    ? baseName(paths[0] ?? '')
    : `${paths.length} items`} to another server"
  {onclose}
>
  {#if !target}
    <p>Connect to the other server first. Read-only servers cannot receive files.</p>
  {:else}
    <form
      id="send"
      onsubmit={(event) => {
        event.preventDefault();
        void compare();
      }}
    >
      <Select
        label="Server"
        value={target.id}
        onchange={(id) => (chosen = id)}
        options={others.map(({ id, name }) => ({ value: id, label: name }))}
      />
      <TextField label="Into the folder" mono bind:value={to} />
      {#if needsSudo(target.id)}
        <Checkbox
          label="Write there with sudo. The files then belong to root"
          bind:checked={sudo}
        />
      {/if}
      <Checkbox label="Move to the trash there what is not here" bind:checked={mirror} />
    </form>
    <p class="note">
      The files go through this computer. Neither server gets a login for the other one.
    </p>
  {/if}
  {#if failure}
    <p class="failure" role="alert">{failure.message} {failure.hint ?? ''}</p>
    {#if failure.detail}<pre class="selectable">{failure.detail}</pre>{/if}
  {/if}
  {#if plan}
    <div role="status">
      <p>
        {nothing
          ? 'Everything is the same there already.'
          : `${formatBytes(plan.bytes)} to copy. ${plan.same} files are the same already.`}
      </p>
      {@render names('New', plan.new)}
      {@render names('Replaced', plan.changed)}
      {@render names(mirror ? 'To the trash' : 'Only there, they stay', plan.extra)}
      {#if plan.odd}
        <p class="warn">{plan.odd} have a line break in their name and are left out.</p>
      {/if}
    </div>
  {/if}
  {#snippet footer()}
    <Button onclick={onclose}>Cancel</Button>
    <Button
      type="submit"
      form="send"
      variant={plan ? 'secondary' : 'primary'}
      loading={busy}
      disabled={!target || !to.trim().startsWith('/')}
    >
      Compare
    </Button>
    {#if plan}
      <Button variant="primary" disabled={nothing ?? true} onclick={copy}>Copy</Button>
    {/if}
  {/snippet}
</Dialog>
{#if target}
  <AskDialog server={target} question={asking} onclose={() => (asking = undefined)} />
{/if}

<style>
  form {
    display: grid;
    gap: var(--s-3);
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
  pre {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font-size: var(--fs-12);
  }
  ul {
    max-height: 180px;
    margin: var(--s-2) 0;
    padding-left: var(--s-4);
    overflow-y: auto;
    list-style: none;
    font-size: var(--fs-12);
    overflow-wrap: anywhere;
  }
  summary {
    min-height: var(--hit);
    align-content: center;
  }
</style>
