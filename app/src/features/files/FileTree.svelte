<script lang="ts">
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import Folder from '@lucide/svelte/icons/folder';

  import { joinPath, parentOf } from '$lib/paths';
  import type { FilePane } from '$lib/stores/files.svelte';

  interface Props {
    pane: FilePane;
    onmenu: (event: MouseEvent, path: string) => void;
  }

  let { pane, onmenu }: Props = $props();

  interface Row {
    path: string;
    name: string;
    depth: number;
  }

  const rows = $derived.by(() => {
    const all: Row[] = [];
    const add = (path: string, name: string, depth: number) => {
      all.push({ path, name, depth });
      if (!pane.expanded.has(path)) return;
      for (const folder of pane.subfolders(path))
        add(joinPath(path, folder.name), folder.name, depth + 1);
    };
    add('/', '/', 0);
    return all;
  });

  $effect(() => {
    for (const path of pane.expanded) void pane.loadTree(path);
  });

  let tree = $state<HTMLDivElement>();
  $effect(() => {
    void pane.path;
    tree?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' });
  });

  function onKeydown(event: KeyboardEvent) {
    const index = rows.findIndex((row) => row.path === pane.path);
    const open = pane.expanded.has(pane.path);
    let next: string | undefined;
    if (event.key === 'ArrowDown') next = rows[index + 1]?.path;
    else if (event.key === 'ArrowUp') next = rows[index - 1]?.path;
    else if (event.key === 'ArrowRight' && !open) void pane.toggle(pane.path);
    else if (event.key === 'ArrowLeft' && open) void pane.toggle(pane.path);
    else if (event.key === 'ArrowLeft') next = parentOf(pane.path);
    else return;
    event.preventDefault();
    if (next !== undefined) void pane.open(next);
  }
</script>

<div
  bind:this={tree}
  class="tree"
  role="tree"
  tabindex="0"
  aria-label="Folders"
  onkeydown={onKeydown}
>
  {#each rows as row (row.path)}
    {const open = $derived(pane.expanded.has(row.path))}
    <div
      class={['row', { current: row.path === pane.path, target: row.path === pane.dropTarget }]}
      role="treeitem"
      tabindex="-1"
      aria-level={row.depth + 1}
      aria-expanded={open}
      aria-selected={row.path === pane.path}
      data-drop-path={row.path}
      style:padding-left="{row.depth * 12 + 4}px"
      onclick={() => pane.open(row.path)}
      onkeydown={(event) => event.key === 'Enter' && pane.open(row.path)}
      oncontextmenu={(event) => onmenu(event, row.path)}
    >
      <button
        type="button"
        tabindex="-1"
        aria-label={open ? 'Fold' : 'Unfold'}
        class={{ open }}
        onclick={(event) => {
          event.stopPropagation();
          void pane.toggle(row.path);
        }}
      >
        <ChevronRight size={12} />
      </button>
      <Folder size={14} />
      <span>{row.name}</span>
    </div>
  {/each}
</div>

<style>
  .tree {
    height: 100%;
    padding: var(--s-1) 0;
    overflow: auto;
  }
  .tree:focus-visible {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: var(--s-1);
    height: 26px;
    color: var(--text-1);
    cursor: default;
    white-space: nowrap;
  }
  .row:hover {
    background: var(--bg-2);
  }
  .row.current {
    background: var(--bg-3);
    color: var(--text-0);
  }
  .row.target {
    background: var(--accent-soft);
    box-shadow: inset 0 0 0 1px var(--accent-hover);
  }
  .row span {
    padding-left: var(--s-1);
    white-space: pre;
  }
  button {
    display: grid;
    place-items: center;
    width: 20px;
    height: 24px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--text-2);
  }
  button.open {
    transform: rotate(90deg);
  }
</style>
