<script lang="ts">
  import { Button, Checkbox, Dialog } from '$lib/design';
  import { formatBytes, formatTime } from '$lib/format';
  import type { Conflict } from '$lib/ipc';
  import { baseName, parentOf } from '$lib/paths';
  import { transfers } from '$lib/stores/transfers.svelte';

  interface Props {
    conflict: Conflict;
  }

  let { conflict }: Props = $props();
  let all = $state(false);

  const newer = $derived(conflict.incoming.modified - conflict.existing.modified);
  const resolve = (choice: 'replace' | 'newer' | 'skip' | 'keep_both') =>
    transfers.resolve(conflict.id, choice, all);
</script>

<Dialog
  open
  title="“{baseName(conflict.path)}” is already there"
  onclose={() => transfers.cancel(conflict.transfer)}
>
  <p class="where">In <code class="selectable">{parentOf(conflict.path)}</code></p>
  <table>
    <thead>
      <tr><th></th><th scope="col">Size</th><th scope="col">Changed</th><th></th></tr>
    </thead>
    <tbody>
      <tr>
        <th scope="row">On the server</th>
        <td>{formatBytes(conflict.existing.size)}</td>
        <td>{formatTime(conflict.existing.modified)}</td>
        <td>{newer < 0 ? 'newer' : ''}</td>
      </tr>
      <tr>
        <th scope="row">Your file</th>
        <td>{formatBytes(conflict.incoming.size)}</td>
        <td>{formatTime(conflict.incoming.modified)}</td>
        <td>{newer > 0 ? 'newer' : ''}</td>
      </tr>
    </tbody>
  </table>
  <Checkbox label="Do the same for all others in this transfer" bind:checked={all} />
  {#snippet footer()}
    <Button onclick={() => resolve('skip')}>Skip</Button>
    <Button onclick={() => resolve('keep_both')}>Keep both</Button>
    <Button onclick={() => resolve('newer')}>Replace if newer</Button>
    <Button variant="danger" onclick={() => resolve('replace')}>Replace</Button>
  {/snippet}
</Dialog>

<style>
  .where {
    color: var(--text-1);
    overflow-wrap: anywhere;
  }
  table {
    width: 100%;
    margin: var(--s-3) 0;
    border-collapse: collapse;
  }
  th,
  td {
    padding: var(--s-2);
    border-bottom: var(--border);
    font-weight: 400;
    text-align: left;
  }
  thead th {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
</style>
