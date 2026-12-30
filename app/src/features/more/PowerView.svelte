<script lang="ts">
  import { Button, toasts } from '$lib/design';
  import { serverCall } from '$lib/ipc';
  import { metrics } from '$lib/stores/metrics.svelte';
  import { report, servers } from '$lib/stores/servers.svelte';

  import type { PartProps } from './part';

  let { server, mayAct, ask }: PartProps = $props();

  const facts = $derived(metrics.facts(server.id));

  async function act(action: 'reboot' | 'shutdown') {
    try {
      await serverCall(server.id, 'packages', { do: 'power', action });
      if (action === 'shutdown') await servers.disconnect(server.id);
      toasts.ok(
        action === 'reboot'
          ? `${server.name} restarts. VYRON connects again when it is back.`
          : `${server.name} shuts down.`,
      );
    } catch (thrown) {
      report(thrown);
    }
  }
  const askTo = (action: 'reboot' | 'shutdown') =>
    ask({
      title: action === 'reboot' ? `Restart ${server.name}?` : `Shut ${server.name} down?`,
      message:
        action === 'reboot'
          ? 'Everything on it stops and comes back after a minute or more. Programs that do not start with the server stay off.'
          : 'Everything on it stops. VYRON cannot switch it on again: that takes the panel of your provider, or somebody at the machine.',
      confirmLabel: action === 'reboot' ? 'Restart' : 'Shut down',
      destructive: true,
      name: server.name,
      always: true,
      run: () => void act(action),
    });
</script>

<div class="entry">
  <div class="text">
    <strong>Restart</strong>
    <span class={facts?.reboot ? 'warn' : 'quiet'}>
      {facts?.reboot ? 'Needed to finish updates.' : 'Not needed at the moment.'}
    </span>
  </div>
  <Button variant="danger" disabled={!mayAct} onclick={() => askTo('reboot')}>Restart</Button>
</div>
<div class="entry">
  <div class="text">
    <strong>Shut down</strong>
    <span class="quiet">It stays off until somebody switches it on elsewhere.</span>
  </div>
  <Button variant="danger" disabled={!mayAct} onclick={() => askTo('shutdown')}>Shut down</Button>
</div>
