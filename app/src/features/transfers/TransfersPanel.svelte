<script lang="ts">
  import { Badge, Button, EmptyState } from '$lib/design';
  import { formatBytes, formatDuration } from '$lib/format';
  import type { Transfer } from '$lib/ipc';
  import { transfers } from '$lib/stores/transfers.svelte';

  const STATES = {
    waiting: 'Waiting',
    running: 'Running',
    done: 'Done',
    failed: 'Failed',
    cancelled: 'Cancelled',
  } as const;
  const TONES = {
    waiting: 'neutral',
    running: 'info',
    done: 'ok',
    failed: 'danger',
    cancelled: 'neutral',
  } as const;

  function progress(transfer: Transfer): string {
    const parts = [
      transfer.total === null
        ? formatBytes(transfer.bytes)
        : `${formatBytes(transfer.bytes)} of ${formatBytes(transfer.total)}`,
    ];
    if (transfer.files_total > 1) parts.push(`${transfer.files} of ${transfer.files_total} files`);
    if (transfer.state === 'running' && transfer.rate > 0) {
      parts.push(`${formatBytes(transfer.rate)}/s`);
      if (transfer.total !== null)
        parts.push(`${formatDuration((transfer.total - transfer.bytes) / transfer.rate)} left`);
    }
    if (transfer.skipped > 0) parts.push(`${transfer.skipped} left out`);
    if (transfer.verified === 'yes') parts.push('checksum matches');
    if (transfer.verified === 'unavailable') parts.push('checksum could not be verified');
    return parts.join(', ');
  }
</script>

{#if transfers.list.length === 0}
  <EmptyState
    message="No transfers."
    detail="Drag files onto a folder to upload them. Progress is shown here."
  />
{:else}
  <div class="panel">
    <ul>
      {#each transfers.list as transfer (transfer.id)}
        <li>
          <div class="what">
            <strong>{transfer.name}</strong>
            <span class="to">
              {transfer.direction === 'download' ? 'from' : 'to'}
              {transfer.server_name}, {transfer.to}
            </span>
          </div>
          <Badge tone={TONES[transfer.state]}>{STATES[transfer.state]}</Badge>
          <div class="actions">
            {#if transfer.state === 'waiting' || transfer.state === 'running'}
              <Button onclick={() => transfers.cancel(transfer.id)}>Cancel</Button>
            {:else if transfer.state !== 'done'}
              <Button onclick={() => transfers.retry(transfer)}>Retry</Button>
            {/if}
          </div>
          <div class="progress">
            {#if transfer.state === 'running'}
              <progress
                aria-label="Progress of {transfer.name}"
                max="1"
                value={transfer.total ? transfer.bytes / transfer.total : undefined}
              ></progress>
            {/if}
            <span>{progress(transfer)}</span>
            {#if transfer.error}
              <span class="failure">{transfer.error.message} {transfer.error.hint ?? ''}</span>
            {/if}
          </div>
        </li>
      {/each}
    </ul>
    <Button variant="ghost" onclick={() => transfers.clear()}>Clear finished</Button>
  </div>
{/if}

<style>
  .panel {
    padding: var(--s-2) var(--s-4);
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto 72px;
    align-items: center;
    gap: var(--s-1) var(--s-3);
    padding: var(--s-2) 0;
    border-bottom: var(--border);
  }
  .what {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .to,
  .progress {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    min-height: var(--hit);
  }
  .progress {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-1) var(--s-3);
    grid-column: 1 / -1;
  }
  .failure {
    color: var(--danger);
  }
  progress {
    width: 160px;
    height: 6px;
    overflow: hidden;
    border: 0;
    border-radius: var(--r-round);
    background: var(--bg-3);
    appearance: none;
  }
  progress::-webkit-progress-bar {
    background: var(--bg-3);
  }
  progress::-webkit-progress-value {
    background: var(--accent-hover);
  }
</style>
