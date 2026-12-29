import { toasts } from '$lib/design';
import { commands, type Command } from '$lib/stores/commands.svelte';
import { layout, type View } from '$lib/stores/layout.svelte';
import { session } from '$lib/stores/session.svelte';
import { ui } from '$lib/stores/ui.svelte';

const go = (view: View) => () => layout.show(view);

const SHELL_COMMANDS: Command[] = [
  {
    id: 'palette.open',
    title: 'Search or run a command',
    group: 'General',
    shortcut: 'mod+k',
    run: () => {
      ui.paletteOpen = !ui.paletteOpen;
    },
  },
  {
    id: 'view.home',
    title: 'All servers',
    group: 'Go to',
    keywords: 'home fleet overview',
    run: go('home'),
  },
  {
    id: 'view.accounts',
    title: 'Git accounts',
    group: 'Go to',
    keywords: 'github gitlab token',
    run: go('accounts'),
  },
  {
    id: 'view.snippets',
    title: 'Snippets',
    group: 'Go to',
    keywords: 'saved commands',
    run: go('snippets'),
  },
  {
    id: 'view.activity',
    title: 'Activity log',
    group: 'Go to',
    keywords: 'history audit',
    run: go('activity'),
  },
  {
    id: 'view.settings',
    title: 'Settings',
    group: 'Go to',
    keywords: 'preferences options',
    run: go('settings'),
  },
  {
    id: 'dock.toggle',
    title: 'Show or hide the dock',
    group: 'View',
    shortcut: 'mod+`',
    keywords: 'terminal output transfers logs panel',
    run: () => layout.toggleDock(),
  },
  {
    id: 'rail.toggle',
    title: 'Expand or collapse the server list',
    group: 'View',
    shortcut: 'mod+b',
    keywords: 'sidebar rail',
    run: () => layout.toggleRail(),
  },
  {
    id: 'vault.lock',
    title: 'Lock VYRON',
    group: 'General',
    shortcut: 'mod+shift+l',
    keywords: 'password vault',
    run: () => {
      if (session.appLock) void session.lock();
      else toasts.info('App lock is off.', { hint: 'Switch it on in Settings to lock VYRON.' });
    },
  },
  {
    id: 'about.open',
    title: 'About VYRON',
    group: 'General',
    keywords: 'version',
    run: () => {
      ui.aboutOpen = true;
    },
  },
];

/** Registers the commands that exist as soon as the window is open. Returns the undo function. */
export function registerShellCommands(): () => void {
  return commands.register(SHELL_COMMANDS);
}
