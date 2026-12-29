<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    /** What went wrong, in one sentence. */
    message: string;
    /** What the user can do about it. */
    hint?: string | undefined;
    /** Technical detail, shown on request. */
    detail?: string | undefined;
    action?: Snippet;
  }

  let { message, hint, detail, action }: Props = $props();
</script>

<div class="error" role="alert">
  <p class="message">{message}</p>
  {#if hint}<p class="hint">{hint}</p>{/if}
  {#if detail}
    <details>
      <summary>Details</summary>
      <pre class="selectable">{detail}</pre>
    </details>
  {/if}
  {#if action}<div class="action">{@render action()}</div>{/if}
</div>

<style>
  .error {
    display: grid;
    justify-items: center;
    align-content: center;
    gap: var(--s-2);
    height: 100%;
    padding: var(--s-6);
    text-align: center;
  }
  .message {
    max-width: 52ch;
    color: var(--danger);
    font-size: var(--fs-14);
    font-weight: 500;
  }
  .hint {
    max-width: 52ch;
    color: var(--text-1);
  }
  details {
    max-width: 100%;
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  pre {
    max-width: 72ch;
    max-height: 160px;
    margin: var(--s-2) 0 0;
    padding: var(--s-2) var(--s-3);
    overflow: auto;
    border: var(--border);
    border-radius: var(--r-1);
    background: var(--bg-1);
    color: var(--text-1);
    text-align: left;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .action {
    margin-top: var(--s-3);
  }
</style>
