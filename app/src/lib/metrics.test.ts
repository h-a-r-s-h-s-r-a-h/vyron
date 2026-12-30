import { describe, expect, it } from 'vitest';

import type { MetricPoint, Spike } from './ipc';
import { columns, fullIn, spikeLength, spikeTitle } from './metrics';

const point = (time: number, cpu: number): MetricPoint => ({
  time,
  cpu,
  memory: 0,
  read: 0,
  written: 0,
  received: 0,
  sent: 0,
});

describe('columns', () => {
  it('draws no line across a pause', () => {
    const found = columns([point(1, 5), point(3, 6), point(3, 7), point(300, 8)], ['cpu']);
    expect(found).toEqual({ times: [1, 3, 4, 300], values: [[5, 6, null, 8]] });
  });
});

describe('words for spikes', () => {
  const spike: Spike = {
    id: 1,
    server: 'a',
    metric: 'disk',
    subject: '/data',
    level: 'warn',
    time: 0,
    seconds: null,
    peak: 91.4,
  };
  it('names what is overloaded', () => {
    expect(spikeTitle(spike)).toBe('Disk /data at 91%');
    expect(spikeTitle({ ...spike, metric: 'killed', peak: 1 })).toBe(
      'A program was stopped: out of memory',
    );
    expect(spikeLength({ ...spike, seconds: 65 })).toBe('for 1 min 5 s');
    expect(spikeLength({ ...spike, seconds: -1 })).toBe('end not seen');
  });
  it('says when a disk is full', () => {
    expect([0.4, 5.2, 100].map(fullIn)).toEqual([
      'Full in less than an hour',
      'Full in about 5 h',
      'Full in about 4 days',
    ]);
  });
});
