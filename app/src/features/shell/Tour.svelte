<script lang="ts">
  import Check from '@lucide/svelte/icons/check';

  import { Button } from '$lib/design';
  import { layout } from '$lib/stores/layout.svelte';
  import { report, servers } from '$lib/stores/servers.svelte';
  import { preferences } from '$lib/stores/settings.svelte';

  // A step is done when the thing exists, however it came about.
  let looked = $state(false);
  $effect(() => {
    const server = layout.serverId;
    if (!server || layout.view !== 'server' || layout.tabOf(server) !== 'files') return;
    if (servers.status(server).state === 'connected') looked = true;
  });

  const target = $derived(
    (layout.serverId ? servers.get(layout.serverId) : undefined) ??
      servers.connected[0] ??
      servers.list[0],
  );
  const steps = $derived([
    {
      title: 'Add a server',
      text: 'Its address and how you log in. VYRON shows its host key before it connects.',
      action: 'Add server',
      done: servers.list.length > 0,
      run: () => servers.add(),
    },
    {
      title: 'Open a folder',
      text: 'Connect, then look around under Files. A double click opens a file in the editor.',
      action: 'Go to Files',
      done: looked || servers.projects.length > 0,
      run: () => target && layout.openServer(target.id, 'files'),
    },
    {
      title: 'Create a project',
      text: 'A folder with its commands: pull, build and restart become one button.',
      action: 'Go to Projects',
      done: servers.projects.length > 0,
      run: () => target && layout.openServer(target.id, 'projects'),
    },
  ]);
  const step = $derived(steps.find((entry) => !entry.done));

  const end = () => void preferences.setTour(false).catch(report);
</script>

<section aria-label="First steps">
  <ol>
    {#each steps as entry, index (entry.title)}
      <li
        class={{ done: entry.done, current: entry === step }}
        aria-current={entry === step ? 'step' : undefined}
      >
        <span class="mark" aria-hidden="true">
          {#if entry.done}<Check size={12} />{:else}{index + 1}{/if}
        </span>
        {entry.title}
        {#if entry.done}<span class="visually-hidden">(done)</span>{/if}
      </li>
    {/each}
  </ol>
  <p>{step?.text ?? 'That is all. The search at the top finds everything else.'}</p>
  <div class="buttons">
    {#if step}
      <Button onclick={step.run}>{step.action}</Button>
      <Button variant="ghost" onclick={end}>Skip</Button>
    {:else}
      <Button onclick={end}>Finish</Button>
    {/if}
  </div>
</section>

<style>
  section {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2) var(--s-5);
    padding: var(--s-2) var(--s-4);
    border-top: var(--border);
    background: var(--bg-1);
  }
  ol {
    display: flex;
    gap: var(--s-4);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    gap: var(--s-2);
    color: var(--text-1);
  }
  .current {
    color: var(--text-0);
    font-weight: 500;
  }
  .mark {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border: 1px solid var(--line-strong);
    border-radius: var(--r-round);
    font-size: var(--fs-11);
  }
  .current .mark {
    border-color: var(--brand-violet);
  }
  .done .mark {
    color: var(--ok);
  }
  p {
    flex: 1 1 320px;
    color: var(--text-1);
  }
  .buttons {
    display: flex;
    gap: var(--s-2);
  }
</style>
