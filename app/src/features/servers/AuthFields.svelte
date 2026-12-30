<script lang="ts">
  import { Button, Select, TextArea, TextField } from '$lib/design';
  import { type Auth, pickFile } from '$lib/ipc';

  interface Props {
    auth: Auth;
    /** Path of a chosen key file; the core reads it when saving. */
    keyFile: string | null;
  }

  let { auth = $bindable(), keyFile = $bindable() }: Props = $props();

  const KINDS = [
    { value: 'password', label: 'Password' },
    { value: 'key', label: 'Private key' },
    { value: 'agent', label: 'SSH agent of this computer' },
    { value: 'interactive', label: 'Questions of the server (one-time codes)' },
  ] as const;

  const saved = 'Saved. Leave empty to keep it.';
  const text = (value: string | true | null) => (typeof value === 'string' ? value : '');

  function choose(kind: Auth['kind']) {
    keyFile = null;
    if (kind === 'password') auth = { kind, password: null };
    else if (kind === 'key') auth = { kind, private_key: null, passphrase: null };
    else auth = { kind };
  }

  // Whether something was saved when the form opened; clearing the field returns to it.
  const before = $state.snapshot(auth) as Auth;
  const hadPassword = before.kind === 'password' && before.password === true;
  const hadKey = before.kind === 'key' && before.private_key === true;
  const hadPassphrase = before.kind === 'key' && before.passphrase === true;

  async function chooseFile() {
    const path = await pickFile('Choose a private key');
    if (path) keyFile = path;
  }
</script>

<Select label="Log in with" value={auth.kind} options={[...KINDS]} onchange={choose} />
{#if auth.kind === 'password'}
  <TextField
    label="Password"
    type="password"
    value={text(auth.password)}
    oninput={(event) => {
      if (auth.kind === 'password')
        auth.password = event.currentTarget.value || hadPassword || null;
    }}
    hint={hadPassword ? saved : 'Leave empty to be asked when connecting.'}
  />
{:else if auth.kind === 'key'}
  <div class="key">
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
        value={text(auth.private_key)}
        oninput={(event) => {
          if (auth.kind === 'key') auth.private_key = event.currentTarget.value || hadKey || null;
        }}
        hint={hadKey ? saved : 'Paste the key, or choose its file. OpenSSH, PEM and PuTTY formats.'}
      />
      <div><Button onclick={chooseFile}>Choose a file</Button></div>
    {/if}
  </div>
  <TextField
    label="Passphrase"
    type="password"
    value={text(auth.passphrase)}
    oninput={(event) => {
      if (auth.kind === 'key') auth.passphrase = event.currentTarget.value || hadPassphrase || null;
    }}
    hint={hadPassphrase ? saved : 'Only for protected keys. Leave empty to be asked.'}
  />
{/if}

<style>
  .key {
    display: grid;
    gap: var(--s-2);
  }
  .file {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-2);
    overflow-wrap: anywhere;
  }
</style>
