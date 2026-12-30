<script lang="ts">
  // Everything about servers that can appear over any view.
  import { servers } from '$lib/stores/servers.svelte';

  import HostKeyDialog from './HostKeyDialog.svelte';
  import ImportDialog from './ImportDialog.svelte';
  import LoginsDialog from './LoginsDialog.svelte';
  import QuestionDialog from './QuestionDialog.svelte';
  import ServerDialog from './ServerDialog.svelte';

  const question = $derived(servers.questions[0]);
  const keyProblem = $derived(
    servers.list.find(
      (server) => servers.status(server.id).host_key && !servers.dismissedKeys[server.id],
    ),
  );
  const hostKey = $derived(keyProblem && servers.status(keyProblem.id).host_key);
</script>

{#if servers.editing}<ServerDialog draft={servers.editing} />{/if}
{#if servers.importing}<ImportDialog />{/if}
{#if servers.managingLogins}<LoginsDialog />{/if}
{#if question}
  {#key question.id}<QuestionDialog {question} />{/key}
{:else if keyProblem && hostKey}
  <HostKeyDialog server={keyProblem} {hostKey} />
{/if}
