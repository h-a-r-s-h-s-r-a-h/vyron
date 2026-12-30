import { toasts } from '$lib/design';
import { commands, type Command } from '$lib/stores/commands.svelte';
import { layout, type View } from '$lib/stores/layout.svelte';
import { servers } from '$lib/stores/servers.svelte';
import { terminals } from '$lib/stores/terminals.svelte';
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

/** One entry per server, and the ways to add one. Notes are searched too. Made for `$effect`. */
export function registerServerCommands(): () => void {
  return commands.register([
    ...servers.list.map((server) => ({
      id: `server.${server.id}`,
      title: server.name,
      group: 'Servers',
      keywords: [server.host, server.group, ...server.tags, server.notes].join(' '),
      run: () => layout.openServer(server.id),
    })),
    ...servers.connected
      .filter((server) => !server.read_only)
      .map((server) => ({
        id: `terminal.${server.id}`,
        title: `New terminal on ${server.name}`,
        group: 'Terminal',
        keywords: 'shell console ssh',
        run: () => void terminals.open(server.id),
      })),
    { id: 'server.add', title: 'Add server', group: 'Servers', run: () => servers.add() },
    {
      id: 'server.import',
      title: 'Import servers from the SSH configuration',
      group: 'Servers',
      run: () => (servers.importing = true),
    },
    {
      id: 'server.logins',
      title: 'Saved logins',
      group: 'Servers',
      keywords: 'identity password key user',
      run: () => (servers.managingLogins = true),
    },
  ]);
}

/** Registers the commands that exist as soon as the window is open. Returns the undo function. */
export function registerShellCommands(): () => void {
  return commands.register(SHELL_COMMANDS);
}
