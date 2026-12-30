<script lang="ts">
  import type { PaneTree } from '$lib/stores/terminal-layout';
  import type { TerminalSession } from '$lib/stores/terminal-session.svelte';
  import { type TerminalTab, terminals } from '$lib/stores/terminals.svelte';

  import Self from './PaneTreeView.svelte';
  import TerminalPane from './TerminalPane.svelte';

  interface Props {
    tab: TerminalTab;
    tree: PaneTree<TerminalSession>;
    onmenu: (event: MouseEvent, session: TerminalSession) => void;
  }

  let { tab, tree, onmenu }: Props = $props();

  let box = $state<HTMLDivElement>();
  let dragging = $state(false);

  function resize(share: number) {
    terminals.resizePane(tree, share);
  }

  function onpointermove(event: PointerEvent) {
    if (!dragging || !box || tree.kind !== 'split') return;
    const area = box.getBoundingClientRect();
    resize(
      tree.direction === 'row'
        ? (event.clientX - area.left) / area.width
        : (event.clientY - area.top) / area.height,
    );
  }

  function onkeydown(event: KeyboardEvent) {
    if (tree.kind !== 'split') return;
    if (event.key === 'ArrowLeft' || event.key === 'ArrowUp') resize(tree.share - 0.05);
    else if (event.key === 'ArrowRight' || event.key === 'ArrowDown') resize(tree.share + 0.05);
    else return;
    event.preventDefault();
  }
</script>

{#if tree.kind === 'pane'}
  {#key tree.item.key}<TerminalPane {tab} session={tree.item} {onmenu} />{/key}
{:else}
  <div bind:this={box} class={['split', tree.direction]}>
    <div class="part" style:flex-grow={tree.share}>
      <Self {tab} tree={tree.first} {onmenu} />
    </div>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div
      class="divider"
      role="separator"
      aria-label="Resize the panes"
      aria-orientation={tree.direction === 'row' ? 'vertical' : 'horizontal'}
      aria-valuenow={Math.round(tree.share * 100)}
      tabindex="0"
      onpointerdown={(event) => {
        dragging = true;
        event.currentTarget.setPointerCapture(event.pointerId);
      }}
      {onpointermove}
      onpointerup={() => (dragging = false)}
      onpointercancel={() => (dragging = false)}
      {onkeydown}
    ></div>
    <div class="part" style:flex-grow={1 - tree.share}>
      <Self {tab} tree={tree.second} {onmenu} />
    </div>
  </div>
{/if}

<style>
  .split {
    display: flex;
    width: 100%;
    height: 100%;
  }
  .column {
    flex-direction: column;
  }
  .part {
    flex: 1 1 0;
    min-width: 0;
    min-height: 0;
  }
  .divider {
    flex: none;
    width: 5px;
    background: var(--line);
    cursor: col-resize;
    touch-action: none;
  }
  .column > .divider {
    width: auto;
    height: 5px;
    cursor: row-resize;
  }
  .divider:hover,
  .divider:focus-visible {
    background: var(--accent);
    outline: none;
  }
</style>
