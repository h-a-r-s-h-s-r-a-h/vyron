<script lang="ts">
  import { Button, Checkbox, Dialog, Select, TextArea, TextField } from '$lib/design';
  import { appCall, type IpcError, type Sudo, toIpcError } from '$lib/ipc';
  import { layout } from '$lib/stores/layout.svelte';
  import { type ServerDraft, servers } from '$lib/stores/servers.svelte';

  import AuthFields from './AuthFields.svelte';

  interface Props {
    draft: ServerDraft;
  }

  let { draft }: Props = $props();

  // A copy: closing the dialog changes nothing.
  // svelte-ignore state_referenced_locally
  let server = $state($state.snapshot(draft) as ServerDraft);
  let port = $state(String(server.port));
  let keepalive = $state(String(server.keepalive_seconds));
  let tags = $state(server.tags.join(', '));
  let jump = $state(server.jump ?? '');
  let loginChoice = $state(server.login.kind === 'identity' ? server.login.id : 'own');
  let variables = $state(server.variables.map((v) => `${v.name}=${v.value}`).join('\n'));
  let keyFile = $state<string | null>(null);
  let sudoPassword = $state('');
  const hadSudoPassword = server.sudo.kind === 'saved' && server.sudo.password === true;

  let busy = $state(false);
  let failure = $state<IpcError>();

  const TMUX = 'command -v tmux >/dev/null && exec tmux new -A -s vyron';
  const COLORS = ['', 'violet', 'indigo', 'blue', 'sky'] as const;
  const SUDO: { value: Sudo['kind']; label: string }[] = [
    { value: 'ask', label: 'Ask for the password when needed' },
    { value: 'saved', label: 'Use a saved password' },
    { value: 'passwordless', label: 'No password needed' },
    { value: 'none', label: 'Never use sudo' },
  ];

  function chooseLogin(choice: string) {
    if (choice === 'own')
      server.login = {
        kind: 'own',
        username: '',
        auth: { kind: 'password', password: null },
      };
    else server.login = { kind: 'identity', id: choice };
  }

  const close = () => (servers.editing = undefined);

  async function save(connect: boolean) {
    busy = true;
    failure = undefined;
    try {
      const sudo: Sudo =
        server.sudo.kind === 'saved'
          ? { kind: 'saved', password: sudoPassword || hadSudoPassword || null }
          : { kind: server.sudo.kind };
      const id = await appCall<string>({
        do: 'save_server',
        server: {
          ...$state.snapshot(server),
          name: server.name.trim() || server.host.trim(),
          port: Number(port) || 0,
          keepalive_seconds: Number(keepalive) || 0,
          variables: variables
            .split('\n')
            .filter((line) => line.trim())
            .map((line) => {
              const [name = '', ...value] = line.split('=');
              return { name: name.trim(), value: value.join('=').trim() };
            }),
          tags: tags
            .split(',')
            .map((tag) => tag.trim())
            .filter(Boolean),
          jump: jump || null,
          sudo,
        },
        key_file: keyFile,
      });
      await servers.load();
      close();
      if (connect) {
        layout.openServer(id);
        await servers.connect(id);
      }
    } catch (thrown) {
      failure = toIpcError(thrown);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog open title={draft.id ? `Edit ${draft.name}` : 'Add server'} onclose={close} width="lg">
  <form
    id="server-form"
    onsubmit={(event) => {
      event.preventDefault();
      void save(!draft.id);
    }}
  >
    <div class="columns">
      <TextField
        label="Host"
        mono
        bind:value={server.host}
        placeholder="203.0.113.10 or web.example.com"
        autofocus
      />
      <TextField label="Port" mono inputmode="numeric" bind:value={port} />
      <TextField label="Name" bind:value={server.name} placeholder={server.host || 'My server'} />
      <TextField label="Group" bind:value={server.group} list="server-groups" />
      <datalist id="server-groups">
        {#each servers.groups as group (group.name)}<option value={group.name}></option>{/each}
      </datalist>
    </div>

    <fieldset>
      <legend>Login</legend>
      {#if servers.identities.length}
        <Select
          label="Login"
          bind:value={loginChoice}
          onchange={chooseLogin}
          options={[
            { value: 'own', label: 'Only for this server' },
            ...servers.identities.map((identity) => ({
              value: identity.id,
              label: `${identity.label} (${identity.username})`,
            })),
          ]}
        />
      {/if}
      {#if server.login.kind === 'own'}
        <TextField label="User name" mono bind:value={server.login.username} placeholder="deploy" />
        <AuthFields bind:auth={server.login.auth} bind:keyFile />
      {/if}
    </fieldset>

    <fieldset>
      <legend>Safety</legend>
      <Checkbox
        label="Production: type the name before anything destructive"
        bind:checked={server.production}
      />
      <Checkbox label="Read-only: refuse every change" bind:checked={server.read_only} />
      <Checkbox
        label="Mute alerts: record them without telling me"
        bind:checked={server.mute_alerts}
      />
      <Select label="Administrator rights (sudo)" bind:value={server.sudo.kind} options={SUDO} />
      {#if server.sudo.kind === 'saved'}
        <TextField
          label="sudo password"
          type="password"
          bind:value={sudoPassword}
          hint={hadSudoPassword ? 'Saved. Leave empty to keep it.' : ''}
        />
      {/if}
    </fieldset>

    <details>
      <summary>More options</summary>
      <div class="more">
        <Select
          label="Connect through"
          bind:value={jump}
          hint="A saved server that can reach this one."
          options={[
            { value: '', label: 'Directly' },
            ...servers.list
              .filter((other) => other.id !== server.id)
              .map((other) => ({ value: other.id, label: other.name })),
          ]}
        />
        <Select
          label="Colour"
          bind:value={server.color}
          options={COLORS.map((color) => ({ value: color, label: color || 'None' }))}
        />
        <TextField
          label="Tags"
          bind:value={tags}
          placeholder="web, eu"
          hint="Separate with commas."
        />
        <TextField
          label="Start folder"
          mono
          bind:value={server.start_folder}
          placeholder="/var/www"
        />
        <TextField
          label="Shell for project commands"
          mono
          bind:value={server.shell}
          placeholder="bash"
        />
        <div class="start">
          <TextField
            label="Command for new terminals"
            mono
            bind:value={server.terminal_command}
            hint="Runs before the shell."
          />
          <Button onclick={() => (server.terminal_command = TMUX)}>Use tmux if present</Button>
        </div>
        <Select
          label="Container command"
          bind:value={server.container_command}
          options={[
            { value: '', label: 'Find out' },
            { value: 'docker', label: 'docker' },
            { value: 'sudo docker', label: 'sudo docker' },
            { value: 'podman', label: 'podman' },
          ]}
        />
        <TextField label="Keepalive (seconds)" mono inputmode="numeric" bind:value={keepalive} />
        <div class="legacy">
          <Checkbox label="Allow legacy algorithms" bind:checked={server.legacy_algorithms} />
          <p>Weak encryption. Only for servers that cannot be updated.</p>
        </div>
      </div>
    </details>

    <TextArea
      label="Variables for snippets"
      mono
      rows={2}
      placeholder="app=/srv/shop"
      bind:value={variables}
      hint={'One name=value on each line. A snippet uses it as {{name}}. Not for passwords.'}
    />
    <TextArea label="Notes" bind:value={server.notes} rows={3} />
  </form>
  {#if failure}
    <p class="failure" role="alert">{failure.message} {failure.hint ?? ''}</p>
  {/if}
  {#snippet footer()}
    <Button onclick={close}>Cancel</Button>
    {#if draft.id}
      <Button type="submit" form="server-form" variant="primary" loading={busy}>Save</Button>
    {:else}
      <Button onclick={() => save(false)} disabled={busy}>Save</Button>
      <Button type="submit" form="server-form" variant="primary" loading={busy}>
        Save and connect
      </Button>
    {/if}
  {/snippet}
</Dialog>

<style>
  .start {
    display: grid;
    justify-items: start;
    gap: var(--s-2);
  }
  .start > :global(:first-child) {
    width: 100%;
  }
  form {
    display: grid;
    gap: var(--s-5);
  }
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 3fr) minmax(0, 1fr);
    gap: var(--s-3);
  }
  .more {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: var(--s-3);
    padding-top: var(--s-3);
  }
  fieldset {
    display: grid;
    gap: var(--s-3);
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }
  legend {
    padding: 0 0 var(--s-2);
    font-weight: 600;
  }
  summary {
    min-height: var(--hit);
    line-height: var(--hit);
    font-weight: 600;
  }
  .legacy p {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .failure {
    margin-top: var(--s-4);
    color: var(--danger);
  }
</style>
