<script lang="ts">
  import { untrack } from 'svelte';

  import { Button, Dialog, Skeleton, TextArea } from '$lib/design';
  import { type IpcError, type LoginKey, type Server, serverCall, toIpcError } from '$lib/ipc';

  import type { Question } from '../workspace/ask';
  import AskDialog from '../workspace/AskDialog.svelte';

  interface Props {
    server: Server;
    user: string;
    root: boolean;
    onclose: () => void;
  }

  let { server, user, root, onclose }: Props = $props();

  let keys = $state.raw<LoginKey[]>();
  let next = $state('');
  let failure = $state<IpcError>();
  let asking = $state.raw<Question>();
  let busy = $state(false);

  async function work(request?: { do: 'add_key' | 'remove_key'; key: string }) {
    busy = true;
    failure = undefined;
    try {
      if (request) await serverCall(server.id, 'users', { ...request, user, root });
      if (request?.do === 'add_key') next = '';
      keys = await serverCall<LoginKey[]>(server.id, 'users', { do: 'keys', user, root });
    } catch (thrown) {
      failure = toIpcError(thrown);
    } finally {
      busy = false;
    }
  }
  $effect(() => {
    void untrack(() => work());
  });

  const askToRemove = (key: LoginKey) =>
    (asking = {
      title: `Remove a login key of ${user} on ${server.name}?`,
      message: `${key.comment || key.line.slice(-40)}\n\nWhoever has this key can no longer log in as ${user}. If it is the key VYRON uses, VYRON is shut out as well.`,
      confirmLabel: 'Remove the key',
      destructive: true,
      name: user,
      run: () => void work({ do: 'remove_key', key: key.line }),
    });
</script>

<Dialog open title="Login keys of {user} on {server.name}" {onclose} width="lg">
  {#if root}<p class="note">Reads and changes them with sudo.</p>{/if}
  {#if keys}
    <ul>
      {#each keys as key (key.line)}
        <li>
          <div>
            <strong>{key.comment || 'Without a name'}</strong>
            <span>
              {key.kind} …{key.line
                .split(' ')
                .find((word) => word.startsWith('AAAA'))
                ?.slice(-12)}
            </span>
            {#if key.options}<span>Only for: {key.options}</span>{/if}
          </div>
          <Button
            disabled={server.read_only || busy}
            aria-label="Remove {key.comment || key.kind}"
            onclick={() => askToRemove(key)}
          >
            Remove
          </Button>
        </li>
      {:else}
        <li>No key can log in as {user}.</li>
      {/each}
    </ul>
  {:else if !failure}
    <Skeleton rows={3} label="Reading the keys" />
  {/if}
  <TextArea
    label="Add a public key"
    mono
    rows={3}
    placeholder="ssh-ed25519 AAAA… name"
    bind:value={next}
  />
  {#if failure}
    <p class="failure" role="alert">{failure.message} {failure.hint ?? ''}</p>
  {/if}
  {#snippet footer()}
    <Button onclick={onclose}>Close</Button>
    <Button
      variant="primary"
      loading={busy}
      disabled={!next.trim() || server.read_only}
      onclick={() => work({ do: 'add_key', key: next })}
    >
      Add the key
    </Button>
  {/snippet}
</Dialog>
<AskDialog {server} question={asking} onclose={() => (asking = undefined)} />

<style>
  ul {
    margin: 0 0 var(--s-4);
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    padding: var(--s-2) 0;
    border-bottom: var(--border);
  }
  li div {
    display: grid;
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  li span,
  .note {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .failure {
    color: var(--danger);
  }
</style>
