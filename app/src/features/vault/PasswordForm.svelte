<script lang="ts">
  import { Button, TextField } from '$lib/design';
  import { toIpcError } from '$lib/ipc';

  interface Props {
    submitLabel: string;
    /** Ask for the current password first. */
    askCurrent?: boolean;
    /** Ask for a new password, typed twice. */
    askNew?: boolean;
    newLabel?: string;
    currentLabel?: string;
    onsubmit: (current: string, password: string) => Promise<void>;
    oncancel?: () => void;
  }

  let {
    submitLabel,
    askCurrent = false,
    askNew = false,
    newLabel = 'Master password',
    currentLabel = 'Master password',
    onsubmit,
    oncancel,
  }: Props = $props();

  const MIN_LENGTH = 8;
  let current = $state('');
  let password = $state('');
  let repeat = $state('');
  let busy = $state(false);
  let error = $state('');
  let form = $state<HTMLFormElement>();

  $effect(() => form?.querySelector('input')?.focus());

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    error = '';
    if (askNew && password.length < MIN_LENGTH) error = `Use at least ${MIN_LENGTH} characters.`;
    else if (askNew && password !== repeat) error = 'The two passwords are not the same.';
    if (error) return;
    busy = true;
    try {
      await onsubmit(current, password);
    } catch (thrown) {
      error = toIpcError(thrown).message;
    } finally {
      // Never keep a password in the interface longer than needed.
      current = password = repeat = '';
      busy = false;
    }
  }
</script>

<form bind:this={form} onsubmit={submit}>
  {#if askCurrent}
    <TextField
      label={currentLabel}
      type="password"
      bind:value={current}
      error={askNew ? '' : error}
    />
  {/if}
  {#if askNew}
    <TextField
      label={askCurrent ? `New ${newLabel.toLowerCase()}` : newLabel}
      type="password"
      bind:value={password}
      hint="At least {MIN_LENGTH} characters. It cannot be recovered if you forget it."
    />
    <TextField label="Repeat the password" type="password" bind:value={repeat} {error} />
  {/if}
  <div class="buttons">
    {#if oncancel}<Button onclick={oncancel}>Cancel</Button>{/if}
    <Button type="submit" variant="primary" loading={busy}>{submitLabel}</Button>
  </div>
</form>

<style>
  form {
    display: grid;
    gap: var(--s-4);
    text-align: left;
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: var(--s-2);
  }
</style>
