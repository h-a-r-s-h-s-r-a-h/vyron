import type { Component } from 'svelte';

import type { Probe, Server } from '$lib/ipc';
import type { ServerTab } from '$lib/stores/layout.svelte';

import DatabaseTab from '../databases/DatabaseTab.svelte';
import DockerTab from '../docker/DockerTab.svelte';
import FilesTab from '../files/FilesTab.svelte';
import LogsTab from '../logs/LogsTab.svelte';
import MoreTab from '../more/MoreTab.svelte';
import ProcessesTab from '../processes/ProcessesTab.svelte';
import ProjectsTab from '../projects/ProjectsTab.svelte';
import ServicesTab from '../services/ServicesTab.svelte';
import TunnelsTab from '../tunnels/TunnelsTab.svelte';
import OverviewTab from './OverviewTab.svelte';

export interface WorkspaceTab {
  id: ServerTab;
  label: string;
  view: Component<{ server: Server; probe: Probe }>;
  /** Why the tab does not apply to this server; undefined when it does. */
  missing?: (probe: Probe) => string | undefined;
}

/** The tabs of a server, in the order they are shown. Each feature adds its own. */
export const TABS: WorkspaceTab[] = [
  { id: 'overview', label: 'Overview', view: OverviewTab },
  { id: 'files', label: 'Files', view: FilesTab },
  { id: 'projects', label: 'Projects', view: ProjectsTab },
  {
    id: 'processes',
    label: 'Processes',
    view: ProcessesTab,
    missing: (probe) =>
      probe.system === 'Linux' ? undefined : 'Programs are only shown for Linux servers.',
  },
  {
    id: 'docker',
    label: 'Docker',
    view: DockerTab,
    missing: (probe) =>
      probe.tools.includes('docker') || probe.tools.includes('podman')
        ? undefined
        : 'Docker and Podman are not installed on this server.',
  },
  {
    id: 'services',
    label: 'Services',
    view: ServicesTab,
    missing: (probe) =>
      ['systemd', 'rc-service', 'service', 'supervisorctl', 'pm2'].some((tool) =>
        probe.tools.includes(tool),
      )
        ? undefined
        : 'This server has no manager of services that VYRON knows.',
  },
  { id: 'logs', label: 'Logs', view: LogsTab },
  { id: 'database', label: 'Database', view: DatabaseTab },
  { id: 'tunnels', label: 'Tunnels', view: TunnelsTab },
  {
    id: 'more',
    label: 'More',
    view: MoreTab,
    missing: (probe) =>
      probe.system === 'Linux' ? undefined : 'These tools are only for Linux servers.',
  },
];
