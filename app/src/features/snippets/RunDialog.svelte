<script lang="ts">
  import { untrack } from 'svelte';

  import { Button, Checkbox, Dialog, EmptyState, Select, TextField, toasts } from '$lib/design';
  import { type Server, serverCall } from '$lib/ipc';
  import { FILES, looksSecret, placeholders } from '$lib/snippets';
  import { report, servers } from '$lib/stores/servers.svelte';
  import { type Asked, snippets } from '$lib/stores/snippets.svelte';
  import { layout } from '$lib/stores/layout.svelte';
  import { panes } from '$lib/stores/terminal-layout';
  import { terminals } from '$lib/stores/terminals.svelte';

  interface Props {
    asked: Asked;
  }

  let { asked }: Props = $props();

  /** Snippets that fit the server and the files. */
  const choices = $derived(
    servers.snippets.filter(
      (snippet) =>
        (!asked.server || !snippet.server || snippet.server === asked.server) &&
        (!asked.files?.length ||
          placeholders(snippet.script).some((entry) => entry.name === FILES)),
    ),
  );
  let id = $state(untrack(() => asked.snippet?.id ?? choices[0]?.id ?? ''));
  const snippet = $derived(asked.snippet ?? choices.find((entry) => entry.id === id));

  const possible = $derived(
    servers.connected.filter(
      (server) => !server.read_only && (!snippet?.server || snippet.server === server.id),
    ),
  );
  let picked = $state<string[]>(
    untrack(() => {
      const only = asked.server ?? asked.snippet?.server ?? undefined;
      if (only) return [only];
      const [first] = servers.connected;
      return first && servers.connected.length === 1 ? [first.id] : [];
    }),
  );
  const chosen = $derived(possible.filter((server) => picked.includes(server.id)));

  let typed = $state<Record<string, string>>({});
  const fields = $derived(
    placeholders(snippet?.script ?? '').filter(
      (entry) => entry.name !== FILES || !asked.files?.length,
    ),
  );
  const own = (server: Server, name: string) =>
    server.variables.find((variable) => variable.name === name)?.value;
  /** What stands there when nothing is typed. */
  function proposal(name: string, fallback: string | undefined): string | undefined {
    const values = chosen.map((server) => own(server, name) ?? fallback);
    const [first] = values;
    if (!values.length || values.some((value) => value === undefined)) return undefined;
    return values.every((value) => value === first) ? first : 'from each server';
  }
  const missing = $derived(
    fields.filter((entry) => !typed[entry.name] && proposal(entry.name, entry.fallback) == null),
  );
  const ready = $derived(!!snippet && chosen.length > 0 && missing.length === 0);
  const close = () => (snippets.asking = undefined);

  function run() {
    if (!snippet || !ready) return;
    void snippets.run(snippet, chosen, $state.snapshot(typed), asked.files ?? []);
    close();
  }

  async function expanded(server: Server): Promise<string | undefined> {
    const values = Object.fromEntries(Object.entries(typed).filter(([, value]) => value));
    try {
      return await serverCall<string>(server.id, 'snippets', {
        do: 'expand',
        snippet,
        values,
        files: asked.files ?? [],
      });
    } catch (thrown) {
      report(thrown);
      return undefined;
    }
  }

  async function copy() {
    const text = chosen[0] && (await expanded(chosen[0]));
    if (!text) return;
    await navigator.clipboard.writeText(text);
    toasts.ok('Copied the command.');
  }

  /** The user still presses Enter. */
  async function insert() {
    const [server] = chosen;
    const text = server && (await expanded(server));
    if (!server || !text) return;
    close();
    const terminal = terminals.lastOn(server.id) ?? (await terminals.open(server.id));
    const tab = terminals.tabs.find((entry) => panes(entry.tree).includes(terminal));
    if (tab) terminals.show(tab);
    layout.openDock('terminal');
    terminal.paste(text);
  }
</script>

<Dialog
  open
  title={asked.snippet ? `Run ${asked.snippet.name}` : 'Run a snippet'}
  onclose={close}
  width="lg"
>
  {#if !snippet}
    <EmptyState
      message={asked.files?.length ? 'No snippet works on files yet.' : 'No snippet fits here yet.'}
      detail={asked.files?.length
        ? 'Write {{files}} in the command of a snippet where the paths should stand.'
        : 'Save a command under Snippets first.'}
    >
      {#snippet action()}
        <Button
          variant="primary"
          onclick={() => {
            close();
            snippets.create();
          }}
        >
          New snippet
        </Button>
      {/snippet}
    </EmptyState>
  {:else}
    <form
      id="run-form"
      onsubmit={(event) => {
        event.preventDefault();
        run();
      }}
    >
      {#if !asked.snippet}
        <Select
          label="Snippet"
          bind:value={id}
          options={choices.map((entry) => ({ value: entry.id, label: entry.name }))}
        />
      {/if}
      <pre class="selectable" data-scroll-x>{snippet.script}</pre>
      {#if asked.files?.length}
        <p class="note">
          For {asked.files.length === 1 ? asked.files[0] : `${asked.files.length} files`}
        </p>
      {/if}
      {#if fields.length}
        <div class="fields">
          {#each fields as field (field.name)}
            <TextField
              label={field.name}
              mono
              type={looksSecret(field.name) ? 'password' : 'text'}
              autocomplete="off"
              placeholder={proposal(field.name, field.fallback) ?? ''}
              bind:value={() => typed[field.name] ?? '', (value) => (typed[field.name] = value)}
            />
          {/each}
        </div>
      {/if}
      {#if !asked.server}
        <fieldset>
          <legend>On</legend>
          {#each possible as server (server.id)}
            <Checkbox
              label={server.name}
              bind:checked={
                () => picked.includes(server.id),
                (on) =>
                  (picked = on
                    ? [...picked, server.id]
                    : picked.filter((entry) => entry !== server.id))
              }
            />
          {:else}
            <p class="note">No connected server fits. Connect one first.</p>
          {/each}
        </fieldset>
      {/if}
      {#if snippet.root || chosen.some((server) => server.production)}
        <p class="warning">
          This runs{snippet.root ? ' with sudo' : ''} on {chosen
            .map((server) => server.name + (server.production ? ' (production)' : ''))
            .join(', ') || 'the servers you choose'}.
        </p>
      {/if}
    </form>
  {/if}
  {#snippet footer()}
    {#if snippet}
      <Button disabled={!ready || chosen.length !== 1} onclick={copy}>Copy command</Button>
      <Button disabled={!ready || chosen.length !== 1 || snippet.root} onclick={insert}>
        Put into the terminal
      </Button>
    {/if}
    <Button onclick={close}>Cancel</Button>
    {#if snippet}
      <Button type="submit" form="run-form" variant="primary" disabled={!ready}>
        {chosen.length > 1 ? `Run on ${chosen.length} servers` : 'Run'}
      </Button>
    {/if}
  {/snippet}
</Dialog>

<style>
  form {
    display: grid;
    gap: var(--s-4);
  }
  pre {
    max-height: 160px;
    margin: 0;
    padding: var(--s-3);
    overflow: auto;
    border-radius: var(--r-1);
    background: var(--bg-0);
    font-size: var(--fs-12);
  }
  .fields {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: var(--s-3);
  }
  fieldset {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2) var(--s-4);
    margin: 0;
    padding: 0;
    border: 0;
  }
  legend {
    margin-bottom: var(--s-2);
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .note {
    color: var(--text-2);
    overflow-wrap: anywhere;
  }
  .warning {
    color: var(--warn);
  }
</style>
