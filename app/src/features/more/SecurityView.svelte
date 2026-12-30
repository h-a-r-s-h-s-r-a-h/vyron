<script lang="ts">
  import { untrack } from 'svelte';

  import { Button, ErrorState, Select, Skeleton, TextField, toasts } from '$lib/design';
  import { type Finding, type IpcError, type Jail, serverCall, toIpcError } from '$lib/ipc';
  import { files } from '$lib/stores/files.svelte';
  import { report } from '$lib/stores/servers.svelte';

  import type { PartProps } from './part';

  let { server, isRoot, mayAct, ask }: PartProps = $props();

  const LEVELS = { bad: 'Fix this', notice: 'Look at this', unknown: 'Not known', good: 'Good' };

  const sudo = $derived(!isRoot && server.sudo.kind !== 'none');
  let findings = $state.raw<Finding[]>();
  let failure = $state<IpcError>();
  let jails = $state.raw<Jail[]>();
  let jail = $state('');
  let address = $state('');
  let busy = $state(false);

  async function check(root: boolean) {
    busy = true;
    try {
      findings = await serverCall<Finding[]>(server.id, 'security', { do: 'check', root });
      failure = undefined;
    } catch (thrown) {
      failure = toIpcError(thrown);
    } finally {
      busy = false;
    }
  }
  $effect(() => {
    void untrack(() => check(isRoot));
  });

  async function readJails() {
    try {
      jails = await serverCall<Jail[]>(server.id, 'security', { do: 'jails' });
      jail ||= jails[0]?.name ?? '';
    } catch (thrown) {
      report(thrown);
    }
  }
  async function change(what: 'ban' | 'unban', from: string, who: string) {
    try {
      await serverCall(server.id, 'security', { do: what, jail: from, address: who });
      toasts.ok(what === 'ban' ? `${who} is shut out.` : `${who} may try again.`);
      address = '';
      await readJails();
    } catch (thrown) {
      report(thrown);
    }
  }
  const askToBan = () => {
    const [from, who] = [jail, address.trim()];
    ask({
      title: `Shut ${who} out of ${server.name}?`,
      message: `fail2ban blocks this address with the rule ${from}, for as long as the rule says.`,
      confirmLabel: 'Shut out',
      destructive: true,
      name: who,
      run: () => void change('ban', from, who),
    });
  };
  const ORDER = ['bad', 'notice', 'unknown', 'good'];
  const sorted = $derived(
    findings?.toSorted((a, b) => ORDER.indexOf(a.level) - ORDER.indexOf(b.level)) ?? [],
  );
</script>

{#if failure}
  <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail} />
{:else if !findings}
  <Skeleton rows={8} label="Checking the server" />
{:else}
  <section aria-label="Check-up">
    <div class="bar">
      <h2>Check-up</h2>
      <div class="buttons">
        <Button onclick={() => files.editSystem(server.id, '/etc/ssh/sshd_config')}>
          Settings of the SSH server
        </Button>
        <Button loading={busy} onclick={() => check(isRoot || sudo)}>
          {sudo ? 'Check everything with sudo' : 'Check again'}
        </Button>
      </div>
    </div>
    <ul>
      {#each sorted as finding (finding.id)}
        <li class="entry">
          <span class={['level', finding.level]}>{LEVELS[finding.level]}</span>
          <div class="text">
            <strong>{finding.title}</strong>
            {#if finding.detail}<span class="quiet">{finding.detail}</span>{/if}
            {#each finding.lines as line, index (index)}<code class="selectable">
                {line}
              </code>{/each}
          </div>
        </li>
      {/each}
    </ul>
    <p class="quiet">
      This looks for common mistakes. It does not find an intruder, and changes nothing.
    </p>
  </section>
{/if}

<section aria-label="fail2ban">
  <div class="bar">
    <h2>fail2ban</h2>
    <Button disabled={!isRoot && !sudo} onclick={readJails}>
      {isRoot ? 'Show who is shut out' : 'Show who is shut out, with sudo'}
    </Button>
  </div>
  {#if jails}
    <ul>
      {#each jails as entry (entry.name)}
        <li class="entry">
          <div class="text">
            <strong>{entry.name}</strong>
            <span class="quiet">
              {entry.failed} failed tries now, {entry.total} since it started
            </span>
          </div>
          <div class="buttons">
            {#each entry.banned as who (who)}
              <Button
                disabled={!mayAct}
                aria-label="Let {who} in again"
                title="Let this address in again"
                onclick={() => change('unban', entry.name, who)}
              >
                {who} ×
              </Button>
            {:else}
              <span class="quiet">Nobody is shut out</span>
            {/each}
          </div>
        </li>
      {:else}
        <li class="entry quiet">It has no rules that are switched on.</li>
      {/each}
    </ul>
    {#if jails.length}
      <form
        onsubmit={(event) => {
          event.preventDefault();
          askToBan();
        }}
      >
        <Select
          label="Rule"
          bind:value={jail}
          options={jails.map(({ name }) => ({ value: name, label: name }))}
        />
        <div class="wide">
          <TextField label="Address" mono placeholder="203.0.113.7" bind:value={address} />
        </div>
        <Button type="submit" disabled={!mayAct || !address.trim()}>Shut out</Button>
      </form>
    {/if}
  {/if}
</section>

<style>
  .level {
    flex: none;
    width: 92px;
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .level.bad {
    color: var(--danger);
  }
  .level.notice {
    color: var(--warn);
  }
  .level.good {
    color: var(--ok);
  }
  code {
    font-size: var(--fs-12);
  }
</style>
