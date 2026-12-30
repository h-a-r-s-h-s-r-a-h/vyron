<script lang="ts">
  import { Button, Checkbox, Dialog, EmptyState, ErrorState, toasts } from '$lib/design';
  import { type Server, serverCall } from '$lib/ipc';
  import { report, servers } from '$lib/stores/servers.svelte';

  interface Props {
    server: Server;
  }

  let { server }: Props = $props();

  const status = $derived(servers.status(server.id));
  let diagnostics = $state<string>();
  let hideHost = $state(false);

  async function diagnose() {
    try {
      diagnostics = await serverCall<string>(server.id, 'server', {
        do: 'diagnostics',
        hide_host: hideHost,
      });
    } catch (thrown) {
      report(thrown);
    }
  }

  async function copy() {
    await navigator.clipboard.writeText(diagnostics ?? '');
    toasts.ok('Diagnostics copied.');
  }
</script>

{#if status.state === 'connecting'}
  <EmptyState message="Connecting to {server.name}" detail="{server.host}:{server.port}">
    {#snippet action()}
      <Button onclick={() => servers.disconnect(server.id)}>Cancel</Button>
    {/snippet}
  </EmptyState>
{:else if status.host_key}
  <ErrorState
    message={status.host_key.trusted_fingerprint
      ? 'The host key has changed, so VYRON did not connect.'
      : 'This server has not been trusted yet.'}
  >
    {#snippet action()}
      <Button variant="primary" onclick={() => servers.connect(server.id)}>Check the key</Button>
    {/snippet}
  </ErrorState>
{:else if status.error}
  <ErrorState
    message={status.error.message}
    hint={status.state === 'reconnecting'
      ? `Trying again in ${status.retry_in ?? 1} seconds.`
      : status.error.hint}
    detail={status.error.detail}
  >
    {#snippet action()}
      <div class="actions">
        <Button variant="primary" onclick={() => servers.connect(server.id)}>Try now</Button>
        <Button onclick={() => servers.edit(server)}>Edit server</Button>
        <Button onclick={diagnose}>Diagnostics</Button>
      </div>
    {/snippet}
  </ErrorState>
{:else}
  <EmptyState message="{server.name} is not connected." detail="{server.host}:{server.port}">
    {#snippet action()}
      <Button variant="primary" onclick={() => servers.connect(server.id)}>Connect</Button>
    {/snippet}
  </EmptyState>
{/if}

{#if diagnostics !== undefined}
  <Dialog open title="Connection diagnostics" onclose={() => (diagnostics = undefined)} width="lg">
    <p>Contains no password or key. Check it before you pass it on.</p>
    <Checkbox label="Hide the address of the server" bind:checked={hideHost} onchange={diagnose} />
    <pre class="selectable">{diagnostics}</pre>
    {#snippet footer()}<Button variant="primary" onclick={copy}>Copy</Button>{/snippet}
  </Dialog>
{/if}

<style>
  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: var(--s-2);
  }
  pre {
    margin: 0;
    padding: var(--s-3);
    border-radius: var(--r-1);
    background: var(--bg-0);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
