# Keyboard and accessibility

- `?` shows all keys. While you type, it is a question mark.
- `Ctrl+K` (macOS: `Cmd+K`) finds servers, views, projects and their commands, snippets and bookmarks. On an open server you can
  also type a path (`/etc/nginx`) to go there or edit the file, or part of a name to search for files.
- `Tab` moves between controls; the focused one has a blue ring. Lists, trees, tables and tabs are one stop: move inside with
  the arrow keys. `Shift+F10` opens the menu of the selected line. `Esc` closes dialogs and menus.
- VYRON follows the setting "reduce motion" of your system.
- In narrow windows the folder tree is a drawer: the button **Folders** opens it.

## First steps

A bar shows three steps until they are done or skipped. To see it again: `Ctrl+K`, then "first steps".

## How it is checked

- `app/e2e/polish.spec.ts` checks every view with axe against the rules of WCAG 2.2 A and AA that a program can check. Terminals are
  left out: they draw their text themselves.
- `pnpm contrast` checks the colours.
- Not checked: screen readers.
