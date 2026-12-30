import { call } from './call';

export interface AppInfo {
  /** Always "VYRON". */
  name: string;
  /** Product version, defined once in the workspace manifest. */
  version: string;
  /** The system the app runs on. */
  os: 'linux' | 'macos' | 'windows';
  /** Whether this build knows where updates come from. */
  updates: boolean;
}

export function appInfo(): Promise<AppInfo> {
  return call<AppInfo>('app_info');
}

export interface AppUpdate {
  version: string;
  notes: string;
}

/** Asks the release location; null when this is the newest version. */
export const updateCheck = () => call<AppUpdate | null>('update_check');

/** Fetches the update, checks its signature, installs it and starts the app again. */
export const updateInstall = () => call<null>('update_install');
