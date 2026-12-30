<script lang="ts">
  import { untrack } from 'svelte';

  import { Button, EmptyState, ErrorState, Skeleton, TextField } from '$lib/design';
  import {
    type Certificate,
    type IpcError,
    serverCall,
    toIpcError,
    type WebServer,
  } from '$lib/ipc';
  import { layout } from '$lib/stores/layout.svelte';
  import { runs } from '$lib/stores/runs.svelte';
  import { report } from '$lib/stores/servers.svelte';
  import { daysLeft, expiryText, WARN_DAYS } from '$lib/web';

  import type { PartProps } from './part';

  let { server, probe, isRoot, mayAct, ask }: PartProps = $props();

  let list = $state.raw<Certificate[]>();
  let failure = $state<IpcError>();
  let root = $state(untrack(() => isRoot));
  let host = $state('');
  let served = $state.raw<{ host: string; certificate: Certificate }>();
  let busy = $state(false);

  async function read() {
    list = undefined;
    failure = undefined;
    try {
      const web = await serverCall<WebServer[]>(server.id, 'web', { do: 'list' });
      const paths = web.flatMap((entry) => entry.certificates);
      list = await serverCall<Certificate[]>(server.id, 'web', { do: 'certificates', paths, root });
      list.sort((a, b) => (a.expires ?? 0) - (b.expires ?? 0));
    } catch (thrown) {
      failure = toIpcError(thrown);
      root = isRoot;
    }
  }
  $effect(() => {
    void untrack(read);
  });

  const maySudo = $derived(!isRoot && server.sudo.kind !== 'none');
  const tone = (certificate: Certificate) => {
    if (certificate.expires === null) return 'quiet';
    const days = daysLeft(certificate.expires);
    return days < 3 ? 'bad' : days < WARN_DAYS ? 'warn' : 'quiet';
  };
  const until = (expires: number) =>
    new Date(expires * 1000).toLocaleDateString(undefined, { dateStyle: 'medium' });

  async function look() {
    const [name = '', port] =
      host
        .trim()
        .replace(/^https?:\/\//, '')
        .split('/')[0]
        ?.split(':') ?? [];
    busy = true;
    served = undefined;
    try {
      const certificate = await serverCall<Certificate>(server.id, 'web', {
        do: 'served',
        host: name,
        port: Number(port ?? 443) || 443,
      });
      served = { host: name, certificate };
    } catch (thrown) {
      report(thrown);
    } finally {
      busy = false;
    }
  }

  async function renew(dry_run: boolean) {
    await runs.start(server.id, dry_run ? 'Try a renewal' : 'Renew certificates', {
      kind: 'certificates',
      dry_run,
    });
    layout.openDock('output');
  }
</script>

{#snippet lines(certificate: Certificate)}
  <strong>{certificate.names.join(', ') || certificate.path}</strong>
  {#if certificate.expires !== null}
    <span class={tone(certificate)}>
      It {expiryText(certificate.expires)}, on {until(certificate.expires)}
    </span>
  {/if}
  {#if certificate.problem}<span class="bad">{certificate.problem}</span>{/if}
  <span class="quiet">
    {certificate.issuer ? `From ${certificate.issuer}. ` : ''}{certificate.certbot
      ? 'Renewed by certbot. '
      : ''}{certificate.path === 'served' ? '' : certificate.path}
  </span>
{/snippet}

<div class="bar">
  <h2>On this server</h2>
  <div class="buttons">
    {#if maySudo && !root}
      <Button
        onclick={() => {
          root = true;
          void read();
        }}
      >
        Show all with sudo
      </Button>
    {/if}
    {#if probe.tools.includes('certbot')}
      <Button disabled={!maySudo && !isRoot} onclick={() => renew(true)}>Try a renewal</Button>
      <Button
        disabled={!mayAct}
        onclick={() =>
          ask({
            title: `Renew certificates on ${server.name}?`,
            message:
              'Certbot renews those that end within 30 days, and asks the issuer for new ones.',
            confirmLabel: 'Renew',
            run: () => void renew(false),
          })}
      >
        Renew
      </Button>
    {/if}
  </div>
</div>
{#if failure}
  <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail}>
    {#snippet action()}<Button onclick={read}>Try again</Button>{/snippet}
  </ErrorState>
{:else if !list}
  <Skeleton rows={4} label="Reading certificates" />
{:else}
  <ul>
    {#each list as certificate (certificate.path)}
      <li class="entry"><div class="text">{@render lines(certificate)}</div></li>
    {:else}
      <li>
        <EmptyState
          message="No certificates were found."
          detail={maySudo && !root
            ? 'Those of certbot can only be read with sudo.'
            : 'Web servers here use none, and certbot has none.'}
        />
      </li>
    {/each}
  </ul>
{/if}

<h2>What a site shows to visitors</h2>
<form
  onsubmit={(event) => {
    event.preventDefault();
    void look();
  }}
>
  <TextField
    label="Address, as seen from the server"
    placeholder="shop.example.com"
    mono
    bind:value={host}
  />
  <Button type="submit" loading={busy} disabled={!host.trim()}>Look</Button>
</form>
{#if served}
  <div class="entry" role="status">
    <div class="text">{@render lines(served.certificate)}</div>
  </div>
{/if}

<style>
  form {
    display: flex;
    align-items: end;
    gap: var(--s-2);
    max-width: 480px;
    margin-top: var(--s-3);
  }
  form > :global(.field) {
    flex: 1;
  }
</style>
