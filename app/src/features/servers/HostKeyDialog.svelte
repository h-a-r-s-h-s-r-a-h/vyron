<script lang="ts">
  import { Button, Dialog } from '$lib/design';
  import { appCall, type HostKey, type Server } from '$lib/ipc';
  import { report, servers } from '$lib/stores/servers.svelte';

  interface Props {
    server: Server;
    hostKey: HostKey;
  }

  let { server, hostKey }: Props = $props();
  const changed = $derived(hostKey.trusted_fingerprint !== null);

  const close = () => (servers.dismissedKeys[server.id] = true);

  async function trust() {
    const { host, port, key } = hostKey;
    try {
      await appCall({ do: 'trust_key', host, port, key });
      await servers.connect(server.id);
    } catch (thrown) {
      report(thrown);
    }
  }
</script>

<Dialog
  open
  title={changed
    ? `The host key of ${server.name} has changed`
    : `First connection to ${server.name}`}
  onclose={close}
>
  <div class="text">
    {#if changed}
      <p class="danger">
        <strong>Someone may be intercepting this connection.</strong> It can also mean that the server
        was reinstalled. VYRON has not sent your login.
      </p>
      <p>Replace the key only if you know why it changed, or have checked it another way.</p>
    {:else}
      <p>
        Compare this fingerprint with the one your provider shows. If it matches, the server is the
        one you expect.
      </p>
    {/if}
    <dl>
      <dt>Server</dt>
      <dd><code class="selectable">{hostKey.host}:{hostKey.port}</code></dd>
      {#if hostKey.trusted_fingerprint}
        <dt>Trusted until now</dt>
        <dd><code class="selectable">{hostKey.trusted_fingerprint}</code></dd>
      {/if}
      <dt>{changed ? 'Shown now' : 'Fingerprint'}</dt>
      <dd><code class="selectable">{hostKey.fingerprint}</code></dd>
      <dt>Type</dt>
      <dd>{hostKey.algorithm}</dd>
    </dl>
  </div>
  {#snippet footer()}
    <Button onclick={close}>Cancel</Button>
    <Button variant={changed ? 'danger' : 'primary'} onclick={trust}>
      {changed ? 'Replace trusted key' : 'Trust and connect'}
    </Button>
  {/snippet}
</Dialog>

<style>
  .text {
    display: grid;
    gap: var(--s-3);
    color: var(--text-1);
  }
  .danger {
    color: var(--danger);
  }
  dl {
    display: grid;
    gap: var(--s-1);
    margin: 0;
  }
  dt {
    margin-top: var(--s-2);
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  dd {
    margin: 0;
    color: var(--text-0);
    overflow-wrap: anywhere;
  }
</style>
