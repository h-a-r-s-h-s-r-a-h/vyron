<script lang="ts">
  import { untrack } from 'svelte';

  import { Badge, Button, Checkbox, ErrorState, Skeleton } from '$lib/design';
  import { formatAgo } from '$lib/format';
  import { type Account, type IpcError, serverCall, toIpcError, type UserSession } from '$lib/ipc';
  import { report } from '$lib/stores/servers.svelte';

  import KeysDialog from './KeysDialog.svelte';
  import type { PartProps } from './part';

  let { server, probe, isRoot, mayAct, ask }: PartProps = $props();

  const STATES = {
    open: '',
    locked: 'No password login',
    no_password: 'Empty password',
    expired: 'Expired',
  };

  const sudo = $derived(!isRoot && server.sudo.kind !== 'none');
  let accounts = $state.raw<Account[]>();
  let sessions = $state.raw<UserSession[]>([]);
  let logins = $state.raw<{ good: string | null; failed: string | null }>();
  let failure = $state<IpcError>();
  let all = $state(false);
  let keysOf = $state.raw<Account>();
  let busy = $state(false);

  async function read(root: boolean) {
    busy = true;
    try {
      [accounts, sessions, logins] = await Promise.all([
        serverCall<Account[]>(server.id, 'users', { do: 'list', root }),
        serverCall<UserSession[]>(server.id, 'users', { do: 'sessions' }),
        serverCall<NonNullable<typeof logins>>(server.id, 'users', { do: 'logins', root }),
      ]);
      failure = undefined;
    } catch (thrown) {
      failure = toIpcError(thrown);
    } finally {
      busy = false;
    }
  }
  $effect(() => {
    void untrack(() => read(isRoot));
  });

  const people = $derived(accounts?.filter((user) => all || user.may_login) ?? []);

  const askToEnd = (session: UserSession) =>
    ask({
      title: `Disconnect ${session.user} from ${server.name}?`,
      message: `What runs in this login${session.from ? ` from ${session.from}` : ''} is stopped, and work that is not saved is lost. The user can log in again.`,
      confirmLabel: 'Disconnect',
      destructive: true,
      name: session.user,
      run: () =>
        void serverCall(server.id, 'users', { do: 'end', pid: session.pid }).then(async () => {
          sessions = await serverCall<UserSession[]>(server.id, 'users', { do: 'sessions' });
        }, report),
    });
</script>

{#if failure}
  <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail} />
{:else if !accounts}
  <Skeleton rows={6} label="Reading the users" />
{:else}
  <section aria-label="Logged in now">
    <h2>Logged in now</h2>
    <ul>
      {#each sessions as session (session.pid)}
        <li class="entry">
          <div class="text">
            <strong>{session.user}</strong>
            <span class="quiet">
              {[session.from, session.terminal || 'without a terminal'].filter(Boolean).join(', ')},
              {formatAgo(session.since)}
            </span>
          </div>
          {#if session.own}
            <Badge>VYRON itself</Badge>
          {:else}
            <Button
              disabled={!mayAct}
              aria-label="Disconnect {session.user}, process {session.pid}"
              onclick={() => askToEnd(session)}
            >
              Disconnect
            </Button>
          {/if}
        </li>
      {:else}
        <li class="entry quiet">Nobody that this user can see.</li>
      {/each}
    </ul>
  </section>
  <section aria-label="Users">
    <div class="bar">
      <h2>Users</h2>
      <div class="buttons">
        <Checkbox label="Also those of programs" bind:checked={all} />
        {#if sudo}
          <Button loading={busy} onclick={() => read(true)}>Read everything with sudo</Button>
        {/if}
      </div>
    </div>
    <ul>
      {#each people as user (user.name)}
        <li class="entry">
          <div class="text">
            <strong>{user.name} <span class="quiet">{user.uid}</span></strong>
            <span class="quiet">
              {user.home}, {user.shell}{user.groups.length
                ? `, in the groups ${user.groups.join(', ')}`
                : ''}
            </span>
          </div>
          {#if user.state && STATES[user.state]}
            <span class={user.state === 'no_password' ? 'bad' : 'quiet'}>
              {STATES[user.state]}
            </span>
          {/if}
          <Button
            disabled={!isRoot && !sudo && user.name !== probe.user}
            aria-label="Login keys of {user.name}"
            onclick={() => (keysOf = user)}
          >
            Login keys
          </Button>
        </li>
      {/each}
    </ul>
  </section>
  <section aria-label="Last logins">
    <h2>Last logins</h2>
    <pre class="selectable" data-scroll-x>{logins?.good || 'The server keeps no list.'}</pre>
  </section>
  <section aria-label="Failed logins">
    <h2>Failed logins</h2>
    {#if logins?.failed === null}
      <p class="quiet">
        Only root can read them{sudo ? '. Read everything with sudo above.' : '.'}
      </p>
    {:else}
      <pre class="selectable" data-scroll-x>{logins?.failed || 'None were found.'}</pre>
    {/if}
  </section>
{/if}

{#if keysOf}
  <KeysDialog
    {server}
    user={keysOf.name}
    root={sudo && keysOf.name !== probe.user}
    onclose={() => (keysOf = undefined)}
  />
{/if}
