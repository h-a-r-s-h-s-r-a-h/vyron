<script lang="ts">
  import { Button, Dialog, Kbd } from '$lib/design';
  import { commands } from '$lib/stores/commands.svelte';
  import { ui } from '$lib/stores/ui.svelte';

  type Row = [keys: string, title: string];

  /** Keys that parts of the window handle themselves. */
  const PARTS: { title: string; rows: Row[] }[] = [
    {
      title: 'Files',
      rows: [
        ['enter', 'Open'],
        ['Backspace', 'Folder above'],
        ['F2', 'Rename'],
        ['delete', 'Move to the trash'],
        ['shift+delete', 'Delete for good'],
        ['mod+c', 'Copy'],
        ['mod+x', 'Cut'],
        ['mod+v', 'Paste'],
        ['mod+a', 'Select all'],
        ['mod+f', 'Search here'],
        ['mod+l', 'Type a path'],
        ['F5', 'Read again'],
        ['shift+F10', 'Menu'],
      ],
    },
    {
      title: 'Editor',
      rows: [
        ['mod+s', 'Save'],
        ['mod+f', 'Find and replace'],
        ['mod+z', 'Undo'],
        ['mod+w', 'Close the file'],
      ],
    },
    {
      title: 'Terminal',
      rows: [
        ['mod+shift+t', 'New terminal'],
        ['mod+shift+c', 'Copy'],
        ['mod+shift+v', 'Paste'],
        ['mod+shift+f', 'Search'],
        ['mod+shift+d', 'Split side by side'],
        ['mod+shift+e', 'Split stacked'],
        ['mod+shift+w', 'Close'],
        ['ctrl+tab', 'Next terminal'],
        ['mod+=', 'Larger text'],
        ['mod+-', 'Smaller text'],
        ['mod+0', 'Normal text size'],
      ],
    },
  ];

  const everywhere = $derived(
    commands.all
      .filter((command) => command.shortcut)
      .map((command): Row => [command.shortcut ?? '', command.title]),
  );
  const close = () => (ui.shortcutsOpen = false);
</script>

<Dialog open={ui.shortcutsOpen} title="Keyboard shortcuts" onclose={close} width="xl">
  <div class="parts">
    {#each [{ title: 'Everywhere', rows: everywhere }, ...PARTS] as part (part.title)}
      <section aria-label={part.title}>
        <h3>{part.title}</h3>
        <dl>
          {#each part.rows as [keys, title] (title)}
            <div>
              <dt>{title}</dt>
              <dd><Kbd shortcut={keys} /></dd>
            </div>
          {/each}
        </dl>
      </section>
    {/each}
  </div>
  {#snippet footer()}<Button onclick={close}>Close</Button>{/snippet}
</Dialog>

<style>
  .parts {
    column-gap: var(--s-6);
    columns: 260px;
  }
  section {
    margin-bottom: var(--s-5);
    break-inside: avoid;
  }
  h3 {
    margin-bottom: var(--s-1);
    font-size: var(--fs-13);
  }
  dl {
    margin: 0;
  }
  dl div {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--s-3);
    min-height: 28px;
  }
  dt {
    color: var(--text-1);
  }
  dd {
    margin: 0;
  }
</style>
