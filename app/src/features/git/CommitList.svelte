<script lang="ts">
  import type { GitCommit } from '$lib/ipc';
  import { formatAgo, formatTime } from '$lib/format';

  interface Props {
    commits: GitCommit[];
    selected?: string | undefined;
    onselect?: (commit: GitCommit) => void;
  }

  let { commits, selected, onselect }: Props = $props();
</script>

<ul>
  {#each commits as commit (commit.hash)}
    <li>
      <button
        type="button"
        aria-pressed={selected === commit.hash}
        disabled={!onselect}
        onclick={() => onselect?.(commit)}
      >
        <span class="subject">{commit.subject}</span>
        <span class="note" title={formatTime(commit.time)}>
          <code>{commit.short}</code>
          {commit.author}, {formatAgo(commit.time)}
          {#if commit.refs}<span class="refs">{commit.refs}</span>{/if}
        </span>
      </button>
    </li>
  {/each}
</ul>

<style>
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  button {
    display: grid;
    width: 100%;
    padding: var(--s-2) var(--s-3);
    border: 0;
    border-bottom: var(--border);
    background: none;
    color: var(--text-0);
    text-align: left;
  }
  button:disabled {
    opacity: 1;
    cursor: default;
  }
  button:hover:not(:disabled) {
    background: var(--bg-2);
  }
  button[aria-pressed='true'] {
    background: var(--bg-3);
  }
  .subject,
  .note {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .note {
    color: var(--text-1);
    font-size: var(--fs-12);
  }
  .refs {
    margin-left: var(--s-1);
    color: var(--accent-text);
  }
</style>
