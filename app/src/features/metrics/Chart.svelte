<script lang="ts">
  import 'uplot/dist/uPlot.min.css';

  import { untrack } from 'svelte';
  import uPlot from 'uplot';

  import { css } from '$lib/stores/terminal-session.svelte';

  interface Props {
    label: string;
    times: number[];
    /** One or two lines. */
    lines: { name: string; values: (number | null)[] }[];
    format: (value: number) => string;
    /** Top of the scale; without it the scale follows the values. */
    max?: number;
    /** Times when the server was overloaded. */
    marks?: { from: number; to: number }[];
  }

  let { label, times, lines, format, max, marks = [] }: Props = $props();

  const HEIGHT = 120;
  /** Seconds shown at least, so that the first values do not fill the whole width. */
  const SHORTEST = 120;

  let holder = $state<HTMLDivElement>();
  let width = $state(0);
  let hover = $state<{ index: number; left: number }>();
  let plot: uPlot | undefined;

  /** Round numbers of bytes for the scale. */
  const STEPS = [0, 1, 2, 3, 4].flatMap((power) =>
    [1, 2, 5, 10, 20, 50, 100, 200, 500].map((step) => step * 1024 ** power),
  );

  const COLORS = ['--chart-1', '--chart-2'];
  const clock = new Intl.DateTimeFormat(undefined, { timeStyle: 'medium' });
  const names = $derived(lines.map((line) => line.name).join('\n'));

  function drawMarks(chart: uPlot) {
    const { ctx, bbox } = chart;
    ctx.save();
    ctx.beginPath();
    ctx.rect(bbox.left, bbox.top, bbox.width, bbox.height);
    ctx.clip();
    for (const mark of marks) {
      const from = chart.valToPos(mark.from, 'x', true);
      const size = Math.max(2 * devicePixelRatio, chart.valToPos(mark.to, 'x', true) - from);
      ctx.globalAlpha = 0.16;
      ctx.fillStyle = css('--warn');
      ctx.fillRect(from, bbox.top, size, bbox.height);
      ctx.globalAlpha = 1;
      ctx.fillRect(from, bbox.top, size, 2 * devicePixelRatio);
    }
    ctx.restore();
  }

  function create(element: HTMLElement): uPlot {
    const [text, grid] = [css('--text-2'), css('--line')];
    const font = `11px ${css('--font-ui')}`;
    const ticks = { show: false };
    return new uPlot(
      {
        width: Math.max(width, 100),
        height: HEIGHT,
        legend: { show: false },
        padding: [8, 0, 0, 0],
        cursor: {
          sync: { key: 'metrics' },
          drag: { x: false, y: false },
          points: { size: 8, width: 2, stroke: css('--bg-1') },
        },
        scales: {
          x: {
            range: (_, from, to) => [Math.min(from ?? 0, (to ?? 0) - SHORTEST), to ?? 0],
          },
          y: { range: (_, __, top) => [0, max ?? Math.max(1024, (top ?? 0) * 1.15)] },
        },
        axes: [
          { stroke: text, font, grid: { show: false }, ticks, size: 20, space: 80 },
          {
            stroke: text,
            font,
            grid: { stroke: grid, width: 1 },
            ticks,
            size: 64,
            space: 34,
            values: (_, splits) => splits.map((value) => format(value)),
            ...(max === 100 ? { splits: () => [0, 50, 100] } : { incrs: STEPS }),
          },
        ],
        series: [
          {},
          ...lines.map((line, index) => ({
            label: line.name,
            stroke: css(COLORS[index] ?? '--chart-1'),
            width: 2,
            points: { show: false },
            ...(lines.length === 1 ? { fill: css('--chart-1-wash') } : {}),
          })),
        ],
        hooks: {
          drawClear: [drawMarks],
          setCursor: [
            ({ cursor: { idx, left } }) => {
              const shown = idx != null && left !== undefined && left >= 0;
              hover = shown ? { index: idx, left: left + 64 } : undefined;
            },
          ],
        },
      },
      [times, ...lines.map((line) => line.values)],
      element,
    );
  }

  $effect(() => {
    const element = holder;
    void names;
    if (!element) return;
    const chart = untrack(() => create(element));
    plot = chart;
    return () => {
      chart.destroy();
      plot = undefined;
    };
  });
  $effect(() => {
    const data: uPlot.AlignedData = [times, ...lines.map((line) => line.values)];
    void marks;
    plot?.setData(data);
  });
  $effect(() => {
    if (width > 0) plot?.setSize({ width, height: HEIGHT });
  });

  const summary = $derived(
    lines
      .map((line) => {
        const values = line.values.filter((value) => value !== null);
        const now = format(values.at(-1) ?? 0);
        return `${line.name}: now ${now}, highest ${format(Math.max(0, ...values))}`;
      })
      .join('; '),
  );
  const at = $derived(hover ? times[hover.index] : undefined);
</script>

<div class="chart" bind:clientWidth={width} role="img" aria-label="{label}. {summary}">
  <div bind:this={holder}></div>
  {#if hover && at !== undefined}
    <div class={['tip', { left: hover.left > width / 2 }]} style:left="{hover.left}px">
      <span class="time">{clock.format(at * 1000)}</span>
      {#each lines as line, index (line.name)}
        {const value = $derived(line.values[hover.index])}
        <span>
          {#if lines.length > 1}<i style:background="var({COLORS[index]})"></i>{/if}
          {line.name}
          <b>{value == null ? '–' : format(value)}</b>
        </span>
      {/each}
    </div>
  {/if}
</div>

<style>
  .chart {
    position: relative;
    min-width: 0;
    height: 120px;
    overflow: hidden;
  }
  .chart :global(.u-hz .u-cursor-x),
  .chart :global(.u-cursor-x) {
    border-right: 1px solid var(--line-strong);
  }
  .chart :global(.u-cursor-y) {
    display: none;
  }
  .tip {
    position: absolute;
    top: var(--s-2);
    display: grid;
    gap: 2px;
    padding: var(--s-1) var(--s-2);
    border: 1px solid var(--line-strong);
    border-radius: var(--r-1);
    background: var(--bg-2);
    color: var(--text-1);
    font-size: var(--fs-11);
    white-space: nowrap;
    pointer-events: none;
    transform: translateX(var(--s-2));
  }
  .tip.left {
    transform: translateX(calc(-100% - var(--s-2)));
  }
  .tip b {
    color: var(--text-0);
    font-variant-numeric: tabular-nums;
  }
  .tip i {
    display: inline-block;
    width: 8px;
    height: 8px;
    margin-right: 2px;
    border-radius: 2px;
  }
  .time {
    color: var(--text-2);
  }
</style>
