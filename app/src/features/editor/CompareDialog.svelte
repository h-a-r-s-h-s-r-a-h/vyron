<script lang="ts">
  import { Button, Dialog } from '$lib/design';

  interface Props {
    title: string;
    left: { label: string; text: string };
    right: { label: string; text: string };
    /** Shows dots instead of the values of an env file. */
    mask: boolean;
    /** Without them there is nothing to do but to look. */
    confirmLabel?: string;
    onconfirm?: () => void;
    onclose: () => void;
  }

  let { title, left, right, mask, confirmLabel, onconfirm, onclose }: Props = $props();
  let host = $state<HTMLDivElement>();

  $effect(() => {
    if (!host) return;
    const parent = host;
    const [a, b, hide] = [left.text, right.text, mask];
    let stop = () => {};
    let closed = false;
    void import('./setup').then(({ createComparison }) => {
      if (closed) return;
      const merge = createComparison(parent, a, b, hide);
      stop = () => merge.destroy();
    });
    return () => {
      closed = true;
      stop();
    };
  });
</script>

<Dialog open {title} {onclose} width="xl">
  <div class="labels"><span>{left.label}</span><span>{right.label}</span></div>
  <div class="compare selectable" bind:this={host}></div>
  {#snippet footer()}
    <Button onclick={onclose}>Close</Button>
    {#if onconfirm}<Button variant="primary" onclick={onconfirm}>{confirmLabel}</Button>{/if}
  {/snippet}
</Dialog>

<style>
  .labels {
    display: grid;
    grid-template-columns: 1fr 1fr;
    margin-bottom: var(--s-2);
    color: var(--text-1);
    font-size: var(--fs-12);
  }
  .compare {
    border: var(--border);
    border-radius: var(--r-1);
    overflow: auto;
  }
</style>
