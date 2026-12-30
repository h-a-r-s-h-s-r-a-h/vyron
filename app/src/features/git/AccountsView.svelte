<script lang="ts">
  import KeyRound from '@lucide/svelte/icons/key-round';

  import {
    Badge,
    Button,
    Checkbox,
    ConfirmDialog,
    Dialog,
    EmptyState,
    Select,
    TextArea,
    TextField,
    toasts,
  } from '$lib/design';
  import { appCall, type GitAccount, type IpcError, pickFile, toIpcError } from '$lib/ipc';
  import { report, servers } from '$lib/stores/servers.svelte';
  import { preferences } from '$lib/stores/settings.svelte';

  let editing = $state<GitAccount>();
  let deleting = $state.raw<GitAccount>();
  let secretSaved = $state(false);
  let passphraseSaved = $state(false);
  let keyFile = $state<string | null>(null);
  let check = $state(true);
  let failure = $state<IpcError>();
  let busy = $state(false);

  const SAVED = 'Saved. Leave empty to keep it.';
  const allowed = $derived(preferences.current?.check_git_accounts !== false);

  function edit(account?: GitAccount) {
    failure = undefined;
    keyFile = null;
    editing = account
      ? ($state.snapshot(account) as GitAccount)
      : {
          id: '',
          label: '',
          host: 'github.com',
          username: '',
          auth: { kind: 'token', token: null },
          login: null,
          avatar: null,
        };
    const auth = account?.auth;
    secretSaved = auth?.kind === 'token' ? auth.token === true : auth?.private_key === true;
    passphraseSaved = auth?.kind === 'key' && auth.passphrase === true;
  }

  function choose(kind: 'token' | 'key') {
    if (!editing || editing.auth.kind === kind) return;
    secretSaved = passphraseSaved = false;
    editing.auth =
      kind === 'token' ? { kind, token: null } : { kind, private_key: null, passphrase: null };
  }

  async function save() {
    busy = true;
    failure = undefined;
    try {
      await appCall({
        do: 'save_git_account',
        account: $state.snapshot(editing),
        key_file: keyFile,
        check: check && allowed && editing?.auth.kind === 'token',
      });
      await servers.load();
      editing = undefined;
      toasts.ok('Account saved.');
    } catch (thrown) {
      failure = toIpcError(thrown);
    } finally {
      busy = false;
    }
  }

  async function remove(id: string) {
    deleting = undefined;
    try {
      await appCall({ do: 'delete_git_account', id });
      await servers.load();
    } catch (thrown) {
      report(thrown);
    }
  }

  async function chooseFile() {
    const path = await pickFile('Choose a private key');
    if (path) keyFile = path;
  }
</script>

