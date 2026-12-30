<script lang="ts">
  import { Button, Checkbox, Dialog, Select, TextField } from '$lib/design';
  import { type IpcError, type Route, type Server, serverCall, toIpcError } from '$lib/ipc';
  import type { Tunnel } from '$lib/ipc';
  import { tunnels } from '$lib/stores/tunnels.svelte';

  interface Props {
    server: Server;
    /** The one to change; undefined for a new one. */
    tunnel: Tunnel | undefined;
    onclose: () => void;
  }

  let { server, tunnel, onclose }: Props = $props();

  // The form starts with what is saved and does not follow it.
  // svelte-ignore state_referenced_locally
  const before = tunnel;
  const route = before?.route;
  let name = $state(before?.name ?? '');
  let kind = $state<Route['kind']>(route?.kind ?? 'local');
  let here = $state(
    route && route.kind !== 'remote' && route.local_port ? String(route.local_port) : '',
  );
  let there = $state(route?.kind === 'remote' ? String(route.remote_port) : '');
  let host = $state(route && route.kind !== 'socks' ? route.host : '127.0.0.1');
  let port = $state(route && route.kind !== 'socks' ? String(route.port) : '');
  let everywhere = $state(route?.kind === 'remote' && route.everywhere);
  let web = $state(before?.web ?? false);
  let auto = $state(before?.auto_start ?? false);
  let failure = $state<IpcError>();
  let busy = $state(false);

  const HINTS: Record<Route['kind'], string> = {
    local: 'Programs on this computer reach something that only the server can reach.',
    remote: 'Programs on the server reach something on this computer or in its network.',
    socks: 'Programs on this computer use the internet and the network of the server.',
  };

  const bad = (text: string, optional = false) =>
    text.trim() === '' ? !optional : !/^\d+$/.test(text.trim()) || +text < 1 || +text > 65535;
  const PORT = 'A number from 1 to 65535.';

  const complete = $derived(
    name.trim() !== '' &&
      (kind === 'remote' ? !bad(there) : !bad(here, true)) &&
      (kind === 'socks' || (host.trim() !== '' && !bad(port))),
  );

  async function save(start: boolean) {
    busy = true;
    const target = { host: host.trim(), port: +port };
    const chosen: Route =
      kind === 'local'
        ? { kind, local_port: +here, ...target }
        : kind === 'remote'
          ? { kind, remote_port: +there, everywhere, ...target }
          : { kind, local_port: +here };
    const next: Tunnel = {
      id: before?.id ?? '',
      server: server.id,
      name: name.trim(),
      route: chosen,
      auto_start: auto,
      web: web && kind === 'local',
    };
    try {
      const id = await serverCall<string>(server.id, 'tunnels', { do: 'save', tunnel: next });
      onclose();
      if (start) await tunnels.change(server.id, { do: 'start', id });
      else await tunnels.read(server.id);
    } catch (thrown) {
      failure = toIpcError(thrown);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog open title={before ? `Change ${before.name}` : `New tunnel on ${server.name}`} {onclose}>
  <form
    id="tunnel"
    onsubmit={(event) => {
      event.preventDefault();
      if (complete) void save(true);
    }}
  >
    <TextField label="Name" bind:value={name} placeholder="Shop admin" />
    <Select
      label="Direction"
      bind:value={kind}
      hint={HINTS[kind]}
      options={[
        { value: 'local', label: 'From this computer to the server' },
        { value: 'remote', label: 'From the server to this computer', disabled: server.read_only },
        { value: 'socks', label: 'Proxy through the server (SOCKS)' },
      ]}
    />
    {#if kind === 'remote'}
      <TextField
        label="Port on the server"
        inputmode="numeric"
        bind:value={there}
        {...there && bad(there) ? { error: PORT } : {}}
      />
    {:else}
      <TextField
        label="Port on this computer"
        inputmode="numeric"
        bind:value={here}
        hint="Leave empty to take a free one."
        {...bad(here, true) ? { error: PORT } : {}}
      />
    {/if}
    {#if kind !== 'socks'}
      <div class="target">
        <TextField
          label={kind === 'local'
            ? 'Goes to, as the server sees it'
            : 'Goes to, as this computer sees it'}
          mono
          bind:value={host}
        />
        <TextField
          label="Port"
          inputmode="numeric"
          bind:value={port}
          {...port && bad(port) ? { error: PORT } : {}}
        />
      </div>
    {/if}
    {#if kind === 'local'}
      <Checkbox label="It is a web page" bind:checked={web} />
    {:else if kind === 'remote'}
      <Checkbox
        label="Also for other computers, not only for the server"
        bind:checked={everywhere}
      />
      {#if everywhere}
        <p class="note">
          Whoever reaches the server can then use this port. The server has to allow it with
          GatewayPorts.
        </p>
      {/if}
    {/if}
    <Checkbox label="Start when the server is connected" bind:checked={auto} />
    {#if failure}<p class="failure" role="alert">{failure.message}</p>{/if}
  </form>
  {#snippet footer()}
    <Button onclick={onclose}>Cancel</Button>
    <Button disabled={!complete || busy} onclick={() => save(false)}>Save</Button>
    <Button variant="primary" type="submit" form="tunnel" disabled={!complete} loading={busy}>
      Save and start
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
  .note {
    color: var(--warn);
    font-size: var(--fs-12);
  }
  .failure {
    color: var(--danger);
  }
</style>
