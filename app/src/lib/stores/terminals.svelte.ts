import { matchesShortcut } from '$lib/design';
import { HERE, notifyInBackground, serverCall } from '$lib/ipc';
import { baseName } from '$lib/paths';

import { layout } from './layout.svelte';
import { type PaneTree, panes, split, without } from './terminal-layout';
import type { TerminalRequest, TerminalSession } from './terminal-session.svelte';
import { report, servers } from './servers.svelte';
import { preferences } from './settings.svelte';

export interface TerminalTab {
  id: number;
  tree: PaneTree<TerminalSession>;
  /** The pane that has, or had, the keyboard. */
  active: TerminalSession;
}

export interface OpenOptions {
  /** Splits this pane instead of opening a tab. */
  beside?: { session: TerminalSession; direction: 'row' | 'column' };
  name?: string;
}

const BELL_PAUSE_MS = 5000;

let count = 0;

/** All open terminals, grouped in tabs. */
class Terminals {
  tabs = $state<TerminalTab[]>([]);
  #current = $state<number>();
  /** Added to the font size of the settings. */
  zoom = $state(0);
  /** Typing goes to every terminal that joined. */
  broadcasting = $state(false);
  /** A paste with several lines that waits for a decision. */
  pasting = $state.raw<{ session: TerminalSession; text: string }>();
  searching = $state(false);

