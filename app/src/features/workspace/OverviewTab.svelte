<script lang="ts">
  import RefreshCw from '@lucide/svelte/icons/refresh-cw';

  import { EmptyState, IconButton, Skeleton } from '$lib/design';
  import { formatBytes, formatDuration } from '$lib/format';
  import { type Probe, type Server, serverCall, type Spike } from '$lib/ipc';
  import { columns, formatPercent, formatRate, fullIn } from '$lib/metrics';
  import { docker } from '$lib/stores/docker.svelte';
  import { layout } from '$lib/stores/layout.svelte';
  import { metrics } from '$lib/stores/metrics.svelte';
  import { report } from '$lib/stores/servers.svelte';

  import Chart from '../metrics/Chart.svelte';
  import SpikeList from '../metrics/SpikeList.svelte';
  import Tile from '../metrics/Tile.svelte';

  interface Props {
    server: Server;
    probe: Probe;
  }

  let { server, probe }: Props = $props();

  const sample = $derived(metrics.sample(server.id));
  const failure = $derived(metrics.error(server.id));
  const facts = $derived(metrics.facts(server.id));
  const points = $derived(metrics.points(server.id));
  const cpu = $derived(columns(points, ['cpu']));
  const memory = $derived(columns(points, ['memory']));
  const network = $derived(columns(points, ['received', 'sent']));
  const disks = $derived(columns(points, ['read', 'written']));

  let spikes = $state.raw<Spike[]>([]);
  async function loadSpikes() {
    try {
      spikes = await serverCall<Spike[]>(server.id, 'metrics', { do: 'spikes' });
    } catch (thrown) {
      report(thrown);
    }
  }
  $effect(() => {
    void metrics.changes;
    void loadSpikes();
  });
  $effect(() => {
    metrics.watched = server.id;
    return () => (metrics.watched = undefined);
  });

  const marks = (...kinds: Spike['metric'][]) =>
    spikes
      .filter((spike) => kinds.includes(spike.metric))
      .map((spike) => ({
        from: spike.time,
        to: spike.seconds === null ? (sample?.time ?? spike.time) : spike.time + spike.seconds,
      }));
  const cpuMarks = $derived(marks('cpu', 'waiting'));
  const memoryMarks = $derived(marks('memory', 'swap', 'killed'));

  const percentOf = (part: number, whole: number) => (whole > 0 ? (part / whole) * 100 : 0);

  /** What is worth a look, worst first; the rest are plain numbers. */
  const health = $derived.by(() => {
    if (!sample) return [];
    const rows: { label: string; value: string; warn?: boolean; title?: string }[] = [];
    if (sample.pressure) {
      const [cpus, memories, io] = sample.pressure;
      rows.push({
        label: 'Waiting for CPU, memory, disks',
        value: [cpus, memories, io].map(formatPercent).join(', '),
        warn: Math.max(memories, io) > 20 || cpus > 50,
        title: 'Share of the last ten seconds in which programs had to wait',
      });
    }
    const limit = (label: string, entry: { used: number; max: number } | null) => {
      if (!entry) return;
      rows.push({
        label,
        value: `${entry.used.toLocaleString()} of ${entry.max.toLocaleString()}`,
        warn: percentOf(entry.used, entry.max) > 80,
      });
    };
    rows.push({
      label: 'Stopped by the kernel, out of memory',
      value: String(sample.killed),
      warn: sample.killed > 0,
      title: 'Programs since the start of the server',
    });
    rows.push({
      label: 'Zombies, stuck programs',
      value: `${sample.zombies}, ${sample.stuck}`,
      warn: sample.zombies > 20 || sample.stuck > 5,
    });
    limit('Threads', sample.processes);
    limit('Open files', sample.open_files);
    limit('Tracked connections', sample.connections);
    rows.push({
      label: 'TCP sent again',
      value: formatPercent(sample.resent),
      warn: sample.resent > 5,
    });
    rows.push({
      label: 'Connections refused, queue full',
      value: `${sample.refused.toFixed(1)}/s`,
      warn: sample.refused > 0,
    });
    for (const raid of sample.raids)
      rows.push({
        label: `${raid.name} (${raid.level})`,
        value: `${raid.healthy ? 'Healthy' : 'Degraded'} ${raid.disks} ${raid.activity ?? ''}`,
        warn: !raid.healthy,
      });
    return rows;
  });

  const about = $derived(
    (
      [
        ['System', probe.os || probe.system],
        ['Kernel', `${probe.kernel} (${probe.arch})`],
        ['Host name', probe.hostname],
        ['Processor', [probe.cpu_model, `${probe.cpus} cores`].filter(Boolean).join(', ')],
        ['Running for', sample ? formatDuration(sample.uptime) : ''],
        ['Addresses', facts?.addresses.join(', ') || `${server.host}:${server.port}`],
        [
          'Logged in now',
          facts?.users.length ? facts.users.join('\n') : facts ? 'Nobody else' : '',
        ],
        [
          'Updates',
          facts?.updates == null
            ? ''
            : facts.updates === 0
              ? 'None known'
              : `${facts.updates}${facts.security ? `, ${facts.security} for security` : ''}`,
        ],
        ['Restart needed', facts?.reboot ? 'Yes, to finish updates' : ''],
        ['Failed services', facts?.failed_units.join(', ') ?? ''],
      ] as const
    ).filter(([, value]) => value),
  );
