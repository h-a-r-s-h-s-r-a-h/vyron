<script lang="ts">
  import { Button, ErrorState, Skeleton } from '$lib/design';
  import { formatAgo } from '$lib/format';
  import { type GitBlame, type IpcError, toIpcError } from '$lib/ipc';
  import type { Repo } from '$lib/stores/git.svelte';

  interface Props {
    repo: Repo;
    file: string;
  }

  let { repo, file }: Props = $props();

  const STEP = 1000;
  let lines = $state.raw<GitBlame[]>();
  let count = $state(STEP);
  let failure = $state<IpcError>();

  $effect(() => {
    repo.call<GitBlame[]>({ do: 'blame', file }).then(
      (found) => (lines = found),
      (thrown: unknown) => (failure = toIpcError(thrown)),
    );
  });
</script>

{#if failure}
  <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail} />
{:else if !lines}
  <Skeleton rows={10} />
{:else}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="blame selectable" role="region" aria-label="Lines" tabindex="0" data-scroll-x>
    <table>
      <tbody>
        {#each lines.slice(0, count) as line, index (index)}
          {const first = $derived(lines?.[index - 1]?.short !== line.short)}
          <tr class={{ first }}>
            <td class="who">{first ? `${line.short} ${line.author}` : ''}</td>
            <td class="when">{first ? formatAgo(line.time) : ''}</td>
            <td class="number">{index + 1}</td>
            <td class="text">{line.text}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    {#if lines.length > count}
      <Button onclick={() => (count += STEP)}>Show more lines</Button>
    {/if}
  </div>
{/if}

<style>
  .blame {
    flex: 1;
    min-height: 0;
    overflow: auto;
    font-family: var(--font-mono);
    font-size: var(--fs-12);
  }
  table {
    border-collapse: collapse;
  }
  td {
    padding: 0 var(--s-3);
    white-space: pre;
  }
  .first td {
    border-top: var(--border);
  }
  .who,
  .when {
    max-width: 200px;
    overflow: hidden;
    color: var(--text-1);
    text-overflow: ellipsis;
  }
  .number {
    color: var(--text-2);
    text-align: right;
    user-select: none;
  }
</style>
