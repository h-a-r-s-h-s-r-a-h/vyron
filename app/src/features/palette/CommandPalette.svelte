<script lang="ts">
  import Search from '@lucide/svelte/icons/search';

  import { Kbd } from '$lib/design';
  import { commands, type Command } from '$lib/stores/commands.svelte';
  import { ui } from '$lib/stores/ui.svelte';

  import { commandsFor } from '../shell/shell-commands';

  let dialog = $state<HTMLDialogElement>();
  let input = $state<HTMLInputElement>();
  let query = $state('');
  let index = $state(0);

  // The palette's own command is not offered inside the palette.
  const results = $derived([
    ...commands.search(query).filter((command) => command.id !== 'palette.open'),
    ...commandsFor(query),
  ]);
  const listId = $props.id();
  const optionId = (position: number) => `${listId}-option-${position}`;

  $effect(() => {
    if (!dialog) return;
    if (ui.paletteOpen && !dialog.open) {
      query = '';
      index = 0;
      dialog.showModal();
      input?.focus();
    }
    if (!ui.paletteOpen && dialog.open) dialog.close();
  });

  // Keep the highlighted row inside the list when the results change.
  $effect(() => {
    if (index >= results.length) index = Math.max(0, results.length - 1);
  });

  function close() {
    ui.paletteOpen = false;
  }

  function run(command: Command | undefined) {
    if (!command) return;
    close();
    command.run();
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === 'ArrowDown') index = results.length ? (index + 1) % results.length : 0;
    else if (event.key === 'ArrowUp')
      index = results.length ? (index - 1 + results.length) % results.length : 0;
    else if (event.key === 'Enter') run(results[index]);
    else return;
    event.preventDefault();
    document.getElementById(optionId(index))?.scrollIntoView({ block: 'nearest' });
  }
</script>

<dialog
  bind:this={dialog}
  aria-label="Command palette"
  oncancel={(event) => {
    event.preventDefault();
    close();
  }}
  onclick={(event) => event.target === dialog && close()}
>
  {#if ui.paletteOpen}
    <div class="field">
      <Search size={16} aria-hidden="true" />
      <input
        bind:this={input}
        bind:value={query}
        type="text"
        role="combobox"
        aria-label="Search or run a command"
        aria-expanded="true"
        aria-controls={listId}
        aria-activedescendant={results.length ? optionId(index) : undefined}
        aria-autocomplete="list"
        placeholder="Search or run a command"
        autocomplete="off"
        spellcheck="false"
        oninput={() => (index = 0)}
        onkeydown={onKeydown}
      />
      <Kbd shortcut="escape" />
    </div>
    <ul id={listId} role="listbox" aria-label="Commands">
      {#each results as command, position (command.id)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li
          id={optionId(position)}
          role="option"
          aria-selected={position === index}
          class={{ current: position === index }}
          onclick={() => run(command)}
          onpointermove={() => (index = position)}
        >
          <span class="group">{command.group}</span>
          <span class="title">{command.title}</span>
          {#if command.shortcut}<Kbd shortcut={command.shortcut} />{/if}
        </li>
      {:else}
        <li class="none" role="presentation">Nothing matches “{query}”.</li>
      {/each}
    </ul>
  {/if}
</dialog>

<style>
  dialog {
    top: 12vh;
    width: min(560px, calc(100vw - var(--s-8)));
    max-height: min(420px, 70vh);
    margin: 0 auto;
    padding: 0;
    border: 1px solid var(--line-strong);
    border-radius: var(--r-2);
    background: var(--bg-1);
    box-shadow: var(--shadow-2);
    color: var(--text-0);
    overflow: hidden;
  }
  dialog[open] {
    display: flex;
    flex-direction: column;
    animation: drop var(--dur-2) var(--ease);
  }
  dialog::backdrop {
    background: var(--scrim);
  }
  .field {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    height: 44px;
    flex: none;
    padding: 0 var(--s-3) 0 var(--s-4);
    border-bottom: var(--border);
    color: var(--text-2);
  }
  input {
    flex: 1;
    min-width: 0;
    height: 100%;
    border: 0;
    background: transparent;
    color: var(--text-0);
    font-size: var(--fs-14);
    user-select: text;
    cursor: text;
  }
  input::placeholder {
    color: var(--text-2);
  }
  input:focus-visible {
    outline: none;
  }
  ul {
    min-height: 0;
    margin: 0;
    padding: var(--s-2);
    overflow-y: auto;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    gap: var(--s-3);
    min-height: var(--hit);
    padding: 0 var(--s-3);
    border-radius: var(--r-1);
  }
  li.current {
    background: var(--bg-3);
  }
  .group {
    width: 64px;
    flex: none;
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .none {
    color: var(--text-1);
  }
  @keyframes drop {
    from {
      opacity: 0;
      transform: translateY(-6px);
    }
  }
</style>
