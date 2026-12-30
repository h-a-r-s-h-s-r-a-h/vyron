import type { Probe, Server } from '$lib/ipc';
import type { MoreView } from '$lib/stores/layout.svelte';

import type { Ask } from '../workspace/ask';

/** The parts of “More”, in the order they are shown. */
export const MORE_VIEWS: { id: MoreView; label: string }[] = [
  { id: 'web', label: 'Web server' },
  { id: 'certificates', label: 'Certificates' },
  { id: 'cron', label: 'Cron' },
  { id: 'firewall', label: 'Firewall' },
  { id: 'security', label: 'Security' },
  { id: 'users', label: 'Users' },
  { id: 'disks', label: 'Disks' },
  { id: 'network', label: 'Network' },
  { id: 'updates', label: 'Updates' },
  { id: 'system', label: 'System' },
  { id: 'power', label: 'Power' },
];

/** What every part of “More” is given. */
export interface PartProps {
  server: Server;
  probe: Probe;
  isRoot: boolean;
  /** Changes are possible: sudo works here, and the server is not read-only. */
  mayAct: boolean;
  ask: Ask;
}
