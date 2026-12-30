<script lang="ts" generics="Row">
  import type { Snippet } from 'svelte';

  import type { TableColumn } from '../types';

  interface Props {
    label: string;
    rows: Row[];
    columns: TableColumn<Row>[];
    /** Tells rows apart; stays the same when the data is read again. */
    rowKey: (row: Row) => string;
    cell: Snippet<[Row, string]>;
    sortBy: string;
    ascending?: boolean;
    selected?: Set<string>;
    /** Allows more than one selected row. */
    multiple?: boolean;
    onopen?: (row: Row) => void;
    onmenu?: (at: { x: number; y: number }, row: Row) => void;
    empty?: string;
  }

  let {
    label,
    rows,
    columns,
    rowKey,
    cell,
    sortBy = $bindable(),
    ascending = $bindable(false),
    selected = $bindable(new Set()),
    multiple = false,
    onopen,
    onmenu,
    empty = 'Nothing found.',
  }: Props = $props();

  const ROW = 32;
  const EXTRA = 8;
  const id = $props.id();
  const words = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' });

  let list = $state<HTMLDivElement>();
  let height = $state(400);
  let width = $state(1000);
  let scroll = $state(0);
  let focusRow = $state<string>();

  const shown = $derived(columns.filter((column) => width >= (column.from ?? 0)));
  const grid = $derived(shown.map((column) => column.width).join(' '));
  const sorted = $derived.by(() => {
    const value = columns.find((column) => column.key === sortBy)?.sort;
    if (!value) return rows;
    const order = ascending ? 1 : -1;
    return rows.toSorted((a, b) => {
      const [x, y] = [value(a), value(b)];
      const result =
        typeof x === 'number' && typeof y === 'number'
          ? x - y
          : words.compare(String(x), String(y));
      return order * result || words.compare(rowKey(a), rowKey(b));
    });
  });
  // Only the rows on screen exist.
  const first = $derived(Math.max(0, Math.floor(scroll / ROW) - EXTRA));
  const visible = $derived(sorted.slice(first, first + Math.ceil(height / ROW) + 2 * EXTRA));
  const focusIndex = $derived(sorted.findIndex((row) => rowKey(row) === focusRow));

  function sort(column: TableColumn<Row>) {
    if (sortBy === column.key) ascending = !ascending;
    else {
      sortBy = column.key;
      ascending = !column.numeric;
    }
  }

  function select(row: Row, range: boolean, toggle: boolean) {
    const key = rowKey(row);
    if (multiple && range && focusIndex >= 0) {
      const to = sorted.indexOf(row);
      const part = sorted.slice(Math.min(focusIndex, to), Math.max(focusIndex, to) + 1);
      selected = new Set([...selected, ...part.map(rowKey)]);
    } else if (multiple && toggle) {
      selected = selected.has(key)
        ? new Set([...selected].filter((entry) => entry !== key))
        : new Set([...selected, key]);
    } else selected = new Set([key]);
    focusRow = key;
  }

  function move(index: number, range: boolean) {
    const target = Math.min(Math.max(index, 0), sorted.length - 1);
    const row = sorted[target];
    if (!row || !list) return;
    select(row, range, false);
    const top = target * ROW;
    if (top < list.scrollTop) list.scrollTop = top;
    else if (top + ROW > list.scrollTop + height) list.scrollTop = top + ROW - height;
  }

  function onkeydown(event: KeyboardEvent) {
    const page = Math.floor(height / ROW) - 1;
    const steps: Record<string, number> = {
      ArrowDown: focusIndex + 1,
      ArrowUp: focusIndex - 1,
      PageDown: focusIndex + page,
      PageUp: focusIndex - page,
      Home: 0,
      End: sorted.length - 1,
    };
    const step = steps[event.key];
    const row = sorted[focusIndex];
    if (step !== undefined) move(step, event.shiftKey);
    else if (event.key === 'Enter' && row) onopen?.(row);
    else if (event.key === 'a' && (event.ctrlKey || event.metaKey) && multiple)
      selected = new Set(sorted.map(rowKey));
    else if (((event.key === 'F10' && event.shiftKey) || event.key === 'ContextMenu') && row) {
      const box = list?.getBoundingClientRect();
      const y = (box?.top ?? 0) + (focusIndex + 1) * ROW - scroll;
      onmenu?.({ x: (box?.left ?? 0) + 40, y }, row);
    } else return;
    event.preventDefault();
  }

  function menuFor(event: MouseEvent, row: Row) {
    if (!onmenu) return;
    event.preventDefault();
    if (!selected.has(rowKey(row))) select(row, false, false);
    onmenu({ x: event.clientX, y: event.clientY }, row);
  }
</script>

<div class="table" bind:clientWidth={width}>
  <div class="head row" style:grid-template-columns={grid}>
    {#each shown as column (column.key)}
      {#if column.sort}
        <button
          type="button"
          class={{ numeric: column.numeric }}
          aria-label="Sort by {column.label}"
          aria-pressed={sortBy === column.key}
          onclick={() => sort(column)}
        >
          {column.label}
          {#if sortBy === column.key}{ascending ? '↑' : '↓'}{/if}
        </button>
      {:else}
        <span class={{ numeric: column.numeric }}>{column.label}</span>
      {/if}
    {/each}
  </div>
  <div
    bind:this={list}
    bind:clientHeight={height}
    class="list"
    role="listbox"
    tabindex="0"
    aria-label={label}
    aria-multiselectable={multiple}
    aria-activedescendant={focusIndex >= 0 ? `${id}-${focusIndex}` : undefined}
    onscroll={() => (scroll = list?.scrollTop ?? 0)}
    {onkeydown}
  >
    {#if !sorted.length}<p class="empty">{empty}</p>{/if}
    <div style:height="{sorted.length * ROW}px">
      <div style:transform="translateY({first * ROW}px)">
        {#each visible as row, index (rowKey(row))}
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_interactive_supports_focus -->
          <div
            id="{id}-{first + index}"
            role="option"
            aria-selected={selected.has(rowKey(row))}
            class={['row', { focusRow: focusRow === rowKey(row) }]}
            style:grid-template-columns={grid}
            onclick={(event) => select(row, event.shiftKey, event.ctrlKey || event.metaKey)}
            ondblclick={() => onopen?.(row)}
            oncontextmenu={(event) => menuFor(event, row)}
          >
            {#each shown as column (column.key)}
              <span class={{ numeric: column.numeric }}>{@render cell(row, column.key)}</span>
            {/each}
          </div>
        {/each}
      </div>
    </div>
  </div>
</div>

<style>
  .table {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .row {
    display: grid;
    align-items: center;
    gap: var(--s-3);
    height: 32px;
    padding: 0 var(--s-5);
    white-space: nowrap;
  }
  .row > * {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .numeric {
    font-variant-numeric: tabular-nums;
    text-align: right;
  }
  .head {
    flex: none;
    border-bottom: var(--border);
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .head button {
    height: 100%;
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font-size: inherit;
    text-align: left;
  }
  .head button.numeric {
    text-align: right;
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
  .list .row[aria-selected='true'] {
    background: var(--bg-3);
  }
  .list:focus-visible .focusRow {
    box-shadow: inset 0 0 0 1px var(--focus);
  }
  .empty {
    padding: var(--s-5);
    color: var(--text-2);
  }
</style>
