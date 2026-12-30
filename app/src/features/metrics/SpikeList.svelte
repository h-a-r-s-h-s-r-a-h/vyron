<script lang="ts">
  import { untrack } from 'svelte';

  import ChevronRight from '@lucide/svelte/icons/chevron-right';

  import { Badge, Button, ConfirmDialog } from '$lib/design';
  import { formatBytes, formatTime } from '$lib/format';
  import { type Server, serverCall, type Spike, type SpikeDetail } from '$lib/ipc';
  import { formatPercent, spikeLength, spikeTitle } from '$lib/metrics';
  import { report } from '$lib/stores/servers.svelte';

  interface Props {
    server: Server;
    spikes: Spike[];
    onchange: () => void;
  }

  let { server, spikes, onchange }: Props = $props();

  const FEW = 5;
  let open = $state<number>();
  let detail = $state.raw<SpikeDetail | null>();
  let all = $state(false);
  let clearing = $state(false);
  const shown = $derived(all ? spikes : spikes.slice(0, FEW));

  async function toggle(id: number) {
    if (open === id) {
      open = undefined;
      return;
    }
    open = id;
    detail = undefined;
    try {
      const found = await serverCall<SpikeDetail | null>(server.id, 'metrics', { do: 'spike', id });
      if (untrack(() => open) === id) detail = found;
    } catch (thrown) {
      report(thrown);
    }
  }

  async function clear() {
    clearing = false;
    try {
      await serverCall(server.id, 'metrics', { do: 'clear_spikes' });
      onchange();
    } catch (thrown) {
      report(thrown);
    }
  }
</script>

<section aria-labelledby="spikes-title">
  <header>
    <h2 id="spikes-title">Spikes</h2>
    {#if spikes.length}<Button variant="ghost" onclick={() => (clearing = true)}>Clear</Button>{/if}
  </header>
  {#if !spikes.length}
    <p class="note">
      Nothing so far. When the server is overloaded, VYRON notes when, for how long, and what ran.
    </p>
  {:else}
    <ul>
      {#each shown as spike (spike.id)}
        <li>
          <button type="button" aria-expanded={open === spike.id} onclick={() => toggle(spike.id)}>
            <ChevronRight size={14} class={open === spike.id ? 'open' : ''} />
            <span class="title">{spikeTitle(spike)}</span>
            {#if spike.seconds === null}<Badge tone="danger">Now</Badge>
            {:else if spike.level === 'critical'}<Badge tone="warn">Critical</Badge>{/if}
            <span class="note">{formatTime(spike.time)} {spikeLength(spike)}</span>
          </button>
          {#if open === spike.id && detail !== undefined}
            <div class="detail">
              {#if detail?.processes.length}
                <table>
                  <thead>
                    <tr>
                      <th scope="col" class="number">CPU</th>
                      <th scope="col" class="number">Memory</th>
                      <th scope="col">User</th>
                      <th scope="col">Program</th>
                    </tr>
                  </thead>
                  <tbody>
                    {#each detail.processes as process (process.pid)}
                      <tr>
                        <td class="number">{formatPercent(process.cpu)}</td>
                        <td class="number">{formatBytes(process.memory)}</td>
                        <td>{process.user}</td>
                        <td class="command selectable">{process.command}</td>
                      </tr>
                    {/each}
                  </tbody>
                </table>
              {/if}
              {#if detail?.log}<pre class="selectable">{detail.log}</pre>{/if}
              {#if !detail?.log && !detail?.processes.length}
                <p class="note">What ran at that moment could not be read.</p>
              {/if}
            </div>
          {/if}
        </li>
      {/each}
    </ul>
    {#if spikes.length > FEW}
      <Button variant="ghost" onclick={() => (all = !all)}>
        {all ? 'Show fewer' : `Show all ${spikes.length}`}
      </Button>
    {/if}
  {/if}
</section>

<ConfirmDialog
  open={clearing}
  title="Clear the spikes of {server.name}?"
  message="The list and what was saved with it is deleted from this computer."
  confirmLabel="Clear"
  destructive
  onconfirm={clear}
  oncancel={() => (clearing = false)}
/>

<style>
  section {
    display: grid;
    gap: var(--s-2);
    justify-items: start;
    min-width: 0;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    min-height: var(--hit);
  }
  h2 {
    font-size: var(--fs-14);
  }
  .note {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  ul {
    width: 100%;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    border-top: var(--border);
  }
  li > button {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 var(--s-2);
    width: 100%;
    min-height: 36px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--text-0);
    text-align: left;
  }
  li > button:hover .title {
    color: var(--accent-text);
  }
  li > button .note {
    margin-left: auto;
  }
  li > button > :global(svg) {
    transition: transform var(--dur-1) var(--ease);
  }
  li > button > :global(svg.open) {
    transform: rotate(90deg);
  }
  .detail {
    display: grid;
    gap: var(--s-3);
    padding: 0 0 var(--s-3) var(--s-5);
    min-width: 0;
  }
  table {
    width: 100%;
    border-spacing: 0;
    table-layout: fixed;
    font-size: var(--fs-12);
  }
  th {
    width: 72px;
    color: var(--text-2);
    font-weight: 400;
    text-align: left;
  }
  th:last-child {
    width: auto;
  }
  th,
  td {
    padding: 2px var(--s-2) 2px 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .number {
    font-variant-numeric: tabular-nums;
  }
  .command {
    font-family: var(--font-mono);
  }
  pre {
    max-height: 200px;
    margin: 0;
    padding: var(--s-3);
    overflow: auto;
    border-radius: var(--r-1);
    background: var(--bg-0);
    font-size: var(--fs-12);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