  readonly current = $derived(this.tabs.find((tab) => tab.id === this.#current) ?? this.tabs[0]);
  readonly all = $derived(this.tabs.flatMap((tab) => panes(tab.tree)));
  readonly joined = $derived(this.all.filter((session) => session.joined));
  #rang = new Map<number, number>();

  label(session: TerminalSession): string {
    if (session.name) return session.name;
    if (session.server === HERE) return 'This computer';
    const server = servers.get(session.server)?.name ?? '';
    const folder = session.request.folder;
    return folder ? `${server}: ${baseName(folder) || '/'}` : server;
  }

  isVisible(session: TerminalSession): boolean {
    return (
      layout.dockOpen &&
      layout.dockTab === 'terminal' &&
      this.current !== undefined &&
      panes(this.current.tree).includes(session)
    );
  }

  /** Opens a terminal and shows it. */
  async open(
    server: string,
    request: TerminalRequest = { kind: 'terminal' },
    options: OpenOptions = {},
  ): Promise<TerminalSession> {
    // Loaded with the first terminal; the app starts faster without it.
    const { TerminalSession } = await import('./terminal-session.svelte');
    const session: TerminalSession = new TerminalSession(server, request, {
      input: (text) => this.#input(session, text),
      output: () => {
        if (!this.isVisible(session)) session.unseen = true;
      },
      bell: () => this.#bell(session),
      ended: () => this.close(session),
      key: (event) => this.#key(session, event),
    });
    session.name = options.name ?? '';
    session.applyPreferences(this.zoom);
    const { beside } = options;
    const tab = beside && this.tabs.find((entry) => panes(entry.tree).includes(beside.session));
    if (beside && tab) {
      tab.tree = split(tab.tree, beside.session, session, beside.direction);
      tab.active = session;
    } else {
      count += 1;
      this.tabs.push({ id: count, tree: { kind: 'pane', item: session }, active: session });
      this.#current = count;
    }
    layout.openDock('terminal');
    return session;
  }

  show(tab: TerminalTab): void {
    this.#current = tab.id;
    this.seen();
    tab.active.term.focus();
  }

  activate(tab: TerminalTab, session: TerminalSession): void {
    tab.active = session;
  }

  /** `share` is the part of the space that the first of two panes takes. */
  resizePane(tree: PaneTree<TerminalSession>, share: number): void {
    if (tree.kind === 'split') tree.share = Math.max(0.1, Math.min(0.9, share));
  }

  /** What is on the screen counts as seen. */
  seen(): void {
    if (!this.current) return;
    for (const session of panes(this.current.tree)) {
      if (this.isVisible(session)) session.unseen = session.rang = false;
    }
  }

  close(session: TerminalSession): void {
    session.close();
    const index = this.tabs.findIndex((tab) => panes(tab.tree).includes(session));
    const tab = this.tabs[index];
    if (!tab) return;
    const tree = without(tab.tree, session);
    if (tree) {
      tab.tree = tree;
      if (tab.active === session) tab.active = panes(tree)[0] ?? tab.active;
      tab.active.term.focus();
    } else {
      this.tabs.splice(index, 1);
      if (this.#current === tab.id) this.#current = this.tabs[Math.max(0, index - 1)]?.id;
    }
    if (this.joined.length < 2) this.stopBroadcast();
  }

  closeTab(tab: TerminalTab): void {
    for (const session of panes(tab.tree)) this.close(session);
  }

  moveTab(tab: TerminalTab, to: number): void {
    const rest = this.tabs.filter((entry) => entry.id !== tab.id);
    rest.splice(Math.max(0, Math.min(to, rest.length)), 0, tab);
    this.tabs = rest;
  }

  step(by: 1 | -1): void {
    const index = this.tabs.findIndex((tab) => tab.id === this.current?.id);
    const next = this.tabs[(index + by + this.tabs.length) % this.tabs.length];
    if (next) this.show(next);
  }

  broadcast(sessions: TerminalSession[]): void {
    for (const session of this.all) session.joined = sessions.includes(session);
    this.broadcasting = sessions.length > 1;
  }

  stopBroadcast(): void {
    this.broadcasting = false;
    for (const session of this.all) session.joined = false;
  }

  #input(from: TerminalSession, text: string): boolean {
    if (!this.broadcasting || !from.joined) return false;
    // Answers of the terminal to a program are for that program only.
    // eslint-disable-next-line no-control-regex
    if (/^\x1b(\[[?>\d;]*[cRnyIO]|\]|P)/.test(text)) return false;
    for (const session of this.joined) session.type(text);
    return true;
  }

  #bell(session: TerminalSession): void {
    if (this.isVisible(session) && document.hasFocus()) return;
    session.rang = true;
    const settings = preferences.current;
    if (!settings?.bell_notifications) return;
    if (Date.now() - (this.#rang.get(session.key) ?? 0) < BELL_PAUSE_MS) return;
    this.#rang.set(session.key, Date.now());
    const where = settings.notification_names ? this.label(session) : 'a terminal';
    void notifyInBackground('Terminal', `The bell rang in ${where}.`);
  }

  setZoom(zoom: number): void {
    this.zoom = Math.max(-6, Math.min(20, zoom));
    for (const session of this.all) session.applyPreferences(this.zoom);
  }

  /** Asks before several lines are pasted, because each of them may run. */
  paste(session: TerminalSession, text: string): void {
    if (!text) return;
    const lines = /[\r\n]/.test(text);
    if (lines && preferences.current?.paste_preview !== false) this.pasting = { session, text };
    else session.paste(text);
  }

  async copy(session: TerminalSession): Promise<void> {
    const text = session.term.getSelection();
    if (text) await navigator.clipboard.writeText(text);
  }

  /** Keys of the terminal itself. Returns false when the shell must not get them. */
  #key(session: TerminalSession, event: KeyboardEvent): boolean {
    const actions: Record<string, () => void> = {
      'mod+shift+c': () => void this.copy(session),
      'mod+shift+f': () => (this.searching = true),
      'mod+shift+t': () => void this.open(session.server),
      'mod+shift+w': () => this.close(session),
      'mod+shift+d': () => void this.splitPane(session, 'row'),
      'mod+shift+e': () => void this.splitPane(session, 'column'),
      'mod+=': () => this.setZoom(this.zoom + 1),
      'mod+-': () => this.setZoom(this.zoom - 1),
      'mod+0': () => this.setZoom(0),
      'ctrl+tab': () => this.step(1),
      'ctrl+shift+tab': () => this.step(-1),
    };
    // The browser pastes by itself when the terminal leaves these keys alone.
    if (matchesShortcut(event, 'mod+shift+v')) return false;
    const found = Object.entries(actions).find(([keys]) => matchesShortcut(event, keys));
    if (!found) return true;
    event.preventDefault();
    event.stopPropagation();
    if (event.type === 'keydown') found[1]();
    return false;
  }

  splitPane(session: TerminalSession, direction: 'row' | 'column'): Promise<TerminalSession> {
    const folder = session.folder;
    return this.open(
      session.server,
      { ...session.request, ...(folder === undefined ? {} : { folder }) },
      { beside: { session, direction } },
    );
  }

  /** The terminal last used on a server. */
  lastOn(server: string): TerminalSession | undefined {
    const active = this.current?.active;
    if (active?.server === server && active.state === 'open') return active;
    return this.all.findLast((session) => session.server === server && session.state === 'open');
  }

  /** Types the command that goes to a folder into a terminal. */
  async changeFolder(session: TerminalSession, path: string): Promise<void> {
    try {
      await serverCall(session.server, 'terminals', { do: 'cd', id: session.streamId, path });
      const tab = this.tabs.find((entry) => panes(entry.tree).includes(session));
      layout.openDock('terminal');
      if (tab) {
        tab.active = session;
        this.show(tab);
      }
    } catch (thrown) {
      report(thrown);
    }
  }
}

export const terminals = new Terminals();
