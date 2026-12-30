import { MediaQuery } from 'svelte/reactivity';

/** What the main area shows. `server` is the workspace of `layout.serverId`. */
export type View = 'home' | 'server' | 'accounts' | 'snippets' | 'activity' | 'settings';

export type ServerTab =
  | 'overview'
  | 'files'
  | 'projects'
  | 'processes'
  | 'docker'
  | 'services'
  | 'database'
  | 'tunnels'
  | 'logs'
  | 'more';

/** The parts of the tab “More”. */
export type MoreView =
  | 'web'
  | 'certificates'
  | 'cron'
  | 'firewall'
  | 'security'
  | 'users'
  | 'disks'
  | 'network'
  | 'updates'
  | 'system'
  | 'power';

export type DockTab = 'terminal' | 'output' | 'transfers' | 'logs';

/** The three layouts of the brief: full (1280 and wider), medium (1024-1279), narrow (800-1023). */
export type WidthClass = 'wide' | 'medium' | 'narrow';

export const DOCK_MIN_HEIGHT = 120;
export const DOCK_DEFAULT_HEIGHT = 260;
/** The dock never takes more than this share of the window height. */
export const DOCK_MAX_SHARE = 0.7;

class Layout {
  view = $state<View>('home');
  serverId = $state<string>();
  more = $state<MoreView>('web');
  /** The tab last used on each server, so that switching between servers loses nothing. */
  #tabs = $state<Record<string, ServerTab>>({});

  /** The user's choice for the server list at wide widths. Below 1280 px it is always icons only. */
  railPinned = $state(true);

  dockOpen = $state(false);
  dockTab = $state<DockTab>('terminal');
  dockHeight = $state(DOCK_DEFAULT_HEIGHT);

  #wide = new MediaQuery('(min-width: 1280px)', true);
  #medium = new MediaQuery('(min-width: 1024px)', true);

  get widthClass(): WidthClass {
    if (this.#wide.current) return 'wide';
    return this.#medium.current ? 'medium' : 'narrow';
  }

  get railExpanded(): boolean {
    return this.widthClass === 'wide' && this.railPinned;
  }

  show(view: View): void {
    this.view = view;
  }

  openServer(id: string, tab?: ServerTab): void {
    this.serverId = id;
    this.view = 'server';
    if (tab) this.#tabs[id] = tab;
  }

  tabOf(id: string): ServerTab {
    return this.#tabs[id] ?? 'overview';
  }

  selectTab(id: string, tab: ServerTab): void {
    this.#tabs[id] = tab;
  }

  toggleRail(): void {
    this.railPinned = !this.railPinned;
  }

  toggleDock(): void {
    this.dockOpen = !this.dockOpen;
  }

  openDock(tab: DockTab): void {
    this.dockTab = tab;
    this.dockOpen = true;
  }

  /** Sets the dock height, kept between the minimum and the share of the window it may take. */
  resizeDock(height: number, windowHeight: number = window.innerHeight): void {
    const max = Math.max(DOCK_MIN_HEIGHT, Math.floor(windowHeight * DOCK_MAX_SHARE));
    this.dockHeight = Math.round(Math.min(max, Math.max(DOCK_MIN_HEIGHT, height)));
  }
}

export const layout = new Layout();
