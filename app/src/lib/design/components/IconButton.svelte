<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { HTMLButtonAttributes } from 'svelte/elements';

  import { shortcutText } from '../shortcut';
  import Tooltip from './Tooltip.svelte';

  interface Props extends Omit<HTMLButtonAttributes, 'aria-label'> {
    /** What the button does. Read by screen readers and shown as the tooltip. */
    label: string;
    shortcut?: string;
    /** Marks a toggle or the current item. */
    active?: boolean;
    placement?: 'top' | 'bottom' | 'right' | 'left';
    children: Snippet;
  }

  let {
    label,
    shortcut,
    active = false,
    placement = 'bottom',
    type = 'button',
    children,
    class: className,
    ...rest
  }: Props = $props();
</script>

<Tooltip text={label} {shortcut} {placement}>
  <button
    {type}
    class={['icon-btn', { active }, className]}
    aria-label={label}
    aria-keyshortcuts={shortcut ? shortcutText(shortcut, false) : undefined}
    {...rest}
  >
    {@render children()}
  </button>
</Tooltip>

<style>
  .icon-btn {
    display: inline-grid;
    place-items: center;
    width: var(--hit);
    height: var(--hit);
    flex: none;
    padding: 0;
    border: 0;
    border-radius: var(--r-1);
    background: transparent;
    color: var(--text-1);
    transition:
      background var(--dur-1) var(--ease),
      color var(--dur-1) var(--ease);
  }
  .icon-btn:hover:not(:disabled) {
    background: var(--bg-3);
    color: var(--text-0);
  }
  .icon-btn.active {
    background: var(--bg-3);
    color: var(--text-0);
  }
  .icon-btn:disabled {
    opacity: 0.5;
  }
</style>
