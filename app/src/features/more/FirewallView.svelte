<script lang="ts">
  import { untrack } from 'svelte';

  import { Button, Dialog, EmptyState, ErrorState, Select, Skeleton, TextField } from '$lib/design';
  import {
    type FirewallRule,
    type FirewallStatus,
    type FirewallVerdict,
    type IpcError,
    serverCall,
    toIpcError,
  } from '$lib/ipc';
  import { report } from '$lib/stores/servers.svelte';

  import type { PartProps } from './part';

  let { server, probe, isRoot, mayAct, ask }: PartProps = $props();

  let status = $state.raw<FirewallStatus>();
  let failure = $state<IpcError>();
  let busy = $state(false);
  let raw = $state<string>();
  let adding = $state(false);
  let verdict = $state<FirewallVerdict>('allow');
  let port = $state('');
  let protocol = $state('tcp');
  let from = $state('');
  let refused = $state<IpcError>();

  const known = $derived(probe.tools.includes('ufw') || probe.tools.includes('firewall-cmd'));
  /** Reading needs root too, so nothing is asked before the user wants it. */
  let wanted = $state(untrack(() => isRoot || server.sudo.kind !== 'ask'));

  async function read() {
    failure = undefined;
    try {
      status = await serverCall<FirewallStatus>(server.id, 'firewall', { do: 'status' });
    } catch (thrown) {
      failure = toIpcError(thrown);
    }
  }
  $effect(() => {
    if (wanted && known) void untrack(read);
  });

  type Request = { do: string } & Record<string, unknown>;
  async function change(request: Request) {
    busy = true;
    try {
      await serverCall(server.id, 'firewall', request);
      await read();
      return undefined;
    } catch (thrown) {
      return toIpcError(thrown);
    } finally {
      busy = false;
    }
  }
  const quickly = async (request: Request) => {
    const error = await change(request);
    if (error) report(error);
  };

  async function add() {
    refused = await change({
      do: 'add',
      verdict,
      port: port.trim().replace('-', ':'),
      protocol,
      from: from.trim(),
    });
    if (refused) return;
    adding = false;
    port = from = '';
  }

  async function showRaw() {
    try {
      const all = await serverCall<FirewallStatus>(server.id, 'firewall', {
        do: 'status',
        raw: true,
      });
      raw = all.raw;
    } catch (thrown) {
      report(thrown);
    }
  }

  const VERDICTS = { allow: 'Allow', deny: 'Drop', reject: 'Refuse', limit: 'Limit' };
  const words = (rule: FirewallRule) =>
    [
      rule.port ? `port ${rule.port}${rule.protocol ? `/${rule.protocol}` : ''}` : 'everything',
      rule.opens.length ? `(${rule.opens.join(', ')})` : '',
      rule.incoming ? `from ${rule.from || 'everywhere'}` : 'going out or through',
      rule.to ? `on ${rule.to}` : '',
    ]
      .filter(Boolean)
      .join(' ');

  function switchOn() {
    if (!status) return;
    const missing = !status.admitted;
    ask({
      title: `Switch the firewall on for ${server.name}?`,
      message: `${
        missing
          ? `No rule lets SSH in. VYRON first adds one for port ${status.login.port}, or nobody could log in.\n\n`
          : ''
      }Whatever no rule allows is then ${status.default === 'allow' ? 'still allowed' : 'closed'}. Docker opens the ports of containers past ufw.`,
      confirmLabel: missing ? 'Allow SSH and switch on' : 'Switch on',
      run: () => void quickly({ do: 'enable', allow_ssh: missing }),
    });
  }
</script>

