<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { HTMLButtonAttributes } from 'svelte/elements';

  interface Props extends HTMLButtonAttributes {
    /**
     * `brand`: the single most important action on a screen (gradient edge and glow).
     * `primary`: the main action of a dialog or panel. `danger`: destructive actions.
     */
    variant?: 'brand' | 'primary' | 'secondary' | 'ghost' | 'danger';
    size?: 'md' | 'lg';
    /** Shows a spinner and blocks clicks while something is in progress. */
    loading?: boolean;
    children: Snippet;
  }

  let {
    variant = 'secondary',
    size = 'md',
    loading = false,
    type = 'button',
    disabled = false,
    children,
    class: className,
    ...rest
  }: Props = $props();
</script>

<button
  {type}
  class={['btn', variant, size, className]}
  disabled={disabled || loading}
  aria-busy={loading || undefined}
  {...rest}
>
  {#if loading}<span class="spinner" aria-hidden="true"></span>{/if}
  {@render children()}
</button>

<style>
  .btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--s-2);
    height: var(--hit);
    padding: 0 var(--s-3);
    border: 1px solid var(--line-strong);
    border-radius: var(--r-1);
    background: var(--bg-2);
    color: var(--text-0);
    font-weight: 500;
    white-space: nowrap;
    transition:
      background var(--dur-1) var(--ease),
      border-color var(--dur-1) var(--ease),
      box-shadow var(--dur-2) var(--ease),
      color var(--dur-1) var(--ease);
  }
  .btn:hover:not(:disabled) {
    background: var(--bg-3);
  }
  .btn:disabled {
    opacity: 0.5;
  }
  .lg {
    height: 40px;
    padding: 0 var(--s-5);
    font-size: var(--fs-14);
  }

  .primary {
    border-color: var(--accent);
    background: var(--accent);
    color: var(--on-accent);
  }
  .primary:hover:not(:disabled) {
    border-color: var(--accent-hover);
    background: var(--accent-hover);
  }

  /* Solid fill keeps the label readable; the logo gradient is spent on the edge only. */
  .brand {
    border-color: transparent;
    background:
      linear-gradient(var(--accent), var(--accent)) padding-box,
      var(--brand-gradient) border-box;
    color: var(--on-accent);
  }
  .brand:hover:not(:disabled) {
    background:
      linear-gradient(var(--accent-hover), var(--accent-hover)) padding-box,
      var(--brand-gradient) border-box;
    box-shadow: 0 0 20px var(--glow);
  }

  .ghost {
    border-color: transparent;
    background: transparent;
    color: var(--text-1);
  }
  .ghost:hover:not(:disabled) {
    color: var(--text-0);
  }

  .danger {
    border-color: var(--danger-line);
    background: var(--danger-soft);
    color: var(--danger);
  }
  .danger:hover:not(:disabled) {
    background: var(--danger-soft-hover);
  }

  .spinner {
    width: 12px;
    height: 12px;
    border: 2px solid currentColor;
    border-right-color: transparent;
    border-radius: var(--r-round);
    animation: spin 700ms linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
