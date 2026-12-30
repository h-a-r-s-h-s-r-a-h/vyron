<script lang="ts">
  import { untrack } from 'svelte';

  import { Button, Dialog, ErrorState, Skeleton } from '$lib/design';
  import { type IpcError, type Server, toIpcError } from '$lib/ipc';
  import { docker } from '$lib/stores/docker.svelte';

  interface Props {
    server: Server;
    kind: 'image' | 'volume' | 'network';
    name: string;
    onclose: () => void;
  }

  let { server, kind, name, onclose }: Props = $props();

  let text = $state<string>();
  let failure = $state<IpcError>();

  $effect(() => {
    untrack(() => docker.call<unknown>(server.id, { do: 'inspect', kind, id: name }))
      .then((value) => (text = JSON.stringify(value, null, 2)))
      .catch((thrown: unknown) => (failure = toIpcError(thrown)));
  });
</script>

<Dialog open title={name.length > 40 ? name.slice(0, 12) : name} width="lg" {onclose}>
  {#if failure}
    <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail} />
  {:else if text}<pre class="selectable">{text}</pre>
  {:else}<Skeleton label="Reading" />{/if}
  {#snippet footer()}<Button variant="primary" onclick={onclose}>Close</Button>{/snippet}
</Dialog>

<style>
  pre {
    margin: 0;
    font-size: var(--fs-12);
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }
</style>
