import type { Component } from 'svelte';

import Activity from '@lucide/svelte/icons/activity';
import Database from '@lucide/svelte/icons/database';
import Hammer from '@lucide/svelte/icons/hammer';
import Package from '@lucide/svelte/icons/package';
import Pause from '@lucide/svelte/icons/pause';
import Play from '@lucide/svelte/icons/play';
import Power from '@lucide/svelte/icons/power';
import RefreshCw from '@lucide/svelte/icons/refresh-cw';
import ScrollText from '@lucide/svelte/icons/scroll-text';
import Trash from '@lucide/svelte/icons/trash-2';
import Wrench from '@lucide/svelte/icons/wrench';

/** Icons a command can have. The names are saved; `projects/detect.rs` uses them as well. */
export const ICONS: Record<string, { label: string; icon: Component<{ size?: number | string }> }> =
  {
    play: { label: 'Play', icon: Play },
    refresh: { label: 'Refresh', icon: RefreshCw },
    package: { label: 'Package', icon: Package },
    hammer: { label: 'Hammer', icon: Hammer },
    database: { label: 'Database', icon: Database },
    logs: { label: 'Log', icon: ScrollText },
    status: { label: 'Pulse', icon: Activity },
    pause: { label: 'Pause', icon: Pause },
    power: { label: 'Power', icon: Power },
    trash: { label: 'Trash', icon: Trash },
    wrench: { label: 'Wrench', icon: Wrench },
  };

export const iconOf = (name: string) => (ICONS[name] ?? { icon: Play }).icon;
