<script lang="ts">
  import { Button, EmptyState } from '$lib/design';
  import type { View } from '$lib/stores/layout.svelte';
  import { ui } from '$lib/stores/ui.svelte';

  import { notBuiltYet } from './pending';

  interface Props {
    view: Exclude<View, 'home'>;
  }

  let { view }: Props = $props();

  // Each of these views is filled in by its own milestone. Until then it shows its real empty state.
  const CONTENT = {
    accounts: {
      title: 'Git accounts',
      message: 'No git accounts yet.',
      detail: 'Add an account to pull private repositories with a token or an SSH key.',
      action: 'Add account',
    },
    snippets: {
      title: 'Snippets',
      message: 'No snippets yet.',
      detail: 'Save commands you run often and run them on one server or on several at once.',
      action: 'New snippet',
    },
    activity: {
      title: 'Activity',
      message: 'Nothing has run yet.',
      detail: 'Every command VYRON runs on a server is listed here, with its result.',
      action: undefined,
    },
    settings: {
      title: 'Settings',
      message: 'No settings yet.',
      detail: 'Options for the terminal, the editor and the app lock appear here.',
      action: undefined,
    },
  } as const;

  const content = $derived(CONTENT[view]);
</script>

<section class="view" aria-labelledby="view-title">
  <header>
    <h1 id="view-title">{content.title}</h1>
    {#if view === 'settings'}
      <Button onclick={() => (ui.aboutOpen = true)}>About VYRON</Button>
    {/if}
  </header>
  <div class="body">
    <EmptyState message={content.message} detail={content.detail}>
      {#snippet action()}
        {#if content.action}
          {const label = $derived(content.action)}
          <Button variant="primary" onclick={() => notBuiltYet(label)}>{label}</Button>
        {/if}
      {/snippet}
    </EmptyState>
  </div>
</section>

<style>
  .view {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
    height: var(--header-h);
    flex: none;
    padding: 0 var(--s-5);
    border-bottom: var(--border);
  }
  h1 {
    font-size: var(--fs-14);
  }
  .body {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
</style>
