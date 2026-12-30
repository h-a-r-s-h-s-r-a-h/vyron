<script lang="ts">
  import Plus from '@lucide/svelte/icons/plus';
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';

  import { Badge, Button, StatusDot, TextField, connectionLabel } from '$lib/design';
  import { metrics } from '$lib/stores/metrics.svelte';
  import { docker } from '$lib/stores/docker.svelte';
  import { layout } from '$lib/stores/layout.svelte';
  import { servers } from '$lib/stores/servers.svelte';

  import Chips from '../metrics/Chips.svelte';
  import { attention } from './attention';

  const urgent = $derived(
    servers.list
      .flatMap((server) =>
        attention(
          server,
          servers.status(server.id),
          servers.spikes.filter((spike) => spike.server === server.id),
          metrics.sample(server.id),
          metrics.facts(server.id),
          docker.problems(server.id),
        ),
      )
      .sort((a, b) => Number(b.urgent) - Number(a.urgent)),
  );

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
  <div class="content">
    {#if urgent.length}
      <section class="attention" aria-labelledby="attention-title">
        <h2 id="attention-title">Needs attention</h2>
        <ul>
          {#each urgent as item (`${item.server.id} ${item.text}`)}
            <li>
              <button type="button" onclick={() => layout.openServer(item.server.id, item.tab)}>
                <TriangleAlert size={14} class={item.urgent ? 'urgent' : ''} />
                <b>{item.server.name}</b>
                <span>{item.text}</span>
              </button>
            </li>
          {/each}
        </ul>
      </section>
    {/if}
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
          <div class="state">
            {#if status.state === 'connected' && metrics.sample(server.id)}
              <Chips server={server.id} />
            {:else}{connectionLabel(status.state)}{/if}
          </div>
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
  .content {
    flex: 1;
    min-height: 0;
    padding: var(--s-5);
    overflow-y: auto;
  }
  .attention {
    height: auto;
    margin-bottom: var(--s-5);
  }
  h2 {
    margin-bottom: var(--s-1);
    font-size: var(--fs-13);
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li button {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    width: 100%;
    min-height: var(--hit);
    padding: 0;
    border: 0;
    background: none;
    color: var(--text-0);
    text-align: left;
  }
  li button:hover b {
    color: var(--accent-text);
  }
  li span {
    min-width: 0;
    overflow: hidden;
    color: var(--text-1);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  li :global(svg) {
    flex: none;
    color: var(--warn);
  }
  li :global(svg.urgent) {
    color: var(--danger);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    align-content: start;
    gap: var(--s-3);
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
