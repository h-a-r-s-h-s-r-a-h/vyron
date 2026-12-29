import { describe, expect, it } from 'vitest';

import { toIpcError } from './errors';

describe('toIpcError', () => {
  it('keeps the four parts sent by the core', () => {
    const error = toIpcError({
      code: 'timeout',
      message: 'Too slow.',
      hint: 'Retry.',
      detail: '5 s',
    });
    expect(error).toMatchObject({
      code: 'timeout',
      message: 'Too slow.',
      hint: 'Retry.',
      detail: '5 s',
    });
  });

  it('wraps anything else as an internal error', () => {
    expect(toIpcError('boom')).toMatchObject({ code: 'internal', detail: 'boom' });
    expect(toIpcError(new Error('bad'))).toMatchObject({ code: 'internal', detail: 'bad' });
  });
});
