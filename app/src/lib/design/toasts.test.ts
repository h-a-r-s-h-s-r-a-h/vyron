import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { toasts } from './toasts.svelte';

describe('toasts', () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => {
    toasts.clear();
    vi.useRealTimers();
  });

  it('hides success by itself but keeps errors until dismissed', () => {
    toasts.ok('Saved.');
    const error = toasts.error('Could not save.');
    vi.advanceTimersByTime(60_000);
    expect(toasts.items.map((toast) => toast.message)).toEqual(['Could not save.']);
    toasts.dismiss(error);
    expect(toasts.items).toHaveLength(0);
  });
});
