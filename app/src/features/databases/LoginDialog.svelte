<script lang="ts">
  import { Button, Dialog, Select, TextField } from '$lib/design';
  import { ENGINE_NAMES, ENGINE_PORTS, isFull } from '$lib/databases';
  import {
    type Database,
    type DatabaseEngine,
    type DatabaseLogin,
    type IpcError,
    type Probe,
    type Server,
    toIpcError,
  } from '$lib/ipc';
  import { databases } from '$lib/stores/databases.svelte';

  interface Props {
    server: Server;
    probe: Probe;
    /** The one to log in to; undefined to add one that was not found. */
    database: Database | undefined;
    onclose: () => void;
    /** Adminer opens next, so a user with a password is needed. */
    toOpen?: boolean;
    onsaved?: (database: Database) => void;
  }

  let { server, probe, database, onclose, toOpen = false, onsaved }: Props = $props();

  // The form starts with what is known and does not follow it.
  // svelte-ignore state_referenced_locally
  const before = database;
  const login = before?.login;
  const known = login?.kind === 'password' && login.password === true;
  let name = $state(before?.name ?? '');
  let engine = $state<DatabaseEngine>(before?.engine ?? 'mysql');
  let host = $state(before?.host ?? '127.0.0.1');
  let port = $state(before ? String(before.port) : '');
  // svelte-ignore state_referenced_locally
  let kind = $state<DatabaseLogin['kind']>(toOpen ? 'password' : (login?.kind ?? 'password'));
  let username = $state(login?.kind === 'password' ? login.username : '');
  let password = $state('');
  let failure = $state<IpcError>();
  let busy = $state(false);

  const isLocal = $derived(['127.0.0.1', 'localhost', '::1'].includes(host.trim()));
  const mayAdmin = $derived(
    !before?.container && isLocal && (probe.uid === 0 || server.sudo.kind !== 'none'),
  );
  const passwordOnly = $derived(!isFull(engine));
  const options = $derived([
    { value: 'password' as const, label: 'User and password' },
    ...(before?.container && !toOpen
      ? [{ value: 'container' as const, label: 'What the container was started with' }]
      : []),
    ...(mayAdmin && !passwordOnly && !toOpen
      ? [
          {
            value: 'system' as const,
            label: `Administrator of the server${probe.uid === 0 ? '' : ' (uses sudo)'}`,
          },
        ]
      : []),
  ]);
  const complete = $derived(
    name.trim() !== '' &&
      (!toOpen || password !== '' || known) &&
      host.trim() !== '' &&
      (kind !== 'password' || username.trim() !== '' || !isFull(engine)),
  );

  async function save() {
    busy = true;
    failure = undefined;
    const next: Database = {
      id: before?.id ?? '',
      server: server.id,
      name: name.trim(),
      engine,
      container: before?.container ?? '',
      host: host.trim(),
      port: +port || ENGINE_PORTS[engine],
      login:
        kind === 'password'
          ? { kind, username: username.trim() || 'default', password: password || known || null }
          : { kind },
    };
    try {
      // Tried first, so that nothing wrong is saved.
      await databases.info(server.id, next);
      await databases.save(server.id, next);
      onsaved?.(next);
      onclose();
    } catch (thrown) {
      failure = toIpcError(thrown);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog
  open
  title={before ? `Log in to ${before.name}` : `Add a database of ${server.name}`}
  {onclose}
>
  <form
    id="login"
    onsubmit={(event) => {
      event.preventDefault();
      if (complete) void save();
    }}
  >
    {#if toOpen}
      <p>Adminer needs a user of the database with a password. VYRON asks for it only once.</p>
    {/if}
    {#if !toOpen}<TextField label="Name in VYRON" bind:value={name} />{/if}
    {#if !before}
      <Select
        label="Kind"
        bind:value={engine}
        options={(['mysql', 'postgres', 'mongo', 'redis'] as const).map((value) => ({
          value,
          label: ENGINE_NAMES[value],
        }))}
      />
      <div class="target">
        <TextField label="Host, as the server sees it" mono bind:value={host} />
        <TextField
          label="Port"
          inputmode="numeric"
          bind:value={port}
          placeholder={String(ENGINE_PORTS[engine])}
        />
      </div>
    {/if}
    {#if options.length > 1}
      <Select label="Log in with" bind:value={kind} {options} />
    {/if}
    {#if kind === 'password'}
      <TextField
        label="User"
        bind:value={username}
        autofocus={toOpen}
        placeholder={passwordOnly ? 'default' : ''}
      />
      <TextField
        label="Password"
        type="password"
        bind:value={password}
        hint={known
          ? 'Saved. Leave empty to keep it.'
          : passwordOnly
            ? 'Kept in the encrypted vault. Leave both empty when it asks for none.'
            : 'Kept in the encrypted vault. Adminer opens with it.'}
      />
    {/if}
    {#if failure}
      <div class="failure" role="alert">
        <p>{failure.message}</p>
        {#if failure.hint}<p>{failure.hint}</p>{/if}
        {#if failure.detail}<pre class="selectable">{failure.detail}</pre>{/if}
      </div>
    {/if}
  </form>
  {#snippet footer()}
    <Button onclick={onclose}>Cancel</Button>
    <Button variant="primary" type="submit" form="login" disabled={!complete} loading={busy}>
      {toOpen ? 'Save and open' : 'Check and save'}
    </Button>
  {/snippet}
</Dialog>

<style>
  form {
    display: grid;
    gap: var(--s-4);
  }
  .target {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 112px;
    gap: var(--s-3);
  }
  .failure {
    color: var(--danger);
  }
  pre {
    margin: var(--s-2) 0 0;
    color: var(--text-1);
    font-size: var(--fs-12);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
