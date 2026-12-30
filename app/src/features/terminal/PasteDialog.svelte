<script lang="ts">
  import { Button, Dialog, TextArea } from '$lib/design';
  import { terminals } from '$lib/stores/terminals.svelte';

  const pasting = $derived(terminals.pasting);
  let text = $derived(pasting?.text ?? '');
  const lines = $derived(text.replace(/\r?\n$/, '').split(/\r\n|\r|\n/).length);
  const several = $derived(terminals.broadcasting && pasting?.session.joined);

  function close() {
    const session = pasting?.session;
    terminals.pasting = undefined;
    session?.term.focus();
  }

  function paste() {
    pasting?.session.paste(text);
    close();
  }
</script>

{#if pasting}
  <Dialog open title="Paste {lines} {lines === 1 ? 'line' : 'lines'}?" onclose={close} width="lg">
    <p>
      Into {several ? `${terminals.joined.length} terminals` : terminals.label(pasting.session)}.
      Each line can run as a command.
    </p>
    <TextArea label="Text" mono rows={12} bind:value={text} />
    {#snippet footer()}
      <Button onclick={close}>Cancel</Button>
      <Button variant="primary" onclick={paste}>Paste</Button>
    {/snippet}
  </Dialog>
{/if}
