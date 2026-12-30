import type { Facts, Sample, Server, Spike, Status } from '$lib/ipc';
import { fullIn, spikeTitle } from '$lib/metrics';
import type { ServerTab } from '$lib/stores/layout.svelte';

export interface Attention {
  server: Server;
  text: string;
  /** Red things break now; yellow ones will. */
  urgent: boolean;
  tab: ServerTab;
}

/** A disk that is full within this time is worth a look today. */
const SOON_HOURS = 48;

/** What needs somebody on this server. */
export function attention(
  server: Server,
  status: Status,
  spikes: Spike[],
  sample?: Sample,
  facts?: Facts,
  containers: string[] = [],
): Attention[] {
  const found: Attention[] = [];
  const add = (text: string, urgent = false, tab: ServerTab = 'overview') =>
    found.push({ server, text, urgent, tab });
  if (status.state === 'failed') add(status.error?.message ?? 'The connection failed', true);
  if (status.state !== 'connected') return found;
  for (const spike of spikes) add(spikeTitle(spike), spike.level === 'critical');
  for (const raid of sample?.raids ?? []) if (!raid.healthy) add(`${raid.name} is degraded`, true);
  for (const mount of sample?.mounts ?? [])
    if (mount.hours_left !== null && mount.hours_left < SOON_HOURS)
      add(`Disk ${mount.path}: ${fullIn(mount.hours_left).toLowerCase()}`);
  for (const problem of containers) add(problem, true, 'docker');
  const failed = facts?.failed_units ?? [];
  if (failed.length)
    add(
      `${failed.length === 1 ? 'A service' : `${failed.length} services`} failed: ${failed.join(', ')}`,
      true,
    );
  if (facts?.security)
    add(`${facts.security} security ${facts.security === 1 ? 'update' : 'updates'}`);
  if (facts?.reboot) add('Restart needed to finish updates');
  return found;
}
