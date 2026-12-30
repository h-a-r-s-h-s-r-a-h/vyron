<script lang="ts">
  import { untrack } from 'svelte';

  import { Button, Dialog, ErrorState, Skeleton } from '$lib/design';
  import {
    type IpcError,
    type Server,
    serverCall,
    type Service,
    type ServiceDetail,
    type ServiceManager,
    toIpcError,
  } from '$lib/ipc';
  import { files } from '$lib/stores/files.svelte';

  interface Props {
    server: Server;
    manager: ServiceManager;
    service: Service;
    root: boolean;
    onclose: () => void;
  }

  let { server, manager, service, root, onclose }: Props = $props();

  let detail = $state.raw<ServiceDetail>();
  let failure = $state<IpcError>();

  $effect(() => {
    const request = untrack(() => ({ do: 'detail', manager, name: service.id, root }));
    serverCall<ServiceDetail>(
      untrack(() => server.id),
      'services',
      request,
    ).then(
      (read) => (detail = read),
      (thrown: unknown) => (failure = toIpcError(thrown)),
    );
  });
</script>

<Dialog open title="{service.name} on {server.name}" {onclose} width="lg">
  {#if failure}
    <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail} />
  {:else if !detail}
    <Skeleton rows={6} label="Reading the service" />
  {:else}
    <pre class="selectable" data-scroll-x>{detail.status || 'The manager says nothing.'}</pre>
    {#each detail.files as file (file.path)}
      <section>
        <header>
          <h3 class="selectable">{file.path}</h3>
          <Button
            onclick={() => {
              onclose();
              void files.editSystem(server.id, file.path);
            }}
          >
            Open in the editor
          </Button>
        </header>
        <pre class="selectable" data-scroll-x>{file.text}</pre>
      </section>
    {/each}
  {/if}
  {#snippet footer()}
    <Button variant="primary" onclick={onclose}>Close</Button>
  {/snippet}
</Dialog>

<style>
  pre {
    max-height: 320px;
    margin: 0;
    padding: var(--s-3);
    overflow: auto;
    border-radius: var(--r-1);
    background: var(--bg-0);
    font-size: var(--fs-12);
  }
  section {
    margin-top: var(--s-4);
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
    margin-bottom: var(--s-2);
  }
  h3 {
    font-family: var(--font-mono);
    font-size: var(--fs-12);
    overflow-wrap: anywhere;
  }
</style>
