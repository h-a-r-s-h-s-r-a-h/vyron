<script lang="ts">
  import { untrack } from 'svelte';

  import { Button, Checkbox, Select, TextField } from '$lib/design';
  import { highlight, type LogLine, matcher } from '$lib/log-lines';
  import type { Log } from '$lib/stores/logs.svelte';
  import { servers } from '$lib/stores/servers.svelte';

  interface Props {
    log: Log;
  }

  let { log }: Props = $props();

  /** Lines are drawn in blocks, so that the browser can skip those off screen. */
  const BLOCK = 100;

  let search = $state('');
  let regex = $state(false);
  let onlyMatches = $state(false);
  let wrap = $state(true);
  let list = $state<HTMLDivElement>();
  let atEnd = $state(true);
  let range = $state(false);
  let tail = $state(untrack(() => String(log.tail)));

  const pattern = $derived(search ? matcher(search, regex) : undefined);
  const hit = (line: LogLine) => {
    if (!pattern) return false;
    pattern.lastIndex = 0;
    return pattern.test(line.text);
  };
  const shown = $derived(pattern && onlyMatches ? log.lines.filter(hit) : log.lines);
  const hits = $derived(pattern ? log.lines.filter(hit).length : 0);
  /** Cut at round numbers, so that new lines change only the last block. */
  const blocks = $derived.by(() => {
    const found: { key: number; lines: LogLine[] }[] = [];
    for (const line of shown) {
      const key = Math.floor(line.key / BLOCK);
      const last = found.at(-1);
      if (last?.key === key) last.lines.push(line);
      else found.push({ key, lines: [line] });
    }
    return found;
  });

  $effect(() => {
    void [shown, wrap];
    if (atEnd && list) list.scrollTop = list.scrollHeight;
  });

  function onscroll() {
    if (list) atEnd = list.scrollTop + list.clientHeight >= list.scrollHeight - 24;
  }

  function changeTail() {
    log.tail = Number(tail);
    void log.follow();
  }
</script>

<div class="view">
  <div class="bar">
    <TextField
      label="Search the log"
      hideLabel
      type="search"
      placeholder="Search"
      bind:value={search}
    />
    <Checkbox label="Regex" bind:checked={regex} />
    <Checkbox label="Only matches" bind:checked={onlyMatches} />
    <span class="note" role="status">
      {#if search && !pattern}Not a valid expression{:else if search}{hits}
        {hits === 1 ? 'line' : 'lines'}{/if}
    </span>
    <span class="space"></span>
    <Checkbox label="Wrap" bind:checked={wrap} />
    {#if log.source.timestamps}
      <Checkbox
        label="Times"
        bind:checked={log.timestamps}
        onchange={() => queueMicrotask(() => void log.follow())}
      />
    {/if}
    <Select
      label="Lines to start with"
      hideLabel
      bind:value={tail}
      onchange={() => queueMicrotask(changeTail)}
      options={[100, 500, 2000, 5000].map((lines) => ({
        value: String(lines),
        label: `Last ${lines}`,
      }))}
    />
    {#if log.source.times}
      <Button aria-expanded={range} onclick={() => (range = !range)}>Time range</Button>
    {/if}
    {#if log.source.save}<Button onclick={() => log.save()}>Save</Button>{/if}
    <Button onclick={() => log.clear()}>Clear</Button>
    {#if log.state === 'ended'}
      <Button onclick={() => log.follow()}>Follow again</Button>
    {:else}
      <Button onclick={() => log.pause(!log.paused)}>
        {log.paused ? `Continue${log.held ? ` (${log.held})` : ''}` : 'Pause'}
      </Button>
    {/if}
  </div>
  {#if range}
    <form
      class="bar"
      onsubmit={(event) => {
        event.preventDefault();
        void log.follow();
      }}
    >
      <TextField label="From" placeholder="2h, or 2026-12-30T10:00:00" bind:value={log.since} />
      <TextField label="Until" placeholder="now" bind:value={log.until} />
      <Button type="submit">Show</Button>
    </form>
  {/if}
  {#if log.refused && servers.get(log.source.server)?.sudo.kind !== 'none'}
    <p class="bar">
      This user cannot read all of it.
      <Button onclick={() => log.useSudo()}>Read it with sudo</Button>
    </p>
  {/if}
  <div
    bind:this={list}
    class={['lines selectable', { wrap }]}
    role="log"
    aria-live="off"
    aria-label={log.source.title}
    {onscroll}
    data-scroll-x
  >
    {#if log.dropped}<p class="note">Older lines are not kept here.</p>{/if}
    {#each blocks as block (block.key)}
      <div class="block">
        {#each block.lines as line (line.key)}
          <div class={line.level}>
            {#if pattern}
              {#each highlight(line.text, pattern) as part, index (index)}{#if part.hit}<mark>
                    {part.text}
                  </mark>{:else}{part.text}{/if}{/each}
            {:else}{line.text || ' '}{/if}
          </div>
        {/each}
      </div>
    {/each}
    {#if log.state === 'ended'}
      <p class={['note', { failed: log.error }]}>
        {log.error ? `${log.error.message} ${log.error.detail ?? ''}` : 'The log ended here.'}
      </p>
    {:else if !log.lines.length}
      <p class="note">Waiting for the first line…</p>
    {/if}
  </div>
  {#if !atEnd}
    <div class="end">
      <Button onclick={() => list && (list.scrollTop = list.scrollHeight)}>To the end</Button>
    </div>
  {/if}
</div>

<style>
  .view {
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }
  .bar {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-1) var(--s-3);
    padding: var(--s-1) var(--s-3);
    border-bottom: var(--border);
  }
  form.bar {
    align-items: end;
  }
  .bar > :global(.field) {
    width: 200px;
  }
  .space {
    flex: 1;
  }
  .note {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .lines {
    flex: 1;
    min-height: 0;
    padding: var(--s-2) var(--s-3);
    overflow: auto;
    font-family: var(--font-mono);
    font-size: var(--fs-12);
    line-height: 18px;
  }
  .block > div {
    white-space: pre;
  }
  .wrap .block > div {
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }
  .block {
    content-visibility: auto;
    contain-intrinsic-size: auto 1800px;
  }
  .block:last-of-type {
    content-visibility: visible;
  }
  .error,
  .failed {
    color: var(--danger);
  }
  .warn {
    color: var(--warn);
  }
  .debug {
    color: var(--text-2);
  }
  mark {
    background: var(--warn);
    color: var(--bg-0);
  }
  .end {
    position: absolute;
    right: var(--s-5);
    bottom: var(--s-3);
  }
</style>
