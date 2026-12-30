# Files, editor and transfers

## Find your way

- The tree on the left opens folders; the list shows the selected one.
- `Ctrl+L`, or a click on the empty part of the path bar, lets you type or paste a path.
- The bookmark button keeps folders you visit often, per server.
- "Permission denied"? Press **Retry with sudo**. Everything in that view then runs with `sudo` until you stop it.

| Key | Action |
|---|---|
| `Enter`, `Backspace` | open, folder above |
| `F2` | rename |
| `Ctrl+C`, `Ctrl+X`, `Ctrl+V` | copy, cut, paste |
| `Delete` | move to the trash |
| `Shift+Delete` | delete for good, after a question |
| `Ctrl+F` | search names or contents |
| `F5` | read again |

Everything else is in the menu of the right mouse button.

## The trash

Deleted files go to `~/.vyron-trash` on the server. **More → Trash** restores them. A file that exists again is never
overwritten; you are asked for another name. Files on another disk cannot go there, and VYRON says so before it deletes.

## Edit a file

1. Double-click it. It opens in a tab; a dot marks changes that are not saved.
2. `Ctrl+S` saves. Owner, rights and line endings stay as they were.
3. If somebody changed the file meanwhile, VYRON does not overwrite it. You compare, reload or overwrite.

**Earlier versions** keeps the last 20 versions you replaced, encrypted on this computer. For `.env` files, **Mask values**
shows dots while you share your screen. Files over 5 MB open read-only.

## Upload and download

- Upload: drop files or folders from your desktop onto a folder, or press **Upload**.
- Download: choose **Download**. Several files, or a folder, arrive as one `.tar.gz`.
- Progress is in the **Transfers** panel at the bottom, with **Cancel** and **Retry**.
- A file gets its final name only when it is complete.
- When a file is already there you choose: skip, keep both, replace, or replace if newer.

Folders named `node_modules`, `.git` and `vendor` are left out. Change that list, and switch on checksums, in **Settings**.
