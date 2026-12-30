<script lang="ts">
  import Server from '@lucide/svelte/icons/server';

  import { Button, Dialog, Kbd } from '$lib/design';
  import type { GitAccount } from '$lib/ipc';
  import { git, type NetworkAction, unusable } from '$lib/stores/git.svelte';
  import { layout } from '$lib/stores/layout.svelte';
  import { servers } from '$lib/stores/servers.svelte';

  interface Props {
    action: NetworkAction;
  }

  let { action }: Props = $props();

  interface Choice {
    id: string | null;
    account?: GitAccount;
    /** Why it cannot be used here. */
    reason?: string | undefined;
  }

  // Those that can be used come first, so that the numbers have no gaps.
  const choices: Choice[] = $derived([
    ...servers.gitAccounts
      .filter((account) => !unusable(account, action.remote))
      .map((account) => ({ id: account.id, account })),
    { id: null },
    ...servers.gitAccounts
      .filter((account) => unusable(account, action.remote))
      .map((account) => ({ id: account.id, account, reason: unusable(account, action.remote) })),
  ]);
  const usable = $derived(choices.filter((choice) => !choice.reason));

  // svelte-ignore state_referenced_locally
  let chosen = $state<string | null>(git.preferred(action));
  let list = $state<HTMLDivElement>();
  $effect(() => list?.focus());

  const initials = (text: string) =>
    text
      .split(/[\s._-]+/)
      .slice(0, 2)
      .map((word) => word.charAt(0).toUpperCase())
      .join('');

  const confirm = () => void git.run(action, chosen);

  function onkeydown(event: KeyboardEvent) {
    const index = usable.findIndex((choice) => choice.id === chosen);
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step) chosen = usable[(index + step + usable.length) % usable.length]?.id ?? null;
    else if (/^[1-9]$/.test(event.key)) {
      const choice = usable[Number(event.key) - 1];
      if (!choice) return;
      chosen = choice.id;
    } else if (event.key === 'Enter') confirm();
    else return;
    event.preventDefault();
  }
</script>

<Dialog
  open
  title="{action.title}: which account?"
  onclose={() => (git.asking = undefined)}
  width="md"
>
  <dl>
    <dt>Repository</dt>
    <dd>{action.name} on {servers.get(action.server)?.name ?? ''}</dd>
    <dt>Remote</dt>
    <dd class="mono">{action.remote?.url ?? 'none'}</dd>
    {#if action.branch}
      <dt>Branch</dt>
      <dd class="mono">{action.branch}</dd>
    {/if}
  </dl>
  <div
    bind:this={list}
    class="choices"
    role="listbox"
    tabindex="0"
    aria-label="Accounts"
    aria-activedescendant="account-{chosen ?? 'server'}"
    {onkeydown}
  >
    {#each choices as { id, account, reason } (id)}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div
        id="account-{id ?? 'server'}"
        role="option"
        tabindex="-1"
        class="choice"
        aria-selected={id === chosen}
        aria-disabled={reason !== undefined}
        onclick={() => {
          if (!reason) chosen = id;
        }}
        ondblclick={() => {
          if (!reason) confirm();
        }}
      >
        {#if account?.avatar}
          <img src={account.avatar} alt="" />
        {:else}
          <span class="initials" aria-hidden="true">
            {#if account}{initials(account.label)}{:else}<Server size={14} />{/if}
          </span>
        {/if}
        <span class="text">
          <strong>{account ? account.label : "Server's own credentials"}</strong>
          <span>
            {#if reason}{reason}{:else if account}
              {account.username ? `${account.username} on ` : ''}{account.host}
            {:else}Whatever is set up on the server{/if}
          </span>
        </span>
        {#if !reason && usable.findIndex((choice) => choice.id === id) < 9}
          <Kbd shortcut={String(usable.findIndex((choice) => choice.id === id) + 1)} />
        {/if}
      </div>
    {/each}
  </div>
  {#if !servers.gitAccounts.length}
    <p class="hint">
      Private repositories need an account.
      <button
        type="button"
        onclick={() => {
          git.asking = undefined;
          layout.show('accounts');
        }}
      >
        Add one
      </button>
    </p>
  {/if}
  {#snippet footer()}
    <Button onclick={() => (git.asking = undefined)}>Cancel</Button>
    <Button variant="primary" onclick={confirm}>{action.title}</Button>
  {/snippet}
</Dialog>

<style>
  dl {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: var(--s-1) var(--s-4);
    margin: 0 0 var(--s-4);
  }
  dt {
    color: var(--text-2);
  }
  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .mono {
    font-family: var(--font-mono);
    font-size: var(--fs-12);
  }
  .choices {
    display: grid;
    gap: var(--s-1);
    border-radius: var(--r-1);
  }
  .choice {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    min-height: 44px;
    padding: var(--s-1) var(--s-3);
    border: 1px solid transparent;
    border-radius: var(--r-1);
    cursor: pointer;
  }
  .choice:hover {
    background: var(--bg-2);
  }
  .choice[aria-selected='true'] {
    border-color: var(--accent-hover);
    background: var(--accent-soft);
  }
  .choice[aria-disabled='true'] {
    background: none;
    color: var(--text-2);
    cursor: default;
  }
  img,
  .initials {
    flex: none;
    width: 28px;
    height: 28px;
    border-radius: var(--r-round);
  }
  .initials {
    display: grid;
    place-items: center;
    background: var(--bg-3);
    color: var(--text-1);
    font-size: var(--fs-12);
  }
  .choice[aria-disabled='true'] img,
  .choice[aria-disabled='true'] .initials {
    filter: grayscale(1);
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
  .text > span {
    color: var(--text-1);
    font-size: var(--fs-12);
  }
  .choice[aria-disabled='true'] .text > * {
    color: var(--text-2);
  }
  .hint {
    margin-top: var(--s-3);
    color: var(--text-1);
  }
  .hint button {
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent-text);
    text-decoration: underline;
  }
</style>
