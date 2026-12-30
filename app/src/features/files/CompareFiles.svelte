<script lang="ts">
  import { untrack } from 'svelte';

  import { type FileDocument } from '$lib/ipc';
  import type { FilePane } from '$lib/stores/files.svelte';
  import { report } from '$lib/stores/servers.svelte';

  import CompareDialog from '../editor/CompareDialog.svelte';

  interface Props {
    pane: FilePane;
    left: string;
    right: string;
    onclose: () => void;
  }

  let { pane, left, right, onclose }: Props = $props();

  let texts = $state.raw<[string, string]>();
  $effect(() => {
    void untrack(async () => {
      try {
        const [a, b] = await Promise.all(
          ([left, right] as const).map((path) => pane.call<FileDocument>({ do: 'read', path })),
        );
        texts = [a?.text ?? '', b?.text ?? ''];
      } catch (thrown) {
        report(thrown);
        onclose();
      }
    });
  });
  const mask = $derived([left, right].some((path) => /(^|[/.])env(\.|$)/.test(path)));
</script>

{#if texts}
  <CompareDialog
    title="Compare two files"
    left={{ label: left, text: texts[0] }}
    right={{ label: right, text: texts[1] }}
    {mask}
    {onclose}
  />
{/if}
