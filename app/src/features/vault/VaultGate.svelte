<script lang="ts">
  import type { Snippet } from 'svelte';

  import logoUrl from '$brand/vyron-logo-small.png';
  import { Button, ErrorState, Toaster } from '$lib/design';
  import { toIpcError } from '$lib/ipc';
  import { session } from '$lib/stores/session.svelte';

  import PasswordForm from './PasswordForm.svelte';

  interface Props {
    /** The app itself, shown only while the vault is open. */
    children: Snippet;
  }

  let { children }: Props = $props();

  let choosePassword = $state(false);
  let noKeychain = $state(false);
  let error = $state('');
  let busy = $state(false);

  $effect(() => {
    void session.start();
    return session.watch();
  });

  async function createWithoutPassword() {
    busy = true;
    error = '';
    try {
      await session.create();
    } catch (thrown) {
      const failure = toIpcError(thrown);
      if (failure.code === 'keychain_unavailable') choosePassword = noKeychain = true;
      else error = failure.message;
    } finally {
      busy = false;
    }
  }
</script>

<svelte:window onpointermove={() => session.input()} onkeydown={() => session.input()} />

{#if session.status === 'open'}
  {@render children()}
{:else}
  <main class="gate">
    <div class="box">
      <img src={logoUrl} alt="VYRON" width="336" height="224" draggable="false" />
      {#if session.failure}
        <ErrorState
          message={session.failure.message}
          hint={session.failure.hint}
          detail={session.failure.detail}
        >
          {#snippet action()}<Button onclick={() => session.start()}>Try again</Button>{/snippet}
        </ErrorState>
      {:else if session.status === 'locked'}
        <h1 class="visually-hidden">VYRON is locked</h1>
        <PasswordForm
          submitLabel="Unlock"
          askCurrent
          onsubmit={(password) => session.unlock(password)}
        />
      {:else if session.status === 'missing' && choosePassword}
        <h1>Choose a master password</h1>
        <p>
          {noKeychain
            ? 'This computer has no keychain that VYRON can use, so a master password has to protect your data.'
            : 'VYRON asks for it on every start.'}
        </p>
        <PasswordForm
          submitLabel="Create vault"
          askNew
          onsubmit={(_current, password) => session.create(password)}
          {...noKeychain ? {} : { oncancel: () => (choosePassword = false) }}
        />
      {:else if session.status === 'missing'}
        <h1>Set up your vault</h1>
        <p>
          Servers, keys and passwords are encrypted on this computer. The key can stay in the system
          keychain, or you can set a master password. You can change this later.
        </p>
        <div class="choices">
          <Button variant="brand" size="lg" loading={busy} onclick={createWithoutPassword}>
            Use the system keychain
          </Button>
          <Button size="lg" onclick={() => (choosePassword = true)}>Set a master password</Button>
        </div>
        {#if error}<p class="error" role="alert">{error}</p>{/if}
      {/if}
    </div>
  </main>
{/if}
<Toaster />

<style>
  .gate {
    display: grid;
    place-items: safe center;
    height: 100%;
    padding: var(--s-6);
    overflow: auto;
  }
  .box {
    display: grid;
    gap: var(--s-4);
    width: min(420px, 100%);
    text-align: center;
  }
  img {
    width: min(336px, 100%);
    height: auto;
    margin: 0 auto;
    mask-image: radial-gradient(ellipse 50% 50% at center, black 62%, transparent 100%);
  }
  h1 {
    font-size: var(--fs-20);
  }
  p {
    color: var(--text-1);
    font-size: var(--fs-14);
  }
  .choices {
    display: grid;
    gap: var(--s-2);
  }
  .error {
    color: var(--danger);
  }
</style>
