<script lang="ts">
  import { Button, EmptyState } from '$lib/design';

  import { notBuiltYet } from './pending';

  interface Props {
    view: 'accounts' | 'snippets';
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
  } as const;

  const content = $derived(CONTENT[view]);
</script>

<section class="view" aria-labelledby="view-title">
  <header>
    <h1 id="view-title">{content.title}</h1>
  </header>
  <div class="body">
    <EmptyState message={content.message} detail={content.detail}>
      {#snippet action()}
        <Button variant="primary" onclick={() => notBuiltYet(content.action)}>
          {content.action}
        </Button>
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
