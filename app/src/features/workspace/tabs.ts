import type { Component } from 'svelte';

import type { Probe, Server } from '$lib/ipc';
import type { ServerTab } from '$lib/stores/layout.svelte';

export interface WorkspaceTab {
  id: ServerTab;
  label: string;
  /** The view, fetched when it is opened for the first time. */
  load: () => Promise<{ default: Component<{ server: Server; probe: Probe }> }>;
  /** Why the tab does not apply to this server; undefined when it does. */
  missing?: (probe: Probe) => string | undefined;
}

/** The tabs of a server, in the order they are shown. Each feature adds its own. */
export const TABS: WorkspaceTab[] = [
  { id: 'overview', label: 'Overview', load: () => import('./OverviewTab.svelte') },
  { id: 'files', label: 'Files', load: () => import('../files/FilesTab.svelte') },
  { id: 'projects', label: 'Projects', load: () => import('../projects/ProjectsTab.svelte') },
  {
    id: 'processes',
    label: 'Processes',
    load: () => import('../processes/ProcessesTab.svelte'),
    missing: (probe) =>
      probe.system === 'Linux' ? undefined : 'Programs are only shown for Linux servers.',
  },
  {
    id: 'docker',
    label: 'Docker',
    load: () => import('../docker/DockerTab.svelte'),
    missing: (probe) =>
      probe.tools.includes('docker') || probe.tools.includes('podman')
        ? undefined
        : 'Docker and Podman are not installed on this server.',
  },
  {
    id: 'services',
    label: 'Services',
    load: () => import('../services/ServicesTab.svelte'),
    missing: (probe) =>
      ['systemd', 'rc-service', 'service', 'supervisorctl', 'pm2'].some((tool) =>
        probe.tools.includes(tool),
      )
        ? undefined
        : 'This server has no manager of services that VYRON knows.',
  },
  { id: 'logs', label: 'Logs', load: () => import('../logs/LogsTab.svelte') },
  { id: 'database', label: 'Database', load: () => import('../databases/DatabaseTab.svelte') },
  { id: 'tunnels', label: 'Tunnels', load: () => import('../tunnels/TunnelsTab.svelte') },
  {
    id: 'more',
    label: 'More',
    load: () => import('../more/MoreTab.svelte'),
    missing: (probe) =>
      probe.system === 'Linux' ? undefined : 'These tools are only for Linux servers.',
  },
];
