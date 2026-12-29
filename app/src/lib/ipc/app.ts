import { call } from './call';

export interface AppInfo {
  /** Always "VYRON". */
  name: string;
  /** Product version, defined once in the workspace manifest. */
  version: string;
  /** The system the app runs on. */
  os: 'linux' | 'macos' | 'windows';
}

export function appInfo(): Promise<AppInfo> {
  return call<AppInfo>('app_info');
}
