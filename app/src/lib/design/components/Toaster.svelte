<script lang="ts">
  import CircleAlert from '@lucide/svelte/icons/circle-alert';
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import Info from '@lucide/svelte/icons/info';
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
  import X from '@lucide/svelte/icons/x';

  import { toasts } from '../toasts.svelte';
  import Button from './Button.svelte';
  import IconButton from './IconButton.svelte';

  const ICONS = { info: Info, ok: CircleCheck, warn: TriangleAlert, error: CircleAlert } as const;
</script>

<!-- Server text (file names, command output) may appear in messages: it is rendered as text only. -->
<div class="toaster" role="region" aria-label="Notifications">
  {#each toasts.items as toast (toast.id)}
    {const Icon = $derived(ICONS[toast.tone])}
    <div class={['toast', toast.tone]} role={toast.tone === 'error' ? 'alert' : 'status'}>
      <span class="icon" aria-hidden="true"><Icon size={16} /></span>
      <div class="text selectable">
        <p class="message">{toast.message}</p>
        {#if toast.hint}<p class="hint">{toast.hint}</p>{/if}
      </div>
      {#if toast.action}
        {const action = $derived(toast.action)}
        <Button
          onclick={() => {
            action.run();
            toasts.dismiss(toast.id);
          }}
        >
          {action.label}
        </Button>
      {/if}
      <IconButton label="Dismiss" placement="left" onclick={() => toasts.dismiss(toast.id)}>
        <X size={14} />
      </IconButton>
    </div>
  {/each}
</div>

<style>
  .toaster {
    position: fixed;
    right: var(--s-4);
    bottom: var(--s-4);
    z-index: var(--z-toast);
    display: grid;
    gap: var(--s-2);
    width: min(420px, calc(100vw - var(--s-8)));
    pointer-events: none;
  }
  .toast {
    display: flex;
    align-items: flex-start;
    gap: var(--s-3);
    padding: var(--s-2) var(--s-2) var(--s-2) var(--s-3);
    border: 1px solid var(--line-strong);
    border-radius: var(--r-2);
    background: var(--bg-2);
    box-shadow: var(--shadow-2);
    pointer-events: auto;
    animation: slide var(--dur-3) var(--ease);
  }
  .icon {
    margin-top: var(--s-2);
    color: var(--info);
  }
  .ok .icon {
    color: var(--ok);
  }
  .warn .icon {
    color: var(--warn);
  }
  .error .icon {
    color: var(--danger);
  }
  .text {
    flex: 1;
    min-width: 0;
    padding: 6px 0;
    overflow-wrap: anywhere;
  }
  .hint {
    color: var(--text-1);
    font-size: var(--fs-12);
  }
  @keyframes slide {
    from {
      opacity: 0;
      transform: translateY(8px);
    }
  }
</style>
