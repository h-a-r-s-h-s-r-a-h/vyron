import { toasts } from '$lib/design';
import { HERE } from '$lib/ipc';
import { commands, type Command } from '$lib/stores/commands.svelte';
import { files } from '$lib/stores/files.svelte';
import { layout, type View } from '$lib/stores/layout.svelte';
import { servers } from '$lib/stores/servers.svelte';
import { preferences } from '$lib/stores/settings.svelte';
import { snippets } from '$lib/stores/snippets.svelte';
import { terminals } from '$lib/stores/terminals.svelte';
import { session } from '$lib/stores/session.svelte';
import { ui } from '$lib/stores/ui.svelte';

import { MORE_VIEWS } from '../more/part';
import { TABS } from '../workspace/tabs';

function openFolder(server: string, path: string): void {
  layout.openServer(server, 'files');
  void files.pane(server).open(path);
}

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
    shortcut: 'ctrl+`',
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
    id: 'shortcuts.open',
    title: 'Keyboard shortcuts',
    group: 'General',
    shortcut: '?',
    keywords: 'keys help',
    run: () => (ui.shortcutsOpen = true),
  },
  {
    id: 'terminal.here',
    title: 'New terminal on this computer',
    group: 'Terminal',
    keywords: 'local shell console',
    run: () => void terminals.open(HERE),
  },
  {
    id: 'tour.open',
    title: 'Show the first steps',
    group: 'General',
    keywords: 'tour help start',
    run: () => void preferences.setTour(true),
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

/** The views of the server on screen, and the saved snippets. Made for `$effect`. */
export function registerPlaceCommands(): () => void {
  const server = layout.serverId ? servers.get(layout.serverId) : undefined;
  return commands.register([
    ...(server
      ? [
          ...TABS.map(({ id, label }) => ({
            id: `tab.${id}`,
            title: `${label} of ${server.name}`,
            group: 'Go to',
            run: () => layout.openServer(server.id, id),
          })),
          ...MORE_VIEWS.map(({ id, label }) => ({
            id: `more.${id}`,
            title: `${label} of ${server.name}`,
            group: 'Go to',
            run: () => {
              layout.more = id;
              layout.openServer(server.id, 'more');
            },
          })),
          ...server.bookmarks.map((path) => ({
            id: `bookmark.${path}`,
            title: `${path} on ${server.name}`,
            group: 'Folder',
            keywords: 'bookmark',
            run: () => openFolder(server.id, path),
          })),
        ]
      : []),
    ...servers.snippets.map((snippet) => ({
      id: `snippet.${snippet.id}`,
      title: snippet.name,
      group: 'Snippet',
      keywords: `${snippet.description} ${snippet.script}`,
      run: () => snippets.ask({ snippet, ...(server ? { server: server.id } : {}) }),
    })),
  ]);
}

/** What the search text itself could mean on the server on screen: a path, or a name of a file. */
export function commandsFor(text: string): Command[] {
  const server = layout.serverId ? servers.get(layout.serverId) : undefined;
  const wanted = text.trim();
  if (!server || !servers.probe(server.id) || wanted.length < 2) return [];
  if (wanted.startsWith('/')) {
    const folder: Command = {
      id: 'path.folder',
      title: `Go to ${wanted} on ${server.name}`,
      group: 'Folder',
      run: () => openFolder(server.id, wanted),
    };
    const file: Command = {
      id: 'path.file',
      title: `Edit ${wanted} on ${server.name}`,
      group: 'File',
      run: () => void files.edit(server.id, wanted),
    };
    // A name with a dot is mostly a file.
    return /\.[^/]*$/.test(wanted) ? [file, folder] : [folder, file];
  }
  return [
    {
      id: 'path.search',
      title: `Search files named “${wanted}” on ${server.name}`,
      group: 'File',
      run: () => {
        layout.openServer(server.id, 'files');
        files.pane(server.id).dialog = { kind: 'search', name: wanted };
      },
    },
  ];
}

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
