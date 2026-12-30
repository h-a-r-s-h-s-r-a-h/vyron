import { openUrl } from '@tauri-apps/plugin-opener';

import { call } from './call';

/** Opens a web address in the browser of the user. Other kinds of links are ignored. */
export async function openLink(address: string): Promise<void> {
  if (/^https?:\/\//i.test(address)) await openUrl(address);
}

/** Shows a started Adminer in a window of its own. */
export const openAdminer = (server: string, id: number) =>
  call<null>('adminer_open', { server, id });
