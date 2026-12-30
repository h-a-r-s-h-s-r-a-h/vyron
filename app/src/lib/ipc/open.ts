import { openUrl } from '@tauri-apps/plugin-opener';

/** Opens a web address in the browser of the user. Other kinds of links are ignored. */
export async function openLink(address: string): Promise<void> {
  if (/^https?:\/\//i.test(address)) await openUrl(address);
}
