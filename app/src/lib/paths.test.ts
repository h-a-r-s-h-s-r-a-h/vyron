import { describe, expect, it } from 'vitest';

import { formatBytes, formatDuration, formatMode } from './format';
import { baseName, crumbs, isWithin, joinPath, parentOf } from './paths';

describe('paths', () => {
  it('splits and joins', () => {
    expect(baseName('/a/b c/')).toBe('b c');
    expect(parentOf('/a/b')).toBe('/a');
    expect(parentOf('/a')).toBe('/');
    expect(parentOf('/')).toBe('/');
    expect(joinPath('/', 'x')).toBe('/x');
    expect(crumbs('/a/b').map((crumb) => crumb.path)).toEqual(['/', '/a', '/a/b']);
    expect(crumbs('/')).toHaveLength(1);
  });

  it('knows what lies in a folder', () => {
    expect(isWithin('/a/b', '/a')).toBe(true);
    expect(isWithin('/ab', '/a')).toBe(false);
    expect(isWithin('/a', '/')).toBe(true);
  });
});

describe('format', () => {
  it('is readable', () => {
    expect([0, 999, 1000, 1536, 1048576].map(formatBytes)).toEqual([
      '0 B',
      '999 B',
      '1.0 KB',
      '1.5 KB',
      '1.0 MB',
    ]);
    expect([0, 59, 61, 3700, 90000].map(formatDuration)).toEqual([
      '1 s',
      '59 s',
      '1 min 1 s',
      '1 h 1 min',
      '1 d 1 h',
    ]);
    expect(formatMode(0o644)).toBe('rw-r--r--');
  });
});
