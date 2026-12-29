import { listen } from '@tauri-apps/api/event';
import { open, save } from '@tauri-apps/plugin-dialog';

import { call } from './call';

/**
 * missing: first start. locked: needs the master password.
 * closed: opens with the key in the system keychain, without a question.
 */
export type VaultStatus = 'missing' | 'locked' | 'closed' | 'open';

export interface VaultInfo {
  status: VaultStatus;
  app_lock: boolean;
}

export const vaultStatus = () => call<VaultInfo>('vault_status');
export const vaultCreate = (password?: string) =>
  call<null>('vault_create', { password: password ?? null });
/** Resolves to true when the vault was damaged and its backup was used. */
export const vaultUnlock = (password?: string) =>
  call<boolean>('vault_unlock', { password: password ?? null });
export const vaultLock = () => call<null>('vault_lock');
export const vaultSetPassword = (current: string | undefined, password: string) =>
  call<null>('vault_set_password', { current: current ?? null, password });
export const vaultRemovePassword = (current: string) =>
  call<null>('vault_remove_password', { current });
export const vaultExport = (path: string, password: string) =>
  call<null>('vault_export', { path, password });
export const vaultImport = (path: string, password: string) =>
  call<null>('vault_import', { path, password });
export const userInput = () => call<null>('user_input');

const FILTERS = [{ name: 'VYRON configuration', extensions: ['vyron'] }];

/** Asks where to save an export. Resolves to null when the user cancels. */
export const pickExportFile = () => save({ defaultPath: 'vyron-config.vyron', filters: FILTERS });
export const pickImportFile = () => open({ multiple: false, directory: false, filters: FILTERS });

/** Calls back when the core locked the vault by itself. Returns the function that stops it. */
export function onVaultLocked(callback: () => void): () => void {
  const stop = listen('vault-locked', callback);
  return () => void stop.then((unlisten) => unlisten());
}
