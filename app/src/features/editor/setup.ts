// The editor itself. This file and everything it imports is loaded with the first document.
import { defaultKeymap, history, historyKeymap, indentWithTab } from '@codemirror/commands';
import {
  bracketMatching,
  foldGutter,
  foldKeymap,
  HighlightStyle,
  indentOnInput,
  indentUnit,
  syntaxHighlighting,
} from '@codemirror/language';
import { MergeView } from '@codemirror/merge';
import { highlightSelectionMatches, search, searchKeymap } from '@codemirror/search';
import { Compartment, EditorState, type Extension, RangeSetBuilder } from '@codemirror/state';
import {
  Decoration,
  type DecorationSet,
  drawSelection,
  EditorView,
  highlightActiveLine,
  highlightActiveLineGutter,
  highlightSpecialChars,
  keymap,
  lineNumbers,
  ViewPlugin,
  type ViewUpdate,
} from '@codemirror/view';
import { tags } from '@lezer/highlight';

const colors = HighlightStyle.define([
  { tag: [tags.keyword, tags.operatorKeyword, tags.modifier], color: 'var(--ansi-magenta)' },
  { tag: [tags.string, tags.special(tags.string), tags.regexp], color: 'var(--ansi-green)' },
  { tag: [tags.number, tags.bool, tags.null, tags.atom], color: 'var(--ansi-yellow)' },
  { tag: [tags.comment, tags.meta], color: 'var(--text-2)', fontStyle: 'italic' },
  { tag: [tags.function(tags.variableName), tags.labelName], color: 'var(--ansi-bright-blue)' },
  { tag: [tags.typeName, tags.className, tags.namespace], color: 'var(--ansi-cyan)' },
  {
    tag: [tags.propertyName, tags.attributeName, tags.definition(tags.variableName)],
    color: 'var(--ansi-bright-cyan)',
  },
  { tag: tags.tagName, color: 'var(--ansi-bright-magenta)' },
  { tag: tags.heading, color: 'var(--text-0)', fontWeight: '600' },
  { tag: [tags.link, tags.url], color: 'var(--info)', textDecoration: 'underline' },
  { tag: tags.invalid, color: 'var(--danger)' },
]);

const theme = EditorView.theme(
  {
    '&': { height: '100%', color: 'var(--text-0)', backgroundColor: 'var(--bg-0)' },
    '.cm-scroller': { fontFamily: 'var(--font-mono)', lineHeight: '1.5' },
    '.cm-content': { caretColor: 'var(--focus)' },
    '.cm-cursor': { borderLeftColor: 'var(--focus)' },
    '&.cm-focused': { outline: 'none' },
    '&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground':
      { background: 'var(--accent-soft)' },
    '.cm-gutters': { color: 'var(--text-2)', backgroundColor: 'var(--bg-0)', border: 'none' },
    '.cm-activeLine, .cm-activeLineGutter': { backgroundColor: 'var(--bg-1)' },
    '.cm-selectionMatch': { backgroundColor: 'var(--bg-3)' },
    '.cm-searchMatch': { backgroundColor: 'var(--warn-soft)' },
    '.cm-searchMatch-selected': { outline: '1px solid var(--warn)' },
    '.cm-matchingBracket': {
      backgroundColor: 'var(--bg-3)',
      outline: '1px solid var(--line-strong)',
    },
    '.cm-panels': {
      color: 'var(--text-0)',
      backgroundColor: 'var(--bg-1)',
      borderColor: 'var(--line)',
    },
    '.cm-panels input, .cm-panels button': {
      minHeight: '26px',
      color: 'var(--text-0)',
      background: 'var(--bg-2)',
      border: '1px solid var(--line-strong)',
      borderRadius: '6px',
    },
    '.cm-foldPlaceholder': { color: 'var(--text-1)', background: 'var(--bg-3)', border: 'none' },
    // Dots instead of letters, for sharing the screen. The text itself stays as it is.
    '.masked': { '-webkit-text-security': 'disc', color: 'var(--text-2)' },
    '.cm-changedLine': { backgroundColor: 'var(--accent-soft)' },
    '.cm-deletedChunk': { backgroundColor: 'var(--danger-soft)' },
  },
  { dark: true },
);

const masked = Decoration.mark({ class: 'masked' });

