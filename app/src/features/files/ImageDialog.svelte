<script lang="ts">
  import { Button, Dialog, ErrorState, Skeleton } from '$lib/design';
  import { type IpcError, toIpcError } from '$lib/ipc';
  import { baseName } from '$lib/paths';
  import type { FilePane } from '$lib/stores/files.svelte';

  interface Props {
    pane: FilePane;
    path: string;
    ondownload: () => void;
    onclose: () => void;
  }

  let { pane, path, ondownload, onclose }: Props = $props();

  const TYPES: Record<string, string> = { jpg: 'jpeg', svg: 'svg+xml', ico: 'x-icon' };

  let source = $state<string>();
  let failure = $state<IpcError>();
  let broken = $state(false);

  $effect(() => {
    const extension = path.slice(path.lastIndexOf('.') + 1).toLowerCase();
    pane
      .call<string>({ do: 'image', path })
      // An image element runs no scripts, also not those inside an SVG.
      .then((data) => (source = `data:image/${TYPES[extension] ?? extension};base64,${data}`))
      .catch((thrown: unknown) => (failure = toIpcError(thrown)));
  });
</script>

<Dialog open title={baseName(path)} {onclose} width="lg">
  {#if failure}<ErrorState message={failure.message} hint={failure.hint} />
  {:else if broken}<ErrorState message="This image cannot be shown." hint="Download it instead." />
  {:else if !source}<Skeleton />
  {:else}<img src={source} alt={baseName(path)} onerror={() => (broken = true)} />{/if}
  {#snippet footer()}
    <Button onclick={ondownload}>Download</Button>
    <Button
      onclick={() => {
        onclose();
        void pane.openDocument(path);
      }}
    >
      Open as text
    </Button>
  {/snippet}
</Dialog>

<style>
  img {
    display: block;
    max-width: 100%;
    max-height: 60vh;
    margin: auto;
  }
</style>
