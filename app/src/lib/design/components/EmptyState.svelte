<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    /** One sentence that says what belongs here. */
    message: string;
    /** Optional second line with a little more help. */
    detail?: string;
    icon?: Snippet;
    /** The one action that fills this space. */
    action?: Snippet;
  }

  let { message, detail, icon, action }: Props = $props();
</script>

<div class="empty">
  {#if icon}<div class="icon" aria-hidden="true">{@render icon()}</div>{/if}
  <p class="message">{message}</p>
  {#if detail}<p class="detail">{detail}</p>{/if}
  {#if action}<div class="action">{@render action()}</div>{/if}
</div>

<style>
  .empty {
    display: grid;
    justify-items: center;
    align-content: center;
    gap: var(--s-2);
    height: 100%;
    min-height: 0;
    padding: var(--s-6);
    text-align: center;
  }
  .icon {
    color: var(--text-2);
    margin-bottom: var(--s-1);
  }
  .message {
    max-width: 44ch;
    color: var(--text-0);
    font-size: var(--fs-14);
    font-weight: 500;
  }
  .detail {
    max-width: 52ch;
    color: var(--text-1);
  }
  .action {
    margin-top: var(--s-3);
  }
</style>
