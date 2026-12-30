<script lang="ts">
  import { SvelteSet } from 'svelte/reactivity';

  import { Button, Checkbox, Dialog } from '$lib/design';
  import { panes } from '$lib/stores/terminal-layout';
  import { terminals } from '$lib/stores/terminals.svelte';

  let { onclose }: { onclose: () => void } = $props();

  // The panes one can see are the likely choice.
  const chosen = new SvelteSet(terminals.current ? panes(terminals.current.tree) : []);
</script>

<Dialog open title="Type into several terminals" {onclose} width="sm">
  <p>Everything you type in one of them goes to all of them, until you stop it.</p>
  {#each terminals.all as session (session.key)}
    <Checkbox
      label={terminals.label(session)}
      checked={chosen.has(session)}
      onchange={() => {
        if (!chosen.delete(session)) chosen.add(session);
      }}
    />
  {/each}
  {#snippet footer()}
    <Button onclick={onclose}>Cancel</Button>
    <Button
      variant="primary"
      disabled={chosen.size < 2}
      onclick={() => {
        terminals.broadcast([...chosen]);
        onclose();
      }}
    >
      Start
    </Button>
  {/snippet}
</Dialog>
