<script lang="ts">
  import Plus from '@lucide/svelte/icons/plus';

  import { Badge, Button, StatusDot, TextField, connectionLabel } from '$lib/design';
  import { layout } from '$lib/stores/layout.svelte';
  import { servers } from '$lib/stores/servers.svelte';

  let search = $state('');
  const found = $derived.by(() => {
    const words = search.toLowerCase().split(/\s+/).filter(Boolean);
    return servers.list.filter((server) => {
      const text = [server.name, server.host, server.group, ...server.tags].join(' ').toLowerCase();
      return words.every((word) => text.includes(word));
    });
  });
</script>

<section aria-labelledby="home-title">
  <header>
    <h1 id="home-title">All servers</h1>
    <TextField
      label="Search servers"
      hideLabel
      type="search"
      placeholder="Search by name, address, group or tag"
      bind:value={search}
    />
    <Button onclick={() => (servers.managingLogins = true)}>Saved logins</Button>
    <Button onclick={() => (servers.importing = true)}>Import</Button>
    <Button variant="primary" onclick={() => servers.add()}><Plus size={14} /> Add server</Button>
  </header>
  <div class="grid">
    {#each found as server (server.id)}
      {const status = $derived(servers.status(server.id))}
      <article class={{ production: server.production }}>
        <div class="top">
          <StatusDot state={status.state} />
          <button type="button" class="name" onclick={() => layout.openServer(server.id)}>
            {server.name}
          </button>
          {#if server.production}<Badge tone="prod">PROD</Badge>{/if}
        </div>
        <p class="address">{server.host}</p>
        <p class="state">{connectionLabel(status.state)}</p>
        <div class="bottom">
          {#if status.state === 'disconnected' || status.state === 'failed'}
            <Button onclick={() => servers.connect(server.id)}>Connect</Button>
          {:else}
            <Button onclick={() => layout.openServer(server.id)}>Open</Button>
          {/if}
          {#each server.tags as tag (tag)}<Badge>{tag}</Badge>{/each}
        </div>
      </article>
    {:else}
      <p class="none">No server matches “{search}”.</p>
    {/each}
  </div>
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  header {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    padding: var(--s-2) var(--s-5);
    border-bottom: var(--border);
  }
  header :global(.field) {
    flex: 1;
    min-width: 100px;
    max-width: 420px;
    margin-inline: var(--s-3) auto;
  }
  h1 {
    font-size: var(--fs-14);
    white-space: nowrap;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    align-content: start;
    gap: var(--s-3);
    flex: 1;
    min-height: 0;
    padding: var(--s-5);
    overflow-y: auto;
  }
  article {
    display: grid;
    gap: var(--s-2);
    min-width: 0;
    padding: var(--s-4);
    border: var(--border);
    border-radius: var(--r-2);
    background: var(--bg-1);
  }
  article.production {
    border-top: 3px solid var(--danger);
  }
  .top,
  .bottom {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2);
    min-width: 0;
  }
  .top {
    flex-wrap: nowrap;
  }
  .name {
    flex: 1;
    min-width: 0;
    min-height: var(--hit);
    padding: 0;
    overflow: hidden;
    border: 0;
    background: none;
    color: var(--text-0);
    font-size: var(--fs-14);
    font-weight: 600;
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .name:hover {
    color: var(--accent-text);
  }
  .address {
    overflow: hidden;
    color: var(--text-1);
    font-family: var(--font-mono);
    font-size: var(--fs-12);
    text-overflow: ellipsis;
  }
  .state,
  .none {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
</style>