/** Hides what follows `=` or `:` in every visible line. */
const mask = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;
    constructor(view: EditorView) {
      this.decorations = this.build(view);
    }
    update(update: ViewUpdate) {
      if (update.docChanged || update.viewportChanged) this.decorations = this.build(update.view);
    }
    build(view: EditorView) {
      const builder = new RangeSetBuilder<Decoration>();
      for (const { from, to } of view.visibleRanges) {
        for (let at = from; at <= to;) {
          const line = view.state.doc.lineAt(at);
          const start = /^[^#=:]*[=:]\s*/.exec(line.text)?.[0].length;
          if (start !== undefined && start < line.length)
            builder.add(line.from + start, line.to, masked);
          at = line.to + 1;
        }
      }
      return builder.finish();
    }
  },
  { decorations: (plugin) => plugin.decorations },
);

/** Tabs, or how many spaces: whatever the file uses already. */
export function detectIndent(text: string): string {
  const starts = text.slice(0, 50_000).match(/^(\t| {2,8})(?=\S)/gm) ?? [];
  if (starts.length === 0) return '  ';
  if (starts.filter((start) => start.includes('\t')).length * 2 > starts.length) return '\t';
  return ' '.repeat(Math.min(...starts.map((start) => start.length).filter(Boolean)));
}

/** All lines end the Windows way. In mixed files each `\r` stays visible where it is. */
export const usesCrlf = (text: string) => /\r\n/.test(text) && !/(^|[^\r])\n/.test(text);

export interface Choices {
  text: string;
  readOnly: boolean;
  wrap: boolean;
  fontSize: number;
  mask: boolean;
  language: (() => Promise<Extension>) | undefined;
  onChange: () => void;
  onSave: () => void;
}

const parts = {
  language: new Compartment(),
  wrap: new Compartment(),
  mask: new Compartment(),
  font: new Compartment(),
};

const wrapping = (on: boolean) => (on ? EditorView.lineWrapping : []);
const font = (size: number) => EditorView.theme({ '.cm-scroller': { fontSize: `${size}px` } });

function createState(choices: Choices): EditorState {
  return EditorState.create({
    doc: choices.text,
    extensions: [
      EditorState.lineSeparator.of(usesCrlf(choices.text) ? '\r\n' : '\n'),
      EditorState.readOnly.of(choices.readOnly),
      EditorState.allowMultipleSelections.of(true),
      lineNumbers(),
      foldGutter(),
      highlightActiveLine(),
      highlightActiveLineGutter(),
      highlightSpecialChars(),
      history(),
      drawSelection(),
      indentOnInput(),
      indentUnit.of(detectIndent(choices.text)),
      bracketMatching(),
      highlightSelectionMatches(),
      search({ top: true }),
      syntaxHighlighting(colors),
      theme,
      parts.language.of([]),
      parts.wrap.of(wrapping(choices.wrap)),
      parts.mask.of(choices.mask ? mask : []),
      parts.font.of(font(choices.fontSize)),
      keymap.of([
        { key: 'Mod-s', run: () => (choices.onSave(), true), preventDefault: true },
        ...searchKeymap,
        ...defaultKeymap,
        ...historyKeymap,
        ...foldKeymap,
        indentWithTab,
      ]),
      EditorView.updateListener.of((update) => {
        if (update.docChanged) choices.onChange();
      }),
    ],
  });
}

/** Shows a document; continues with `state` when it was on screen before. */
export function createEditor(
  parent: HTMLElement,
  choices: Choices,
  state?: EditorState,
): EditorView {
  const view = new EditorView({ parent, state: state ?? createState(choices) });
  if (!state && choices.language)
    void choices
      .language()
      .then((language) => view.dispatch({ effects: parts.language.reconfigure(language) }));
  return view;
}

/** The text with the line endings of the file. */
export const textOf = (state: EditorState) => state.sliceDoc();

export function configure(
  view: EditorView,
  choices: { wrap: boolean; mask: boolean; fontSize: number },
): void {
  view.dispatch({
    effects: [
      parts.wrap.reconfigure(wrapping(choices.wrap)),
      parts.mask.reconfigure(choices.mask ? mask : []),
      parts.font.reconfigure(font(choices.fontSize)),
    ],
  });
}

export function showLine(view: EditorView, number: number): void {
  const line = view.state.doc.line(Math.min(Math.max(1, number), view.state.doc.lines));
  view.dispatch({
    selection: { anchor: line.from },
    effects: EditorView.scrollIntoView(line.from, { y: 'center' }),
  });
  view.focus();
}

/** Two texts side by side with their differences. */
export function createComparison(
  parent: HTMLElement,
  a: string,
  b: string,
  hideValues: boolean,
): MergeView {
  const extensions = [
    EditorState.readOnly.of(true),
    lineNumbers(),
    syntaxHighlighting(colors),
    theme,
    EditorView.lineWrapping,
    hideValues ? mask : [],
  ];
  return new MergeView({
    parent,
    a: { doc: a, extensions },
    b: { doc: b, extensions },
    collapseUnchanged: { margin: 3 },
  });
}
