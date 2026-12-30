<script lang="ts">
  import File from '@lucide/svelte/icons/file';
  import FileQuestion from '@lucide/svelte/icons/file-question-mark';
  import Folder from '@lucide/svelte/icons/folder';
  import Link from '@lucide/svelte/icons/link';

  import { formatBytes, formatMode, formatTime } from '$lib/format';
  import type { FileEntry } from '$lib/ipc';
  import { joinPath, parentOf } from '$lib/paths';
  import type { FilePane, SortKey } from '$lib/stores/files.svelte';

  import { startDrag } from './drag';

  interface Props {
    pane: FilePane;
    onmenu: (at: { x: number; y: number }, entry: FileEntry | undefined) => void;
    ondelete: (permanent: boolean) => void;
  }

  let { pane, onmenu, ondelete }: Props = $props();

  const ROW = 28;
  const EXTRA = 8;
  const COLUMNS: { key: SortKey; label: string }[] = [
    { key: 'name', label: 'Name' },
    { key: 'size', label: 'Size' },
    { key: 'modified', label: 'Changed' },
    { key: 'mode', label: 'Permissions' },
    { key: 'owner', label: 'Owner' },
  ];

  let list = $state<HTMLDivElement>();
  let height = $state(400);
  let scroll = $state(0);

  // Only the rows on screen exist, so that ten thousand entries scroll as well as ten.
  const first = $derived(Math.max(0, Math.floor(scroll / ROW) - EXTRA));
  const rows = $derived(pane.entries.slice(first, first + Math.ceil(height / ROW) + 2 * EXTRA));
  const cursorIndex = $derived(pane.entries.findIndex((entry) => entry.name === pane.focusRow));

  $effect(() => {
    void pane.path;
    if (list) list.scrollTop = 0;
  });

  function sortBy(key: SortKey) {
    pane.sort = { key, ascending: pane.sort.key === key ? !pane.sort.ascending : true };
  }

  function click(event: MouseEvent, entry: FileEntry) {
    if (event.shiftKey) pane.selectRange(entry.name);
    else if (event.ctrlKey || event.metaKey) pane.toggleSelected(entry.name);
    else pane.selectOnly(entry.name);
  }

  function press(event: PointerEvent, entry: FileEntry) {
    startDrag(event, pane, () =>
      pane.selected.has(entry.name) ? pane.paths : [joinPath(pane.path, entry.name)],
    );
  }

  function moveCursor(to: number, extend: boolean) {
    const entry = pane.entries[Math.max(0, Math.min(to, pane.entries.length - 1))];
    if (!entry || !list) return;
    if (extend) {
      pane.selected = new Set([...pane.selected, entry.name]);
      pane.focusRow = entry.name;
    } else pane.selectOnly(entry.name);
    const top = pane.entries.indexOf(entry) * ROW;
    if (top < list.scrollTop) list.scrollTop = top;
    else if (top + ROW > list.scrollTop + height) list.scrollTop = top + ROW - height;
  }

  let typed = '';
  let typedAt = 0;
  /** Typing jumps to the entry that starts like this. */
  function find(letter: string) {
    typed = Date.now() - typedAt > 800 ? letter : typed + letter;
    typedAt = Date.now();
    const index = pane.entries.findIndex((entry) =>
      entry.name.toLowerCase().startsWith(typed.toLowerCase()),
    );
    if (index >= 0) moveCursor(index, false);
  }

  function onKeydown(event: KeyboardEvent) {
    const mod = event.ctrlKey || event.metaKey;
    const page = Math.floor(height / ROW) - 1;
    const steps: Record<string, number> = {
      ArrowDown: cursorIndex + 1,
      ArrowUp: cursorIndex - 1,
      PageDown: cursorIndex + page,
      PageUp: cursorIndex - page,
      Home: 0,
      End: pane.entries.length - 1,
    };
    const step = steps[event.key];
    const entry = pane.entries[cursorIndex];
    if (event.key === 'ArrowUp' && event.altKey) void pane.open(parentOf(pane.path));
    else if (step !== undefined) moveCursor(step, event.shiftKey);
    else if (event.key === 'Enter' && entry) pane.activate(entry);
    else if (event.key === 'Backspace') void pane.open(parentOf(pane.path));
    else if (event.key === 'F2' && entry)
      pane.dialog = { kind: 'rename', path: joinPath(pane.path, entry.name) };
    else if (event.key === 'Delete' && pane.selected.size) ondelete(event.shiftKey);
    else if (mod && event.key === 'a') pane.selectAll();
    else if (mod && event.key === 'c') pane.clipboard = { paths: pane.paths, cut: false };
    else if (mod && event.key === 'x') pane.clipboard = { paths: pane.paths, cut: true };
    else if (mod && event.key === 'v') void pane.paste();
    else if (mod && event.key === 'f') pane.dialog = { kind: 'search' };
    else if ((event.key === 'F10' && event.shiftKey) || event.key === 'ContextMenu') {
      const box = list?.getBoundingClientRect();
      const top = (box?.top ?? 0) + Math.max(0, cursorIndex) * ROW - scroll + ROW;
      onmenu({ x: (box?.left ?? 0) + 40, y: top }, entry);
    } else if (event.key.length === 1 && event.key !== '?' && !mod && !event.altKey)
      find(event.key);
    else return;
    event.preventDefault();
  }

  function menuFor(event: MouseEvent, entry?: FileEntry) {
    event.preventDefault();
    event.stopPropagation();
    if (entry && !pane.selected.has(entry.name)) pane.selectOnly(entry.name);
    if (!entry) pane.selected = new Set();
    onmenu({ x: event.clientX, y: event.clientY }, entry);
  }