</script>

<div class="overview">
  {#if failure || probe.system !== 'Linux'}
    <EmptyState
      message={failure?.message ?? 'Live values are only available for Linux servers.'}
      {...failure?.hint ? { detail: failure.hint } : {}}
    />
  {:else if !sample}
    <Skeleton rows={6} label="Reading live values" />
  {:else}
    {#if docker.problems(server.id).length}
      <ul class="problems" aria-label="Containers in trouble">
        {#each docker.problems(server.id) as problem (problem)}
          <li>
            <button onclick={() => layout.openServer(server.id, 'docker')}>{problem}</button>
          </li>
        {/each}
      </ul>
    {/if}
    <div class="tiles">
      <Tile
        title="CPU"
        value={formatPercent(sample.cpu.total)}
        facts={[
          { label: 'Load', value: sample.load.map((load) => load.toFixed(2)).join('  ') },
          { label: 'Programs', value: formatPercent(sample.cpu.user) },
          { label: 'System', value: formatPercent(sample.cpu.system) },
          {
            label: 'Waiting for disks',
            value: formatPercent(sample.cpu.waiting),
            warn: sample.cpu.waiting > 25,
          },
          {
            label: 'Taken by the host',
            value: formatPercent(sample.cpu.steal),
            warn: sample.cpu.steal > 10,
          },
        ]}
      >
        <Chart
          label="CPU"
          times={cpu.times}
          lines={[{ name: 'CPU', values: cpu.values[0] ?? [] }]}
          format={formatPercent}
          max={100}
          marks={cpuMarks}
        />
        {#snippet extra()}
          <div
            class="cores"
            role="img"
            aria-label="Each core: {sample.cpu.cores.map(formatPercent).join(', ')}"
          >
            {#each sample.cpu.cores as core, index (index)}
              <span title="Core {index}: {formatPercent(core)}">
                <i style:height="{core}%"></i>
              </span>
            {/each}
          </div>
        {/snippet}
      </Tile>
      <Tile
        title="Memory"
        value={formatPercent(sample.memory.percent)}
        facts={[
          {
            label: 'Used',
            value: `${formatBytes(sample.memory.used)} of ${formatBytes(sample.memory.total)}`,
          },
          { label: 'Cache', value: formatBytes(sample.memory.cached) },
          { label: 'Available', value: formatBytes(sample.memory.available) },
          { label: 'Not written yet', value: formatBytes(sample.memory.dirty) },
          { label: 'Promised', value: formatBytes(sample.memory.committed) },
        ]}
      >
        <Chart
          label="Memory"
          times={memory.times}
          lines={[{ name: 'Memory', values: memory.values[0] ?? [] }]}
          format={formatPercent}
          max={100}
          marks={memoryMarks}
        />
        {#snippet extra()}
          <div class="swap">
            {#if sample.memory.swap_total}
              <span>Swap</span>
              <meter max="100" value={sample.memory.swap_percent} aria-label="Swap used"></meter>
              <span>
                {formatBytes(sample.memory.swap_used)} of {formatBytes(sample.memory.swap_total)},
                in
                {formatRate(sample.memory.swap_in)}, out {formatRate(sample.memory.swap_out)}
              </span>
            {:else}<span>No swap</span>{/if}
          </div>
        {/snippet}
      </Tile>
      <Tile
        title="Network"
        value=""
        legend={[
          { name: 'In', value: formatRate(sample.received) },
          { name: 'Out', value: formatRate(sample.sent) },
        ]}
        facts={sample.cards.map((card) => ({
          label: card.name,
          value: `${formatRate(card.received)} in, ${formatRate(card.sent)} out${
            card.errors + card.drops
              ? `, ${card.errors.toLocaleString()} errors, ${card.drops.toLocaleString()} dropped`
              : ''
          }`,
        }))}
      >
        <Chart
          label="Network"
          times={network.times}
          lines={[
            { name: 'In', values: network.values[0] ?? [] },
            { name: 'Out', values: network.values[1] ?? [] },
          ]}
          format={formatRate}
        />
      </Tile>
      <Tile
        title="Disk activity"
        value=""
        legend={[
          { name: 'Read', value: formatRate(sample.read) },
          { name: 'Written', value: formatRate(sample.written) },
        ]}
        facts={sample.disks.map((disk) => ({
          label: disk.name,
          value: `${formatPercent(disk.busy)} busy, ${disk.wait.toFixed(1)} ms per access`,
          warn: disk.busy > 90,
        }))}
      >
        <Chart
          label="Disk activity"
          times={disks.times}
          lines={[
            { name: 'Read', values: disks.values[0] ?? [] },
            { name: 'Written', values: disks.values[1] ?? [] },
          ]}
          format={formatRate}
        />
      </Tile>
    </div>

    <div class="two">
      <section aria-labelledby="disks-title">
        <h2 id="disks-title">Disk space</h2>
        {#each sample.mounts as mount (mount.path)}
          {const level = $derived(mount.percent >= 97 ? 'high' : mount.percent >= 90 ? 'warn' : '')}
          <div class="mount">
            <span class="path" title={mount.device}>{mount.path}</span>
            <span>{formatBytes(mount.used)} of {formatBytes(mount.used + mount.available)}</span>
            <span class={['bar', level]}><i style:width="{mount.percent}%"></i></span>
            <span class="share">{formatPercent(mount.percent)}</span>
            {#if mount.inodes || mount.hours_left !== null}
              <span class="note">
                {#if mount.inodes}
                  {formatPercent(percentOf(mount.inodes_used, mount.inodes))} of inodes used.
                {/if}
                {#if mount.hours_left !== null}
                  <span class={{ soon: mount.hours_left < 48 }}>{fullIn(mount.hours_left)}.</span>
                {/if}
              </span>
            {/if}
          </div>
        {/each}
      </section>
      <section aria-labelledby="health-title">
        <h2 id="health-title">Limits and faults</h2>
        <dl class="health">
          {#each health as row (row.label)}
            <div title={row.title}>
              <dt>{row.label}</dt>
              <dd class={{ warn: row.warn }}>{row.value}</dd>
            </div>
          {/each}
        </dl>
      </section>
    </div>
    <SpikeList {server} {spikes} onchange={loadSpikes} />
  {/if}

  <section aria-labelledby="about-title">
    <header>
      <h2 id="about-title">About this server</h2>
      <IconButton label="Look again" onclick={() => metrics.loadFacts(server.id)}>
        <RefreshCw size={14} />
      </IconButton>
    </header>
    <dl class="facts">
      {#each about as [name, value] (name)}
        <div>
          <dt>{name}</dt>
          <dd class="selectable">{value}</dd>
        </div>
      {/each}
    </dl>
  </section>
  {#if server.notes}
    <section aria-labelledby="notes-title">
      <h2 id="notes-title">Notes</h2>
      <p class="notes selectable">{server.notes}</p>
    </section>
  {/if}
</div>

<style>
  .problems {
    margin: 0 0 var(--s-4);
    padding: 0;
    list-style: none;
  }
  .problems button {
    min-height: var(--hit);
    padding: 0;
    border: 0;
    background: none;
    color: var(--danger);
    text-align: left;
    overflow-wrap: anywhere;
  }
  .problems button:hover {
    text-decoration: underline;
  }
  .overview {
    display: flex;
    flex-direction: column;
    gap: var(--s-6);
    height: 100%;
    padding: var(--s-5);
    overflow-y: auto;
  }
  .overview > * {
    flex: none;
  }
  .tiles,
  .two {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--s-4);
  }
  .two {
    gap: var(--s-6);
  }
  section {
    display: grid;
    align-content: start;
    gap: var(--s-2);
    min-width: 0;
  }
  header {
    display: flex;
    align-items: center;
    gap: var(--s-2);
  }
  h2 {
    min-height: var(--hit);
    font-size: var(--fs-14);
    line-height: var(--hit);
  }
  .cores {
    display: flex;
    gap: 2px;
    height: 24px;
  }
  .cores span {
    display: flex;
    align-items: flex-end;
    flex: 1;
    max-width: 24px;
    border-radius: 2px;
    background: var(--bg-2);
  }
  .cores i {
    width: 100%;
    min-height: 1px;
    border-radius: 2px 2px 0 0;
    background: var(--chart-1);
  }
  .swap {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    height: 24px;
    overflow: hidden;
    color: var(--text-1);
    font-size: var(--fs-12);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  meter {
    flex: 1;
    min-width: 40px;
    height: 8px;
    border: 0;
    border-radius: var(--r-round);
    background: var(--bg-3);
    appearance: none;
  }
  meter::-webkit-meter-bar {
    height: 8px;
    border: 0;
    border-radius: var(--r-round);
    background: var(--bg-3);
  }
  meter::-webkit-meter-optimum-value {
    border-radius: var(--r-round);
    background: var(--chart-1);
  }
  .mount {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 2px var(--s-3);
    align-items: center;
    padding-bottom: var(--s-2);
    font-size: var(--fs-12);
    font-variant-numeric: tabular-nums;
  }
  .path {
    overflow: hidden;
    font-family: var(--font-mono);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .bar {
    height: 8px;
    overflow: hidden;
    border-radius: var(--r-round);
    background: var(--bg-3);
  }
  .bar i {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: var(--chart-1);
  }
  .bar.warn i {
    background: var(--warn);
  }
  .bar.high i {
    background: var(--danger);
  }
  .share {
    min-width: 40px;
    text-align: right;
  }
  .note {
    grid-column: 1 / -1;
    color: var(--text-2);
  }
  .soon {
    color: var(--warn);
  }
  dl {
    margin: 0;
  }
  dt {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  dd {
    margin: 0;
    overflow-wrap: anywhere;
    white-space: pre-line;
  }
  .health div {
    display: flex;
    justify-content: space-between;
    gap: var(--s-3);
    padding: var(--s-1) 0;
  }
  .health dd {
    color: var(--text-1);
    font-size: var(--fs-12);
    font-variant-numeric: tabular-nums;
    text-align: right;
  }
  .health dd.warn {
    color: var(--warn);
  }
  .facts {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
    gap: var(--s-4);
  }
  .notes {
    max-width: 80ch;
    color: var(--text-1);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  @container main (max-width: 820px) {
    .tiles,
    .two {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  @container main (min-width: 1700px) {
    .tiles {
      grid-template-columns: repeat(4, minmax(0, 1fr));
    }
  }
</style>
