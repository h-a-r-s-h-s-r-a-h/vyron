import { invoke, type InvokeArgs } from '@tauri-apps/api/core';

import { toIpcError } from './errors';

/**
 * The one place the interface talks to the core. Feature modules in this folder wrap it in
 * typed functions; components never import `invoke` themselves (a lint rule enforces this).
 */
export async function call<T>(command: string, args?: InvokeArgs): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (thrown) {
    throw toIpcError(thrown);
  }
}