</script>

<div class="table">
  <div class="head row">
    {#each COLUMNS as column (column.key)}
      <button
        type="button"
        class={column.key}
        aria-label="Sort by {column.label}"
        aria-pressed={pane.sort.key === column.key}
        onclick={() => sortBy(column.key)}
      >
        {column.label}
        {#if pane.sort.key === column.key}{pane.sort.ascending ? '↑' : '↓'}{/if}
      </button>
    {/each}
  </div>
  <!-- One stop for the Tab key; the arrow keys move inside, as in any file manager. -->
  <div
    bind:this={list}
    bind:clientHeight={height}
    class={['list', { target: pane.dropTarget === pane.path }]}
    role="listbox"
    tabindex="0"
    aria-label="Files in {pane.path}"
    aria-multiselectable="true"
    aria-activedescendant={cursorIndex >= 0 ? `file-${cursorIndex}` : undefined}
    data-drop-path={pane.path}
    onscroll={() => (scroll = list?.scrollTop ?? 0)}
    onkeydown={onKeydown}
    oncontextmenu={(event) => menuFor(event)}
  >
    <div style:height="{pane.entries.length * ROW}px">
      <div style:transform="translateY({first * ROW}px)">
        {#each rows as entry, index (entry.name)}
          {const path = $derived(joinPath(pane.path, entry.name))}
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_interactive_supports_focus -->
          <div
            id="file-{first + index}"
            role="option"
            aria-selected={pane.selected.has(entry.name)}
            class={[
              'row',
              {
                selected: pane.selected.has(entry.name),
                focusRow: pane.focusRow === entry.name,
                cut: pane.clipboard?.cut && pane.clipboard.paths.includes(path),
                target: pane.dropTarget === path,
              },
            ]}
            data-drop-path={entry.kind === 'folder' ? path : undefined}
            onclick={(event) => click(event, entry)}
            ondblclick={() => pane.activate(entry)}
            onpointerdown={(event) => press(event, entry)}
            oncontextmenu={(event) => menuFor(event, entry)}
          >
            <span class="name">
              {#if entry.kind === 'folder'}<Folder size={14} />
              {:else if entry.kind === 'file'}<File size={14} />
              {:else}<FileQuestion size={14} />{/if}
              <span class="text">{entry.name}</span>
              {#if entry.link}<Link size={12} aria-label="Link" />{/if}
            </span>
            <span class="size">{entry.kind === 'file' ? formatBytes(entry.size) : ''}</span>
            <span class="modified">{formatTime(entry.modified)}</span>
            <span class="mode">{formatMode(entry.mode)}</span>
            <span class="owner">{entry.owner}:{entry.group}</span>
          </div>
        {/each}
      </div>
    </div>
  </div>
</div>

<style>
  .table {
    container: files / inline-size;
    display: flex;
    flex-direction: column;
    height: 100%;
    min-width: 0;
  }
  .row {
    display: grid;
    grid-template-columns: minmax(160px, 1fr) 80px 160px 90px 140px;
    align-items: center;
    gap: var(--s-3);
    height: 28px;
    padding: 0 var(--s-3);
    white-space: nowrap;
  }
  .row > * {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .head {
    flex: none;
    height: var(--hit);
    border-bottom: var(--border);
  }
  .head button {
    height: 100%;
    padding: 0;
    border: 0;
    background: none;
    color: var(--text-2);
    font-size: var(--fs-12);
    text-align: left;
  }
  .head button:hover {
    color: var(--text-0);
  }
  .list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  .list:focus-visible {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }
  .list .row:hover {
    background: var(--bg-2);
  }
  .list .row.selected {
    background: var(--bg-3);
  }
  .list:focus-visible .row.focusRow {
    box-shadow: inset 0 0 0 1px var(--focus);
  }
  .target {
    box-shadow: inset 0 0 0 1px var(--accent-hover);
  }
  .list .row.target {
    background: var(--accent-soft);
  }
  .cut {
    opacity: 0.55;
  }
  .name {
    display: flex;
    align-items: center;
    gap: var(--s-2);
  }
  .name .text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: pre;
  }
  .size,
  .modified,
  .mode,
  .owner {
    color: var(--text-1);
    font-size: var(--fs-12);
  }
  .list .mode {
    font-family: var(--font-mono);
  }
  .head .size,
  .size {
    text-align: right;
  }
  @container files (max-width: 700px) {
    .row {
      grid-template-columns: minmax(120px, 1fr) 72px 150px;
    }
    .mode,
    .owner {
      display: none;
    }
  }
</style>
