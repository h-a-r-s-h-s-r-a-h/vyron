import type { IpcErrorShape } from './errors';

/** Fails like the core does. */
export const mockFail = (code: string, message: string, hint?: string): never => {
  const error: IpcErrorShape = { code, message };
  if (hint) error.hint = hint;
  throw error;
};
