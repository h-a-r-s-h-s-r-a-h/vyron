<script lang="ts">
  import type { Snippet } from 'svelte';

  import X from '@lucide/svelte/icons/x';

  import IconButton from './IconButton.svelte';

  interface Props {
    open: boolean;
    title: string;
    /** Called when the dialog is dismissed (Esc, the close button, a click outside). */
    onclose: () => void;
    width?: 'sm' | 'md' | 'lg' | 'xl';
    children: Snippet;
    /** Buttons, right-aligned. Put the safe choice first. */
    footer?: Snippet;
  }

  let { open, title, onclose, width = 'md', children, footer }: Props = $props();

  const titleId = $props.id();
  let dialog = $state<HTMLDialogElement>();

  // The native <dialog> gives a focus trap, Esc handling and an inert page behind it.
  $effect(() => {
    if (!dialog) return;
    if (open && !dialog.open) dialog.showModal();
    if (!open && dialog.open) dialog.close();
  });

  function onBackdropClick(event: MouseEvent) {
    if (event.target === dialog) onclose();
  }
</script>

<dialog
  bind:this={dialog}
  class={width}
  aria-labelledby={titleId}
  oncancel={(event) => {
    event.preventDefault();
    onclose();
  }}
  onclick={onBackdropClick}
>
  {#if open}
    <header>
      <h2 id={titleId}>{title}</h2>
      <IconButton label="Close" onclick={onclose}><X size={16} /></IconButton>
    </header>
    <div class="body">{@render children()}</div>
    {#if footer}<footer>{@render footer()}</footer>{/if}
  {/if}
</dialog>

<style>
  dialog {
    width: min(480px, calc(100vw - var(--s-8)));
    max-height: calc(100vh - var(--s-12));
    padding: 0;
    border: 1px solid var(--line-strong);
    border-radius: var(--r-2);
    background: var(--bg-1);
    box-shadow: var(--shadow-2);
    color: var(--text-0);
    overflow: hidden;
  }
  dialog[open] {
    display: flex;
    flex-direction: column;
    animation: rise var(--dur-2) var(--ease);
  }
  dialog.sm {
    width: min(380px, calc(100vw - var(--s-8)));
  }
  dialog.lg {
    width: min(720px, calc(100vw - var(--s-8)));
  }
  dialog.xl {
    width: min(1200px, calc(100vw - var(--s-8)));
  }
  dialog::backdrop {
    background: var(--scrim);
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
    padding: var(--s-3) var(--s-3) var(--s-3) var(--s-5);
    border-bottom: var(--border);
  }
  h2 {
    font-size: var(--fs-14);
    overflow-wrap: anywhere;
  }
  .body {
    min-height: 0;
    padding: var(--s-5);
    overflow: auto;
  }
  footer {
    display: flex;
    justify-content: flex-end;
    gap: var(--s-2);
    padding: var(--s-3) var(--s-5);
    border-top: var(--border);
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
  /* Narrow windows: dialogs use the full height. */
  @media (max-width: 1023px) {
    dialog,
    dialog.sm,
    dialog.lg {
      height: calc(100vh - var(--s-4));
      max-height: none;
    }
    .body {
      flex: 1;
    }
  }
</style>
