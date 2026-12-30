# Terminals

## Open one

- **Files:** right-click a folder, then **Open terminal here**.
- **Anywhere:** `Ctrl+K`, then type "terminal".
- **Dock:** the **+** button opens one on the server you look at. The arrow beside it lists other servers and the `tmux` and
  `screen` sessions you can join.

- **On this computer:** the arrow button, then **New terminal on this computer**. It needs no server.

**Go here in the terminal** (menu of a folder) moves the terminal you already have to that folder.

## Keys

On macOS use `Cmd` instead of `Ctrl`, except for `Ctrl+Tab`.

| Key | Action |
|---|---|
| `Ctrl+Shift+T`, `Ctrl+Shift+W` | new terminal, close |
| `Ctrl+Shift+D`, `Ctrl+Shift+E` | split side by side, stacked |
| `Ctrl+Shift+C`, `Ctrl+Shift+V` | copy, paste |
| `Ctrl+Shift+F` | search |
| `Ctrl+=`, `Ctrl+-`, `Ctrl+0` | larger, smaller, normal text |
| `Ctrl+Tab` | next terminal |
| `` Ctrl+` `` | show or hide the dock |

Every other key goes to the shell. `Ctrl` and a click opens a web address.

## Several terminals at once

Arrow button, then **Type into several terminals**. While it is on, those terminals have a yellow bar. Press **Stop** to end it.

## Pasting

Text with several lines is shown first, because each line can run as a command. You can change it before you paste. Switch
this off in **Settings**.

## When the connection breaks

The terminal says "Disconnected". Press `Enter`: VYRON connects again and opens the shell in the same folder. The program that
was running is gone. To keep programs running, edit the server, open **More options** and press **Use tmux if present**.

## Read-only servers

Terminals are switched off there, because VYRON cannot know what will be typed.
