<script lang="ts">
  import { Button, Dialog, TextField, toasts } from '$lib/design';
  import type { GitRemote } from '$lib/ipc';
  import { joinPath } from '$lib/paths';
  import { files } from '$lib/stores/files.svelte';
  import { projects } from '$lib/stores/projects.svelte';
  import { git } from '$lib/stores/git.svelte';

  interface Props {
    server: string;
    folder: string;
  }

  let { server, folder }: Props = $props();

  let url = $state('');
  let own = $state<string>();
  const address = $derived(url.trim());
  const name = $derived(
    own ??
      address
        .replace(/\/+$/, '')
        .replace(/\.git$/, '')
        .split(/[/:]/)
        .pop() ??
      '',
  );
  const close = () => (git.cloning = undefined);

  /** The core checks the address; here only the host is needed to offer the right accounts. */
  function remote(): GitRemote {
    const host =
      /^[a-z]+:\/\/(?:[^@/]*@)?([^/:]+)/i.exec(address) ?? /^(?:[^@/]+@)?([^/:]+):/.exec(address);
    return { url: address, host: host?.[1]?.toLowerCase() ?? null, has_password: false };
  }

  function submit() {
    // The properties are gone when the dialog is.
    const target = server;
    const path = joinPath(folder, name);
    git.ask({
      server,
      path: folder,
      name,
      title: 'Clone',
      remote: remote(),
      branch: null,
      request: { do: 'clone', url: address, name },
      done: () => {
        void files.pane(target).open(path);
        toasts.info(`Do you deploy ${name} from here?`, {
          action: { label: 'Create project', run: () => void projects.propose(target, path) },
          duration: 15_000,
        });
      },
    });
    close();
  }
</script>

<Dialog open title="Clone a repository to {folder}" onclose={close}>
  <form
    id="clone-form"
    onsubmit={(event) => {
      event.preventDefault();
      submit();
    }}
  >
    <TextField
      label="Address of the repository"
      hint="For example https://github.com/owner/name.git or git@github.com:owner/name.git"
      mono
      bind:value={url}
      autofocus
    />
    <TextField
      label="Name of the new folder"
      mono
      value={name}
      oninput={(event) => (own = event.currentTarget.value)}
    />
  </form>
  {#snippet footer()}
    <Button onclick={close}>Cancel</Button>
    <Button type="submit" form="clone-form" variant="primary" disabled={!address || !name}>
      Choose an account
    </Button>
  {/snippet}
</Dialog>

<style>
  form {
    display: grid;
    gap: var(--s-3);
  }
</style>
