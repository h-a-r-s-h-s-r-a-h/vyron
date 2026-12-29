<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    /** `prod` is the solid red marker that stays visible on production servers. */
    tone?: 'neutral' | 'ok' | 'warn' | 'danger' | 'info' | 'accent' | 'prod';
    children: Snippet;
  }

  let { tone = 'neutral', children }: Props = $props();
</script>

<span class={['badge', tone]}>{@render children()}</span>

<style>
  .badge {
    display: inline-flex;
    align-items: center;
    gap: var(--s-1);
    height: 20px;
    padding: 0 var(--s-2);
    border-radius: var(--r-1);
    background: var(--bg-3);
    color: var(--text-1);
    font-size: var(--fs-11);
    font-weight: 600;
    white-space: nowrap;
  }
  .ok {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .warn {
    background: var(--warn-soft);
    color: var(--warn);
  }
  .danger {
    background: var(--danger-soft);
    color: var(--danger);
  }
  .info {
    background: var(--info-soft);
    color: var(--info);
  }
  .accent {
    background: var(--accent-soft);
    color: var(--accent-text);
  }
  .prod {
    background: var(--danger);
    color: var(--on-status);
    letter-spacing: 0.04em;
  }
</style>
