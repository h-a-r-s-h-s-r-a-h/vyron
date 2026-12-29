<script lang="ts">
  import type { Snippet } from 'svelte';

  import Kbd from './Kbd.svelte';

  interface Props {
    text: string;
    /** Optional shortcut shown after the text, in neutral form ("mod+k"). */
    shortcut?: string | undefined;
    placement?: 'top' | 'bottom' | 'right' | 'left';
    children: Snippet;
  }

  let { text, shortcut, placement = 'bottom', children }: Props = $props();

  const SHOW_DELAY_MS = 400;
  const GAP = 8;
  const id = $props.id();

  let host = $state<HTMLElement>();
  let bubble = $state<HTMLElement>();
  let open = $state(false);
  let x = $state(0);
  let y = $state(0);
  let timer: ReturnType<typeof setTimeout> | undefined;

  function place() {
    if (!host || !bubble) return;
    const target = (host.firstElementChild ?? host).getBoundingClientRect();
    const size = bubble.getBoundingClientRect();
    let left = target.left + target.width / 2 - size.width / 2;
    let top = target.bottom + GAP;
    if (placement === 'top') top = target.top - size.height - GAP;
    if (placement === 'right' || placement === 'left') {
      top = target.top + target.height / 2 - size.height / 2;
      left = placement === 'right' ? target.right + GAP : target.left - size.width - GAP;
    }
    // Never leave the window.
    x = Math.max(GAP, Math.min(left, window.innerWidth - size.width - GAP));
    y = Math.max(GAP, Math.min(top, window.innerHeight - size.height - GAP));
  }

  function show(delay: number) {
    clearTimeout(timer);
    timer = setTimeout(() => {
      open = true;
    }, delay);
  }

  function hide() {
    clearTimeout(timer);
    open = false;
  }

  $effect(() => {
    if (open) place();
  });

  $effect(() => () => clearTimeout(timer));
</script>

<span
  class="host"
  bind:this={host}
  onpointerenter={() => show(SHOW_DELAY_MS)}
  onpointerleave={hide}
  onpointerdown={hide}
  onfocusin={(event) => (event.target as Element).matches(':focus-visible') && show(0)}
  onfocusout={hide}
  onkeydown={(event) => event.key === 'Escape' && hide()}
  role="presentation"
  aria-describedby={open ? id : undefined}
>
  {@render children()}
</span>

{#if open}
  <span class="bubble" role="tooltip" {id} bind:this={bubble} style:left="{x}px" style:top="{y}px">
    {text}
    {#if shortcut}<Kbd {shortcut} />{/if}
  </span>
{/if}

<style>
  .host {
    display: contents;
  }
  .bubble {
    position: fixed;
    z-index: var(--z-tooltip);
    display: inline-flex;
    align-items: center;
    gap: var(--s-2);
    max-width: 280px;
    padding: var(--s-1) var(--s-2);
    border: 1px solid var(--line-strong);
    border-radius: var(--r-1);
    background: var(--bg-3);
    box-shadow: var(--shadow-2);
    color: var(--text-0);
    font-size: var(--fs-12);
    pointer-events: none;
    animation: appear var(--dur-1) var(--ease);
  }
  @keyframes appear {
    from {
      opacity: 0;
    }
  }
</style>
