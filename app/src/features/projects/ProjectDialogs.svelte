<script lang="ts">
  import { ConfirmDialog } from '$lib/design';
  import { appCall } from '$lib/ipc';
  import { projects, shortCommit } from '$lib/stores/projects.svelte';
  import { report, servers } from '$lib/stores/servers.svelte';

  import HistoryDialog from './HistoryDialog.svelte';
  import ProjectDialog from './ProjectDialog.svelte';

  const where = (server: string) => servers.get(server)?.name ?? 'the server';

  async function remove(id: string) {
    projects.deleting = undefined;
    try {
      await appCall({ do: 'delete_project', id });
      await servers.load();
    } catch (thrown) {
      report(thrown);
    }
  }
</script>

{#if projects.editing}
  {#key projects.editing}<ProjectDialog proposals={projects.editing} />{/key}
{/if}
{#if projects.history}<HistoryDialog project={projects.history} />{/if}
{#if projects.confirming}
  {const { project, command } = $derived(projects.confirming)}
  <ConfirmDialog
    open
    title="Run {command.name} for {project.name} on {where(project.server)}?"
    message={command.script}
    confirmLabel="Run"
    onconfirm={() => {
      const chosen = projects.confirming;
      projects.confirming = undefined;
      if (chosen) projects.command(chosen.project, chosen.command, true);
    }}
    oncancel={() => (projects.confirming = undefined)}
  />
{/if}
{#if projects.rollingBack}
  {const { project, commit } = $derived(projects.rollingBack)}
  <ConfirmDialog
    open
    destructive
    title="Go back to {shortCommit(commit)} in {project.name} on {where(project.server)}?"
    message="The files return to this version, and the steps after the pull run again. Changes in the folder that are not committed are lost. Databases are not changed back."
    confirmLabel="Roll back"
    requireText={project.name}
    onconfirm={() => {
      const chosen = projects.rollingBack;
      projects.rollingBack = undefined;
      if (chosen) projects.rollBack(chosen.project, chosen.run);
    }}
    oncancel={() => (projects.rollingBack = undefined)}
  />
{/if}
{#if projects.deleting}
  {const project = $derived(projects.deleting)}
  <ConfirmDialog
    open
    destructive
    title="Remove the project {project.name}?"
    message="VYRON forgets its commands and its history. Nothing changes on {where(
      project.server,
    )}."
    confirmLabel="Remove"
    onconfirm={() => remove(project.id)}
    oncancel={() => (projects.deleting = undefined)}
  />
{/if}
