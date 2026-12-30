<script lang="ts">
  import { ConfirmDialog } from '$lib/design';
  import { git } from '$lib/stores/git.svelte';

  import NameDialog from '../files/NameDialog.svelte';
  import AccountDialog from './AccountDialog.svelte';
  import CloneDialog from './CloneDialog.svelte';
  import FailureDialog from './FailureDialog.svelte';
  import RepositoryDialog from './RepositoryDialog.svelte';

  const resetting = $derived(git.resetting);
  const remoteOf = $derived(git.remoteOf);
</script>

{#if git.view}<RepositoryDialog {...git.view} />{/if}
{#if git.cloning}<CloneDialog {...git.cloning} />{/if}
{#if remoteOf}
  <NameDialog
    title="Remote address of {remoteOf.name}"
    label="Address"
    value={remoteOf.status?.remote?.url ?? ''}
    confirmLabel="Save"
    onsubmit={async (url) => {
      await remoteOf.call({ do: 'set_remote', url });
      await remoteOf.changed();
    }}
    onclose={() => (git.remoteOf = undefined)}
  />
{/if}
{#if resetting}
  <ConfirmDialog
    open
    destructive
    title={resetting.title}
    message={resetting.message}
    confirmLabel="Reset"
    requireText={resetting.repo.status?.branch ?? resetting.repo.name}
    onconfirm={() => {
      const { repo, target } = resetting;
      git.resetting = undefined;
      void repo.change({ do: 'reset', target }, `${repo.name} is now at ${target}.`);
    }}
    oncancel={() => (git.resetting = undefined)}
  />
{/if}
{#if git.failed}{#key git.failed}<FailureDialog {...git.failed} />{/key}{/if}
{#if git.asking}{#key git.asking}<AccountDialog action={git.asking} />{/key}{/if}
