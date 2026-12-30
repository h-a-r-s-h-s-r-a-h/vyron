# Snippets: commands you run often

## Save one

1. Choose **Snippets** at the bottom left, then **New snippet**.
2. Enter a name and the command. Several lines are fine.
3. Choose whether it is for all servers or one, in which folder it runs, and whether it needs sudo.

| Write | And it becomes |
|---|---|
| `{{name}}` | what you type when it runs |
| `{{name=value}}` | the same, with `value` when you type nothing |
| `{{files}}` | the files you chose in **Files** |

Write no quotes around them. VYRON quotes each value, so a name with spaces, or with `;` in it, stays one word. Inside quotes it
could not do that, so such a snippet is refused.

Values are never written to the activity log. A field whose name contains "pass", "secret", "token" or "key" is typed behind
dots. A value stands in the command, though, and others on the server may see it in the list of programs while it runs.

## Values that differ between servers

Edit a server and fill in **Variables for snippets**, one `name=value` on each line. A snippet with `{{app}}` then finds the right
folder on each server. What you type when running it comes first.

## Run one

1. Press **Run** next to it, or **+ → Run a snippet** in a terminal.
2. Fill in the values and choose the servers.
3. On one server the output opens in the dock. On several, the results stand side by side under **Snippets**.

**Put into the terminal** types the finished command into the terminal of that server; you press Enter. **Copy command** copies it.

## Run one on files

In **Files**, choose one or more files, right-click, **Run a snippet on it**. Only snippets with `{{files}}` are offered.
