import type { MenuItem } from '$lib/design';
import type { Server } from '$lib/ipc';
import { layout } from '$lib/stores/layout.svelte';
import { servers } from '$lib/stores/servers.svelte';
import { terminals } from '$lib/stores/terminals.svelte';

/** Actions on a saved server, the same in the server list and in its workspace. */
export function serverMenu(server: Server, remove: () => void): MenuItem[] {
  const { state } = servers.status(server.id);
  const online = state === 'connected' || state === 'connecting' || state === 'reconnecting';
  return [
    { label: 'Open', run: () => layout.openServer(server.id) },
    online
      ? { label: 'Disconnect', run: () => void servers.disconnect(server.id) }
      : { label: 'Connect', run: () => void servers.connect(server.id) },
    {
      label: 'Open terminal',
      disabled: server.read_only,
      run: () =>
        void terminals.open(server.id, {
          kind: 'terminal',
          ...(server.start_folder ? { folder: server.start_folder } : {}),
        }),
    },
    { label: 'Edit', separator: true, run: () => servers.edit(server) },
    { label: 'Duplicate', run: () => void servers.duplicate(server.id) },
    { label: 'Move up', run: () => void servers.move(server.id, -1) },
    { label: 'Move down', run: () => void servers.move(server.id, 1) },
    { label: 'Delete', separator: true, danger: true, run: remove },
  ];
}
