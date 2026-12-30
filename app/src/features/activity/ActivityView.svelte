<script lang="ts">
  import {
    Badge,
    Button,
    ConfirmDialog,
    EmptyState,
    Select,
    Skeleton,
    TextField,
  } from '$lib/design';
  import { type Activity, appCall } from '$lib/ipc';
  import { report, servers } from '$lib/stores/servers.svelte';

  const PAGE = 100;

  let entries = $state<Activity[]>();
  let more = $state(false);
  let text = $state('');
  let server = $state('');
  let clearing = $state(false);

  async function load(before: number | null) {
    try {
      const found = await appCall<Activity[]>({
        do: 'activity',
        server: server || null,
        text,
        before,
      });
      entries = before === null ? found : [...(entries ?? []), ...found];
      more = found.length === PAGE;
    } catch (thrown) {
      report(thrown);
    }
  }

  $effect(() => {
    void [text, server];
    const timer = setTimeout(() => void load(null), 150);
    return () => clearTimeout(timer);
  });

  async function clear() {
    clearing = false;
    try {
      await appCall({ do: 'clear_activity' });
      await load(null);
    } catch (thrown) {
      report(thrown);
    }
  }

  const time = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'medium' });
</script>

<section aria-labelledby="activity-title">
  <header>
    <h1 id="activity-title">Activity</h1>
    <TextField
      label="Search the log"
      hideLabel
      placeholder="Search"
      type="search"
      bind:value={text}
    />
    <Select
      label="Server"
      hideLabel
      bind:value={server}
      options={[
        { value: '', label: 'All servers' },
        ...servers.list.map((entry) => ({ value: entry.id, label: entry.name })),
      ]}
    />
    <Button onclick={() => (clearing = true)} disabled={!entries?.length}>Clear</Button>
  </header>
  <div class="list">
    {#if !entries}
      <Skeleton />
    {:else}
      {#each entries as entry (entry.id)}
        <details>
          <summary>
            <time>{time.format(entry.time * 1000)}</time>
            <span class="server">{entry.name}</span>
            <span class="action">{entry.action}</span>
            {#if entry.exit === null}<Badge tone="warn">Not finished</Badge>
            {:else if entry.exit !== 0}<Badge tone="danger">Exit {entry.exit}</Badge>{/if}
            <span class="millis">{entry.millis} ms</span>
          </summary>
          <pre class="selectable">{entry.command}</pre>
        </details>
      {:else}
        <EmptyState
          message={text || server ? 'Nothing matches.' : 'Nothing has run yet.'}
          detail="Every command VYRON runs on a server is listed here, without passwords and tokens."
        />
      {/each}
      {#if more}
        <Button onclick={() => load(entries?.at(-1)?.id ?? null)}>Show older entries</Button>
      {/if}
    {/if}
  </div>
</section>

<ConfirmDialog
  open={clearing}
  destructive
  title="Clear the activity log?"
  message="All entries on this computer are deleted. This cannot be undone."
  confirmLabel="Clear log"
  onconfirm={clear}
  oncancel={() => (clearing = false)}
/>

<style>
  section {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  header {
    display: grid;
    grid-template-columns: auto minmax(120px, 1fr) minmax(120px, 200px) auto;
    align-items: center;
    gap: var(--s-3);
    padding: var(--s-2) var(--s-5);
    border-bottom: var(--border);
  }
  h1 {
    font-size: var(--fs-14);
  }
  .list {
    flex: 1;
    min-height: 0;
    padding: var(--s-2) var(--s-5);
    overflow-y: auto;
  }
  details {
    border-bottom: var(--border);
  }
  summary {
    display: grid;
    grid-template-columns: 180px minmax(80px, 160px) minmax(0, 1fr) auto auto;
    align-items: center;
    gap: var(--s-3);
    min-height: var(--hit);
    list-style: none;
  }
  .millis,
  time {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .server,
  .action {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .server {
    color: var(--text-1);
  }
  pre {
    max-height: 320px;
    margin: 0 0 var(--s-3);
    padding: var(--s-3);
    overflow: auto;
    border-radius: var(--r-1);
    background: var(--bg-1);
    color: var(--text-1);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  @container main (max-width: 720px) {
    summary {
      grid-template-columns: minmax(80px, 140px) minmax(0, 1fr) auto auto;
    }
    time {
      display: none;
    }
  }
</style>