{#if !known}
  <EmptyState
    message="No firewall VYRON knows is installed."
    detail="VYRON works with ufw and firewalld."
  />
{:else if !wanted}
  <EmptyState message="Only root may read the rules of the firewall.">
    {#snippet action()}
      <Button variant="primary" onclick={() => (wanted = true)}>Read them with sudo</Button>
    {/snippet}
  </EmptyState>
{:else if failure && !status}
  <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail}>
    {#snippet action()}<Button onclick={read}>Try again</Button>{/snippet}
  </ErrorState>
{:else if !status}
  <Skeleton rows={5} label="Reading the firewall" />
{:else}
  <div class="bar">
    <div>
      <h2>{status.tool} is {status.active ? 'on' : 'off'}</h2>
      <span class="quiet">
        {status.default === 'allow'
          ? 'Everything comes in unless a rule closes it.'
          : 'Nothing comes in unless a rule allows it.'}
        You come in through port {status.login.port}{status.login.from
          ? ` from ${status.login.from}`
          : ''}.
      </span>
    </div>
    <div class="buttons">
      <Button onclick={showRaw}>Rules of the kernel</Button>
      {#if status.active}
        <Button
          disabled={!mayAct || busy}
          onclick={() =>
            ask({
              title: `Switch the firewall off for ${server.name}?`,
              message: 'Every service that listens can then be reached from outside.',
              confirmLabel: 'Switch off',
              destructive: true,
              name: server.name,
              run: () => void quickly({ do: 'disable' }),
            })}
        >
          Switch off
        </Button>
      {:else}
        <Button disabled={!mayAct || busy} onclick={switchOn}>Switch on</Button>
      {/if}
      <Button variant="primary" disabled={!mayAct || busy} onclick={() => (adding = true)}>
        New rule
      </Button>
    </div>
  </div>
  <ul>
    {#each status.rules as rule (rule.id)}
      <li class="entry">
        <div class="text">
          <span><strong>{VERDICTS[rule.verdict]}</strong> {words(rule)}</span>
          {#if rule.comment}<span class="quiet">{rule.comment}</span>{/if}
        </div>
        <Button
          disabled={!mayAct || busy}
          aria-label="Delete the rule: {VERDICTS[rule.verdict]} {words(rule)}"
          onclick={() =>
            ask({
              title: `Delete this rule on ${server.name}?`,
              message: `${VERDICTS[rule.verdict]} ${words(rule)}`,
              confirmLabel: 'Delete',
              destructive: true,
              run: () => void quickly({ do: 'delete', id: rule.id }),
            })}
        >
          Delete
        </Button>
      </li>
    {:else}
      <li><EmptyState message="There are no rules yet." /></li>
    {/each}
  </ul>
{/if}

{#if adding}
  <Dialog open title="New rule on {server.name}" onclose={() => (adding = false)}>
    <form
      id="rule-form"
      onsubmit={(event) => {
        event.preventDefault();
        void add();
      }}
    >
      <Select
        label="What to do"
        bind:value={verdict}
        options={[
          { value: 'allow', label: 'Allow' },
          ...(status?.tool === 'ufw'
            ? [{ value: 'limit' as const, label: 'Allow, but limit how often' }]
            : []),
          { value: 'reject', label: 'Refuse' },
          { value: 'deny', label: 'Drop without an answer' },
        ]}
      />
      <TextField label="Port or range" mono placeholder="443 or 6000:6007" bind:value={port} />
      <Select
        label="Protocol"
        bind:value={protocol}
        options={[
          { value: 'tcp', label: 'TCP' },
          { value: 'udp', label: 'UDP' },
          { value: '', label: 'Both' },
        ]}
      />
      <TextField label="From" mono placeholder="everywhere" bind:value={from} />
    </form>
    {#if refused}
      <p class="refused" role="alert">{refused.message} {refused.hint ?? ''}</p>
    {/if}
    {#snippet footer()}
      <Button onclick={() => (adding = false)}>Cancel</Button>
      <Button
        type="submit"
        form="rule-form"
        variant="primary"
        loading={busy}
        disabled={!port.trim()}
      >
        Add rule
      </Button>
    {/snippet}
  </Dialog>
{/if}
{#if raw !== undefined}
  <Dialog
    open
    title="Rules of the kernel on {server.name}"
    onclose={() => (raw = undefined)}
    width="lg"
  >
    <pre class="selectable" data-scroll-x>{raw || 'There are none.'}</pre>
    {#snippet footer()}
      <Button variant="primary" onclick={() => (raw = undefined)}>Close</Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  form {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--s-4);
  }
  .refused {
    margin-top: var(--s-4);
    color: var(--danger);
  }
</style>
