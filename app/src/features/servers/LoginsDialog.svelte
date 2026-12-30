<script lang="ts">
  import { Button, Dialog, EmptyState, TextField } from '$lib/design';
  import { appCall, type Identity, type IpcError, toIpcError } from '$lib/ipc';
  import { servers } from '$lib/stores/servers.svelte';

  import AuthFields from './AuthFields.svelte';

  let editing = $state<Identity>();
  let keyFile = $state<string | null>(null);
  let failure = $state<IpcError>();
  let busy = $state(false);

  const close = () => (servers.managingLogins = false);

  function edit(identity?: Identity) {
    failure = undefined;
    keyFile = null;
    editing = identity
      ? ($state.snapshot(identity) as Identity)
      : { id: '', label: '', username: '', auth: { kind: 'password', password: null } };
  }

  async function run(request: { do: string; [field: string]: unknown }) {
    busy = true;
    failure = undefined;
    try {
      await appCall<unknown>(request);
      await servers.load();
      editing = undefined;
    } catch (thrown) {
      failure = toIpcError(thrown);
    } finally {
      busy = false;
    }
  }
  const save = () =>
    run({ do: 'save_identity', identity: $state.snapshot(editing), key_file: keyFile });
</script>

<Dialog open title="Saved logins" onclose={close}>
  {#if editing}
    <form
      id="login-form"
      onsubmit={(event) => {
        event.preventDefault();
        void save();
      }}
    >
      <TextField label="Name of this login" bind:value={editing.label} />
      <TextField label="User name" mono bind:value={editing.username} />
      <AuthFields bind:auth={editing.auth} bind:keyFile />
    </form>
  {:else}
    {#each servers.identities as identity (identity.id)}
      <div class="row">
        <div>
          <strong>{identity.label}</strong>
          <p>{identity.username}</p>
        </div>
        <Button onclick={() => edit(identity)}>Edit</Button>
        <Button
          variant="danger"
          disabled={busy}
          onclick={() => run({ do: 'delete_identity', id: identity.id })}
        >
          Delete
        </Button>
      </div>
    {:else}
      <EmptyState
        message="No saved logins."
        detail="A saved login is shared by several servers: change it once, and all of them use it."
      />
    {/each}
  {/if}
  {#if failure}<p class="failure" role="alert">{failure.message} {failure.hint ?? ''}</p>{/if}
  {#snippet footer()}
    {#if editing}
      <Button onclick={() => (editing = undefined)}>Back</Button>
      <Button type="submit" form="login-form" variant="primary" loading={busy}>Save login</Button>
    {:else}
      <Button variant="primary" onclick={() => edit()}>New login</Button>
    {/if}
  {/snippet}
</Dialog>

<style>
  form {
    display: grid;
    gap: var(--s-3);
  }
  .row {
    display: grid;
    grid-template-columns: 1fr auto auto;
    align-items: center;
    gap: var(--s-2);
    padding: var(--s-2) 0;
    border-bottom: var(--border);
  }
  .row p {
    color: var(--text-1);
    font-size: var(--fs-12);
  }
  .failure {
    margin-top: var(--s-3);
    color: var(--danger);
  }
</style>