<section class="view" aria-labelledby="view-title">
  <header>
    <h1 id="view-title">Git accounts</h1>
    {#if servers.gitAccounts.length}
      <Button variant="primary" onclick={() => edit()}>Add account</Button>
    {/if}
  </header>
  <div class="body">
    {#if servers.gitAccounts.length === 0}
      <EmptyState
        message="No git accounts yet."
        detail="Add an account to pull private repositories with a token or an SSH key. It is never stored on a server."
      >
        {#snippet action()}
          <Button variant="primary" onclick={() => edit()}>Add account</Button>
        {/snippet}
      </EmptyState>
    {:else}
      <ul>
        {#each servers.gitAccounts as account (account.id)}
          <li>
            {#if account.avatar}
              <img src={account.avatar} alt="" />
            {:else}
              <span class="mark" aria-hidden="true"><KeyRound size={16} /></span>
            {/if}
            <div class="text">
              <strong>{account.label}</strong>
              <span>
                {account.username ? `${account.username} on ` : ''}{account.host}, {account.auth
                  .kind === 'token'
                  ? 'token'
                  : 'SSH key'}
              </span>
            </div>
            {#if account.login}<Badge tone="ok">Checked: {account.login}</Badge>{/if}
            <Button onclick={() => edit(account)}>Edit</Button>
            <Button variant="danger" onclick={() => (deleting = account)}>Delete</Button>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</section>

{#if editing}
  <Dialog
    open
    title={editing.id ? `Edit ${editing.label}` : 'Add a git account'}
    onclose={() => (editing = undefined)}
  >
    <form
      id="account-form"
      onsubmit={(event) => {
        event.preventDefault();
        void save();
      }}
    >
      <TextField
        label="Name"
        hint="As you want to see it, for example Work"
        bind:value={editing.label}
      />
      <TextField
        label="Host"
        mono
        hint="github.com, gitlab.com, bitbucket.org or your own"
        bind:value={editing.host}
      />
      <TextField
        label="User name"
        mono
        hint={editing.auth.kind === 'token' ? 'Your name on the host' : 'Not needed for a key'}
        bind:value={editing.username}
      />
      <Select
        label="Log in with"
        value={editing.auth.kind}
        options={[
          { value: 'token', label: 'Access token (HTTPS)' },
          { value: 'key', label: 'Private key (SSH)' },
        ]}
        onchange={choose}
      />
      {#if editing.auth.kind === 'token'}
        <TextField
          label="Token"
          type="password"
          autocomplete="off"
          value={typeof editing.auth.token === 'string' ? editing.auth.token : ''}
          oninput={(event) => {
            if (editing?.auth.kind === 'token')
              editing.auth.token = event.currentTarget.value || secretSaved || null;
          }}
          hint={secretSaved
            ? SAVED
            : 'Reading the contents of your repositories is enough to pull.'}
        />
        {#if allowed}
          <Checkbox label="Ask the host who this token belongs to" bind:checked={check} />
        {/if}
      {:else}
        {#if keyFile}
          <p class="file">
            <code class="selectable">{keyFile}</code>
            <Button variant="ghost" onclick={() => (keyFile = null)}>Remove</Button>
          </p>
        {:else}
          <TextArea
            label="Private key"
            mono
            rows={3}
            value={typeof editing.auth.private_key === 'string' ? editing.auth.private_key : ''}
            oninput={(event) => {
              if (editing?.auth.kind === 'key')
                editing.auth.private_key = event.currentTarget.value || secretSaved || null;
            }}
            hint={secretSaved ? SAVED : 'Paste the key, or choose its file.'}
          />
          <div><Button onclick={chooseFile}>Choose a file</Button></div>
        {/if}
        <TextField
          label="Passphrase"
          type="password"
          autocomplete="off"
          value={typeof editing.auth.passphrase === 'string' ? editing.auth.passphrase : ''}
          oninput={(event) => {
            if (editing?.auth.kind === 'key')
              editing.auth.passphrase = event.currentTarget.value || passphraseSaved || null;
          }}
          hint={passphraseSaved ? SAVED : 'Only for protected keys'}
        />
      {/if}
    </form>
    {#if failure}
      <p class="failure" role="alert">{failure.message} {failure.hint ?? ''}</p>
    {/if}
    {#snippet footer()}
      <Button onclick={() => (editing = undefined)}>Cancel</Button>
      <Button type="submit" form="account-form" variant="primary" loading={busy}>
        Save account
      </Button>
    {/snippet}
  </Dialog>
{/if}
<ConfirmDialog
  open={deleting !== undefined}
  destructive
  title="Delete the git account {deleting?.label ?? ''}?"
  message="Its token or key is removed from VYRON. It stays valid on the host until you revoke it there."
  confirmLabel="Delete account"
  onconfirm={() => deleting && remove(deleting.id)}
  oncancel={() => (deleting = undefined)}
/>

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
  ul {
    max-width: 860px;
    margin: 0;
    padding: var(--s-2) var(--s-5);
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    padding: var(--s-3) 0;
    border-bottom: var(--border);
  }
  img,
  .mark {
    flex: none;
    width: 32px;
    height: 32px;
    border-radius: var(--r-round);
  }
  .mark {
    display: grid;
    place-items: center;
    background: var(--bg-2);
    color: var(--text-1);
  }
  .text {
    flex: 1;
    min-width: 0;
  }
  .text > * {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .text span {
    color: var(--text-1);
    font-size: var(--fs-12);
  }
  form {
    display: grid;
    gap: var(--s-3);
  }
  .file {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-2);
    overflow-wrap: anywhere;
  }
  .failure {
    margin-top: var(--s-3);
    color: var(--danger);
  }
</style>
