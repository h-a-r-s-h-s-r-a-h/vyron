<script lang="ts">
  import Button from './Button.svelte';
  import Checkbox from './Checkbox.svelte';
  import Dialog from './Dialog.svelte';
  import TextField from './TextField.svelte';

  interface Props {
    open: boolean;
    /** Names the object and the server: "Delete container api-1 on prod-eu?" */
    title: string;
    /** What will happen, and whether it can be undone. */
    message: string;
    /** The verb of the action, e.g. "Delete". Never "OK" or "Yes". */
    confirmLabel: string;
    /** Destructive actions get the danger style. */
    destructive?: boolean;
    /**
     * When set, the user must type exactly this text before the action is enabled.
     * Used on production servers.
     */
    requireText?: string;
    /** A choice that belongs to the action: “Also delete its volumes”. */
    option?: string;
    busy?: boolean;
    onconfirm: (option: boolean) => void;
    oncancel: () => void;
  }

  let {
    open,
    title,
    message,
    confirmLabel,
    destructive = false,
    requireText,
    option,
    busy = false,
    onconfirm,
    oncancel,
  }: Props = $props();

  let typed = $state('');
  let chosen = $state(false);
  let cancelButton = $state<HTMLDivElement>();
  const unlocked = $derived(requireText === undefined || typed === requireText);

  $effect(() => {
    if (open) {
      typed = '';
      chosen = false;
      // The safe choice has the focus, so Enter never triggers the action by accident.
      queueMicrotask(() => cancelButton?.querySelector('button')?.focus());
    }
  });
</script>

<Dialog {open} {title} onclose={oncancel} width="sm">
  <p class="message selectable">{message}</p>
  {#if option}<Checkbox label={option} bind:checked={chosen} />{/if}
  {#if requireText !== undefined}
    <form class="guard" onsubmit={(event) => event.preventDefault()}>
      <p>Type <code class="selectable">{requireText}</code> to continue.</p>
      <TextField label="Confirmation text" hideLabel mono bind:value={typed} />
    </form>
  {/if}
  {#snippet footer()}
    <div bind:this={cancelButton}><Button onclick={oncancel}>Cancel</Button></div>
    <Button
      variant={destructive ? 'danger' : 'primary'}
      disabled={!unlocked}
      loading={busy}
      onclick={() => onconfirm(chosen)}
    >
      {confirmLabel}
    </Button>
  {/snippet}
</Dialog>

<style>
  .message {
    color: var(--text-1);
    overflow-wrap: anywhere;
  }
  .guard {
    display: grid;
    gap: var(--s-2);
    margin-top: var(--s-4);
    color: var(--text-1);
  }
  code {
    padding: 1px var(--s-1);
    border-radius: 4px;
    background: var(--bg-3);
    color: var(--text-0);
  }
</style>
