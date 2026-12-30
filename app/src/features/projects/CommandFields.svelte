<script lang="ts">
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import ChevronUp from '@lucide/svelte/icons/chevron-up';
  import Trash from '@lucide/svelte/icons/trash-2';

  import { Button, Checkbox, IconButton, Select, TextArea, TextField } from '$lib/design';
  import type { ProjectCommand } from '$lib/ipc';

  import { ICONS, iconOf } from './icons';

  interface Props {
    command: ProjectCommand;
    restarts: boolean;
    first: boolean;
    last: boolean;
    open: boolean;
    ontoggle: () => void;
    onrestart: () => void;
    onmove: (by: number) => void;
    onremove: () => void;
  }

  let {
    command = $bindable(),
    restarts,
    first,
    last,
    open,
    ontoggle,
    onrestart,
    onmove,
    onremove,
  }: Props = $props();

  const COLORS = ['', 'violet', 'indigo', 'blue', 'sky'];
  const Icon = $derived(iconOf(command.icon));
  let minutes = $state(command.timeout_seconds ? String(command.timeout_seconds / 60) : '');
</script>

<li class={{ open }}>
  <div class="row">
    <button type="button" class="summary" aria-expanded={open} onclick={ontoggle}>
      <Icon size={14} />
      <span class="name">{command.name || 'New command'}</span>
      <code>{command.script.split('\n')[0]}</code>
      {#if restarts}<span class="mark">restarts the project</span>{/if}
    </button>
    <IconButton label="Move {command.name} up" disabled={first} onclick={() => onmove(-1)}>
      <ChevronUp size={14} />
    </IconButton>
    <IconButton label="Move {command.name} down" disabled={last} onclick={() => onmove(1)}>
      <ChevronDown size={14} />
    </IconButton>
    <IconButton label="Remove {command.name}" onclick={onremove}><Trash size={14} /></IconButton>
  </div>
  {#if open}
    <div class="fields">
      <TextField label="Command name" bind:value={command.name} />
      <Select
        label="Icon"
        bind:value={command.icon}
        options={Object.entries(ICONS).map(([value, { label }]) => ({ value, label }))}
      />
      <Select
        label="Colour"
        bind:value={command.color}
        options={COLORS.map((color) => ({ value: color, label: color || 'None' }))}
      />
      <div class="whole">
        <TextArea
          label="What it runs"
          mono
          rows={3}
          bind:value={command.script}
          hint="Runs in a terminal with your login shell, so tools of nvm or pyenv are found. With several lines, the last one decides whether it worked."
        />
      </div>
      <TextField
        label="Another folder"
        mono
        bind:value={command.folder}
        placeholder="the folder of the project"
      />
      <TextField
        label="Stop after (minutes)"
        inputmode="decimal"
        bind:value={minutes}
        placeholder="never"
        oninput={() => (command.timeout_seconds = Math.round((Number(minutes) || 0) * 60))}
      />
      <div class="whole checks">
        <Checkbox label="Ask before running" bind:checked={command.confirm} />
        <Checkbox label="Pull first" bind:checked={command.pull_first} />
        <Checkbox label="Runs until stopped (a log)" bind:checked={command.follow} />
        {#if !restarts && !command.follow}
          <Button onclick={onrestart}>Use as the restart command</Button>
        {/if}
      </div>
    </div>
  {/if}
</li>

<style>
  li {
    border-bottom: var(--border);
  }
  .row {
    display: flex;
    align-items: center;
    gap: var(--s-1);
  }
  .summary {
    display: flex;
    flex: 1;
    align-items: center;
    gap: var(--s-2);
    min-width: 0;
    min-height: 36px;
    padding: 0 var(--s-2);
    border: 0;
    border-radius: var(--r-1);
    background: none;
    color: var(--text-0);
    text-align: left;
  }
  .summary:hover {
    background: var(--bg-3);
  }
  .name {
    flex: none;
    max-width: 40%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  code {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--text-2);
    font-size: var(--fs-12);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .mark {
    flex: none;
    color: var(--accent-text);
    font-size: var(--fs-12);
  }
  .fields {
    display: grid;
    grid-template-columns: 2fr 1fr 1fr;
    gap: var(--s-3);
    padding: var(--s-2) var(--s-2) var(--s-4);
  }
  .whole {
    grid-column: 1 / -1;
  }
  .checks {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s-2) var(--s-5);
  }
</style>
