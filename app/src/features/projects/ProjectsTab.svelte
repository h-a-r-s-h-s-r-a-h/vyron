<script lang="ts">
  import Plus from '@lucide/svelte/icons/plus';

  import { Button, EmptyState } from '$lib/design';
  import type { Probe, Server } from '$lib/ipc';
  import { layout } from '$lib/stores/layout.svelte';
  import { projects } from '$lib/stores/projects.svelte';

  import NameDialog from '../files/NameDialog.svelte';
  import ProjectCard from './ProjectCard.svelte';

  interface Props {
    server: Server;
    probe: Probe;
  }

  let { server, probe }: Props = $props();

  const list = $derived(projects.on(server.id));
  let choosing = $state(false);
</script>

{#if list.length}
  <div class="projects">
    <div class="bar">
      <p>{list.length === 1 ? '1 project' : `${list.length} projects`}</p>
      <Button onclick={() => (choosing = true)}><Plus size={14} /> Add project</Button>
    </div>
    {#each list as project (project.id)}
      <ProjectCard {project} readOnly={server.read_only} />
    {/each}
  </div>
{:else}
  <EmptyState
    message="No projects on {server.name} yet."
    detail="A project gives a folder its own buttons: deploy, restart, logs. VYRON looks at the folder and proposes them."
  >
    {#snippet action()}
      <Button variant="primary" onclick={() => (choosing = true)}>Add project</Button>
      <Button onclick={() => layout.selectTab(server.id, 'files')}>Choose in Files</Button>
    {/snippet}
  </EmptyState>
{/if}

{#if choosing}
  <NameDialog
    title="Which folder is the project?"
    label="Folder"
    value={server.start_folder || probe.home}
    confirmLabel="Continue"
    onsubmit={(folder) => projects.look(server.id, folder.trim())}
    onclose={() => (choosing = false)}
  />
{/if}

<style>
  .projects {
    display: grid;
    align-content: start;
    gap: var(--s-4);
    height: 100%;
    padding: var(--s-5);
    overflow-y: auto;
  }
  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    color: var(--text-1);
  }
</style>
