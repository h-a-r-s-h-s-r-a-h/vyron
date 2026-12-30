import { toasts } from '$lib/design';
import { serverCall, type WebKind } from '$lib/ipc';
import { report } from '$lib/stores/servers.svelte';

export const WEB_NAMES: Record<WebKind, string> = {
  nginx: 'nginx',
  apache: 'Apache',
  caddy: 'Caddy',
  php: 'PHP-FPM',
  ssh: 'SSH server',
};

/** Tests first; a wrong configuration is never loaded. */
export async function reloadWeb(server: string, kind: WebKind): Promise<void> {
  try {
    await serverCall(server, 'web', { do: 'test', kind, reload: true });
    toasts.ok(`${WEB_NAMES[kind]} uses the new configuration.`);
  } catch (thrown) {
    report(thrown);
  }
}

/** A certificate that ends sooner is worth a warning. */
export const WARN_DAYS = 14;

export const daysLeft = (expires: number, now = Date.now()) =>
  Math.floor((expires - now / 1000) / 86_400);

export function expiryText(expires: number, now = Date.now()): string {
  const days = daysLeft(expires, now);
  if (days < 0) return 'has ended';
  if (days === 0) return 'ends today';
  return `ends in ${days} ${days === 1 ? 'day' : 'days'}`;
}
