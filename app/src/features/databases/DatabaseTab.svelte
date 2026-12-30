<script lang="ts">
  import { untrack } from 'svelte';

  import { Button, EmptyState, ErrorState, Skeleton } from '$lib/design';
  import { entriesOf } from '$lib/databases';
  import type { Probe, Server } from '$lib/ipc';
  import { databases } from '$lib/stores/databases.svelte';
  import { docker } from '$lib/stores/docker.svelte';

  import type { Question } from '../workspace/ask';
  import AskDialog from '../workspace/AskDialog.svelte';
  import DatabaseView from './DatabaseView.svelte';
  import LoginDialog from './LoginDialog.svelte';

  interface Props {
    server: Server;
    probe: Probe;
  }

  let { server, probe }: Props = $props();

  let picked = $state<string>();
  let adding = $state(false);
  let asking = $state.raw<Question>();

  const list = $derived(databases.list(server.id));
  const error = $derived(databases.error(server.id));
  const entries = $derived(list ? entriesOf(list) : []);
  const shown = $derived(entries.find((entry) => entry.key === picked) ?? entries[0]);
  const place = $derived(docker.place(server.id));
  const maySudo = $derived(probe.uid !== 0 && server.sudo.kind !== 'none' && !place.root);

  $effect(() => {
    const { id } = server;
    void untrack(() => databases.read(id));
  });
</script>

<div class="tab">
  {#if error && !list}
    <ErrorState message={error.message} hint={error.hint} detail={error.detail}>
      {#snippet action()}
        <Button onclick={() => databases.read(server.id)}>Try again</Button>
      {/snippet}
    </ErrorState>
  {:else if !list}
    <div class="wait"><Skeleton rows={6} label="Looking for databases" /></div>
  {:else}
    <nav aria-label="Databases of {server.name}">
      <ul>
        {#each entries as entry (entry.key)}
          <li>
            <button
              type="button"
              aria-current={entry === shown}
              onclick={() => (picked = entry.key)}
            >
              <span class="name">{entry.database.name}</span>
              <span class="kind">
                {entry.database.container
                  ? 'Container'
                  : `${entry.database.host}:${entry.database.port}`}
              </span>
            </button>
          </li>
        {/each}
      </ul>
      {#if list.refused}
        <div class="notice">
          <p>Containers could not be looked at.</p>
          {#if maySudo}
            <Button
              onclick={async () => {
                await docker.choose(server.id, { root: true });
                await databases.read(server.id);
              }}
            >
              Use sudo for them
            </Button>
          {/if}
        </div>
      {/if}
      {#each list.open as window (window.id)}
        <div class="notice">
          <p>Adminer runs for {window.title}.</p>
          <Button onclick={() => databases.close(server.id, window.id)}>Stop Adminer</Button>
        </div>
      {/each}
      <div class="foot">
        <Button onclick={() => (adding = true)}>Add</Button>
        <Button onclick={() => databases.read(server.id)}>Look again</Button>
      </div>
    </nav>
    {#if shown}
      {#key shown.key}
        <DatabaseView {server} {probe} entry={shown} ask={(question) => (asking = question)} />
      {/key}
    {:else}
      <EmptyState
        message="No database was found."
        detail="VYRON looks for MySQL, MariaDB, PostgreSQL, MongoDB and Redis on their usual ports and in containers. Add one that is somewhere else."
      />
    {/if}
  {/if}
</div>

{#if adding}
  <LoginDialog {server} {probe} database={undefined} onclose={() => (adding = false)} />
{/if}
<AskDialog {server} question={asking} onclose={() => (asking = undefined)} />

<style>
  .tab {
    display: flex;
    height: 100%;
    min-height: 0;
  }
  .tab > :global(.empty) {
    flex: 1;
  }
  .wait {
    flex: 1;
    padding: var(--s-5);
  }
  nav {
    display: flex;
    flex: none;
    flex-direction: column;
    width: clamp(176px, 22%, 280px);
    border-right: var(--border);
  }
  ul {
    flex: 1;
    min-height: 0;
    margin: 0;
    padding: var(--s-2);
    overflow-y: auto;
    list-style: none;
  }
  li button {
    display: grid;
    width: 100%;
    padding: var(--s-2) var(--s-3);
    border: 0;
    border-radius: var(--r-1);
    background: none;
    color: var(--text-0);
    text-align: left;
  }
  li button:hover {
    background: var(--bg-2);
  }
  li button[aria-current='true'] {
    background: var(--bg-3);
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .kind,
  .notice {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .notice {
    display: grid;
    gap: var(--s-2);
    padding: var(--s-3);
    border-top: var(--border);
  }
  .foot {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
    padding: var(--s-3);
    border-top: var(--border);
  }
</style>
