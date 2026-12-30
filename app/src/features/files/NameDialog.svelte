<script lang="ts">
  import { untrack } from 'svelte';

  import { Button, Dialog, TextField } from '$lib/design';
  import { type IpcError, toIpcError } from '$lib/ipc';

  interface Props {
    title: string;
    label: string;
    value?: string;
    /** A second field, for actions that need two things. */
    second?: { label: string; value: string };
    confirmLabel: string;
    /** Rejecting keeps the dialog open and shows why. */
    onsubmit: (value: string, second: string) => Promise<unknown>;
    onclose: () => void;
  }

  let { title, label, value = '', second, confirmLabel, onsubmit, onclose }: Props = $props();

  let text = $state(untrack(() => value));
  let other = $state(untrack(() => second?.value ?? ''));
  let busy = $state(false);
  let failure = $state<IpcError>();

  async function submit() {
    busy = true;
    failure = undefined;
    try {
      await onsubmit(text, other);
      onclose();
    } catch (thrown) {
      failure = toIpcError(thrown);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog open {title} {onclose} width="sm">
  <form
    id="name-form"
    onsubmit={(event) => {
      event.preventDefault();
      void submit();
    }}
  >
    <TextField
      {label}
      mono
      bind:value={text}
      autofocus
      {...failure ? { error: [failure.message, failure.hint].filter(Boolean).join(' ') } : {}}
    />
    {#if second}<TextField label={second.label} mono bind:value={other} />{/if}
  </form>
  {#snippet footer()}
    <Button onclick={onclose}>Cancel</Button>
    <Button type="submit" form="name-form" variant="primary" loading={busy} disabled={!text}>
      {confirmLabel}
    </Button>
  {/snippet}
</Dialog>

<style>
  form {
    display: grid;
    gap: var(--s-3);
  }
</style>
