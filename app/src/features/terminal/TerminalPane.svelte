<script lang="ts">
  import X from '@lucide/svelte/icons/x';

  import { panes } from '$lib/stores/terminal-layout';
  import type { TerminalSession } from '$lib/stores/terminal-session.svelte';
  import { type TerminalTab, terminals } from '$lib/stores/terminals.svelte';

  interface Props {
    tab: TerminalTab;
    session: TerminalSession;
    onmenu: (event: MouseEvent, session: TerminalSession) => void;
  }

  let { tab, session, onmenu }: Props = $props();

  let host = $state<HTMLDivElement>();
  $effect(() => (host ? session.show(host) : undefined));

  const alone = $derived(panes(tab.tree).length === 1);
  const typing = $derived(terminals.broadcasting && session.joined);

  function onpaste(event: ClipboardEvent) {
    event.preventDefault();
    event.stopPropagation();
    terminals.paste(session, event.clipboardData?.getData('text/plain') ?? '');
  }
</script>

<div
  class={['pane', { active: !alone && tab.active === session, typing }]}
  role="group"
  aria-label="Terminal {terminals.label(session)}"
  onfocusin={() => terminals.activate(tab, session)}
  onpastecapture={onpaste}
  oncontextmenu={(event) => onmenu(event, session)}
>
  {#if !alone || typing}
    <div class="head">
      <span>{terminals.label(session)}{typing ? ' (typing here too)' : ''}</span>
      <button type="button" aria-label="Close this pane" onclick={() => terminals.close(session)}>
        <X size={12} />
      </button>
    </div>
  {/if}
  <div bind:this={host} class="host"></div>
</div>

<style>
  .pane {
    display: flex;
    flex-direction: column;
    width: 100%;
    height: 100%;
    min-width: 0;
    min-height: 0;
    border-top: 2px solid transparent;
  }
  .active {
    border-top-color: var(--accent);
  }
  .typing {
    border-top-color: var(--warn);
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: 22px;
    padding-left: var(--s-2);
    background: var(--bg-1);
    color: var(--text-1);
    font-size: var(--fs-12);
    white-space: nowrap;
  }
  .head span {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .typing .head {
    background: var(--warn-soft);
    color: var(--warn);
  }
  .head button {
    width: 28px;
    height: 22px;
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
  }
  .host {
    flex: 1;
    min-height: 0;
    padding: var(--s-1) 0 0 var(--s-2);
    overflow: hidden;
  }
  .host :global(.terminal-screen) {
    width: 100%;
    height: 100%;
  }
</style>
