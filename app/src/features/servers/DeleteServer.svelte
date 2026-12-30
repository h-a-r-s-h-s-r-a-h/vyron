<script lang="ts">
  import { ConfirmDialog, toasts } from '$lib/design';
  import { appCall, type Server } from '$lib/ipc';
  import { layout } from '$lib/stores/layout.svelte';
  import { report, servers } from '$lib/stores/servers.svelte';

  interface Props {
    server: Server | undefined;
    onclose: () => void;
  }

  let { server, onclose }: Props = $props();

  async function remove() {
    if (!server) return;
    const { id, name } = server;
    onclose();
    try {
      await appCall({ do: 'delete_server', id });
      if (layout.serverId === id) layout.show('home');
      await servers.load();
      toasts.ok(`${name} deleted from VYRON.`);
    } catch (thrown) {
      report(thrown);
    }
  }
</script>

{#if server}
  <ConfirmDialog
    open
    destructive
    title="Delete {server.name}?"
    message="VYRON forgets this server and its saved login. Nothing changes on the server itself."
    confirmLabel="Delete server"
    {...server.production ? { requireText: server.name } : {}}
    onconfirm={remove}
    oncancel={onclose}
  />
{/if}
