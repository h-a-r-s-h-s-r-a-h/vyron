<script lang="ts">
  import type { EditorView } from '@codemirror/view';
  import { untrack } from 'svelte';

  import { Skeleton } from '$lib/design';
  import type { OpenDocument } from '$lib/stores/documents.svelte';
  import { preferences } from '$lib/stores/settings.svelte';

  import { languageOf } from './languages';

  interface Props {
    document: OpenDocument;
    wrap: boolean;
    onsave: () => void;
  }

  let { document, wrap, onsave }: Props = $props();

  let host = $state<HTMLDivElement>();
  let view = $state.raw<EditorView>();
  let tools = $state.raw<typeof import('./setup')>();
  const fontSize = $derived(preferences.current?.editor_font_size ?? 13);

  $effect(() => {
    void import('./setup').then((loaded) => (tools = loaded));
  });

  /** Typing goes on in the file just opened, unless the keyboard is busy elsewhere. */
  function mayFocus(): boolean {
    const page = window.document;
    if (page.querySelector('dialog[open]')) return false;
    const at = page.activeElement;
    return !at?.closest('input, textarea, .xterm, [role="tab"]:focus-visible');
  }

  const loaded = $derived(document.saved !== undefined);

  // One editor per document and revision; the state survives while it is not on screen.
  // Saving changes `document.saved` and must not make a new one: typing goes on.
  $effect(() => {
    const { revision } = document;
    if (!host || !tools || !loaded) return;
    const parent = host;
    const { createEditor, textOf } = tools;
    const created = untrack(() => {
      const saved = document.saved ?? { text: '' };
      const { pending } = document;
      const editor = createEditor(
        parent,
        {
          text: pending ?? saved.text,
          readOnly: document.readOnly,
          wrap,
          fontSize,
          mask: document.maskValues,
          language: languageOf(document.path),
          onChange: () => {
            // Comparing lengths first keeps typing fast in large files.
            const before = document.saved?.text ?? '';
            const { doc } = editor.state;
            const differs = !editor.state.lineBreak.includes('\r') && doc.length !== before.length;
            document.dirty = differs || textOf(editor.state) !== before;
          },
          onSave: () => onsave(),
        },
        // A text that was replaced meanwhile must not come back.
        document.editor?.revision === revision ? document.editor.state : undefined,
      );
      if (pending !== undefined) {
        document.pending = undefined;
        document.dirty = pending !== saved.text;
      }
      return editor;
    });
    document.text = () => textOf(created.state);
    view = created;
    if (mayFocus()) created.focus();
    return () => {
      const last = created.state;
      document.editor = { revision, state: last };
      document.text = () => textOf(last);
      created.destroy();
    };
  });

  $effect(() => {
    if (view && tools) tools.configure(view, { wrap, fontSize, mask: document.maskValues });
  });

  $effect(() => {
    if (!view || !tools || document.line === undefined) return;
    tools.showLine(view, document.line);
    document.line = undefined;
  });
</script>

{#if !tools || !document.saved}<Skeleton rows={6} />{/if}
<div class="editor selectable" bind:this={host}></div>

<style>
  .editor {
    height: 100%;
    min-height: 0;
  }
</style>
