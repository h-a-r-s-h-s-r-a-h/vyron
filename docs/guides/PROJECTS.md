# Projects and deploys

A project gives a folder on a server its own buttons: deploy, restart, logs, and whatever else you need.

## Create one

1. In **Files**, right-click the folder and choose **Create a project from this folder**.
   Or open the tab **Projects** and press **Add project**.
2. VYRON looks at the folder and proposes commands. If it found several possibilities, choose one at the top.
3. Look through the commands. Click one to change it.
4. **Add project**.

VYRON recognises Docker Compose, Laravel, WordPress, Rails, Django, Python, Node (also with PM2), systemd services and
sites behind nginx. [STACKS.md](../STACKS.md) lists what it proposes and why.

## Commands

- They run in a terminal with your login shell, so tools of `nvm`, `pyenv` or `rbenv` are found.
- The output appears in the dock. You can type into it, for example when `sudo` asks for a password.
- With several lines, the last line decides whether the command worked. Start with `set -e` to stop at the first failure.
- **Runs until stopped (a log)** is for commands that never end. They do not block a deploy.
- One command is the restart command. VYRON offers it after you save an env file.

Every button is also in the command palette (`Ctrl+K`): type the name of the project.

## Deploy

**Deploy** runs the steps from top to bottom and stops at the first failure. Change them in **Edit project**.

- **May fail:** the deploy goes on when this step fails.
- **Health check:** the server itself opens a web address. Enter the expected status, a text that must be in the answer,
  how long to wait first and how often to try.
- **Branch:** when another branch is checked out, the deploy stops before it pulls.
- **Don't ask for the account:** pulls with the account of the project at once.

Only one command or deploy of a project runs at a time. **Cancel** presses Ctrl-C on the server, waits five seconds, then
closes the terminal.

## Go back

1. Menu of the project → **Roll back**. For an older version: **History**, choose a run, **Go back to this version**.
2. Type the name of the project.

The folder returns to that commit and the steps after the pull run again. Changes that are not committed are lost. **The
database is not changed back**; if a migration has to be undone, do that first. The next deploy brings the newest version
again.

## History

**History** shows who ran what, when, from which commit to which, and the output of each step. It is on this computer,
encrypted, with known passwords and tokens removed. **Settings → Saved output** says how many runs keep their output.

## The env file

**Edit .env** opens it. After saving, press **Restart now**. The card says when `.env` lacks a name that `.env.example`
has.
