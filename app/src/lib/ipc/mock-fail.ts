import type { IpcErrorShape } from './errors';

/** Fails like the core does. */
export const mockFail = (code: string, message: string, hint?: string, detail?: string): never => {
  const error: IpcErrorShape = { code, message };
  if (hint) error.hint = hint;
  if (detail) error.detail = detail;
  throw error;
};
