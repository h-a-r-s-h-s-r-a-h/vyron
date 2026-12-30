// Words and small sums for the values of a server.
import { formatBytes, formatDuration } from './format';
import type { Metric, MetricPoint, Spike } from './ipc';

export const METRICS: Record<Metric, string> = {
  cpu: 'CPU',
  memory: 'Memory',
  swap: 'Swap',
  waiting: 'Waiting for disks',
  disk: 'Disk space',
  inodes: 'Inodes',
  killed: 'Out of memory',
};

export const formatPercent = (value: number) =>
  `${value < 10 ? value.toFixed(1) : Math.round(value)}%`;
export const formatRate = (value: number) => `${formatBytes(value)}/s`;

/** “CPU at 97%”, “Disk / at 91%”, “2 programs stopped, out of memory”. */
export function spikeTitle(spike: Spike): string {
  if (spike.metric === 'killed')
    return `${spike.peak === 1 ? 'A program was' : `${spike.peak} programs were`} stopped: out of memory`;
  const what = spike.metric === 'disk' ? 'Disk' : METRICS[spike.metric];
  return `${what}${spike.subject ? ` ${spike.subject}` : ''} at ${formatPercent(spike.peak)}`;
}

export function spikeLength(spike: Spike): string {
  if (spike.metric === 'killed') return '';
  if (spike.seconds === null) return 'since then';
  return spike.seconds < 0 ? 'end not seen' : `for ${formatDuration(spike.seconds)}`;
}

/** “Full in about 5 hours” */
export function fullIn(hours: number): string {
  if (hours < 1) return 'Full in less than an hour';
  if (hours < 48) return `Full in about ${Math.round(hours)} h`;
  return `Full in about ${Math.round(hours / 24)} days`;
}

/** Longer than this without a point is a gap, not a line. */
const GAP = 60;

/** Columns for a chart; pauses become gaps. */
export function columns(
  points: MetricPoint[],
  keys: (keyof MetricPoint)[],
): { times: number[]; values: (number | null)[][] } {
  const times: number[] = [];
  const values: (number | null)[][] = keys.map(() => []);
  let last: number | undefined;
  for (const point of points) {
    if (last !== undefined && point.time - last > GAP) {
      times.push(last + 1);
      for (const column of values) column.push(null);
    }
    // Two samples in the same second would draw a vertical line.
    if (point.time === last) continue;
    times.push(point.time);
    keys.forEach((key, index) => values[index]?.push(point[key]));
    last = point.time;
  }
  return { times, values };
}
