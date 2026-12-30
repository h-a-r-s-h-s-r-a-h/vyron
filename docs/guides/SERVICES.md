# Services and logs

## See what runs

1. Open the server and choose **Services**.
2. The buttons at the top show what the server has: **Services** (systemd, OpenRC or init scripts), **Timers**,
   **Supervisor** and **PM2**. What is not installed is not shown.
3. Filter by words, or show only **Running**, **Failed** or **Stopped**.

"Starts with server" says *Yes*, *No*, or *By others*: such a service has no switch of its own, because another one starts it.

## Start, stop, restart

1. Click a service; hold Ctrl or Shift for several.
2. Press **Start**, **Stop** or **Restart**. **More**, or a right click, has the rest: reload, start with the server, forget
   failures, read unit files again.

Changing a service of the system uses sudo; the line at the top right says so. Stopping and restarting ask first. Stopping the
SSH server asks for the name of the server, because nobody could log in after it.

## Look at one service

Double-click it. You see what the manager says about it, its unit file and every file that adds to it. **Open in the editor**
changes one of them; afterwards choose **More → Read unit files again** and restart the service.

## Timers

**Timers** lists when each one runs next and ran last. **Run now** starts its service once. **Switch off** stops the timer until
the next start of the server; to keep it off, disable it with `systemctl disable` in the terminal.

## Supervisor and PM2

- Supervisor usually belongs to root. Press **Use sudo** when VYRON says the user may not ask it.
- After you changed its files, choose **More → Apply changed configuration**.
- PM2 shows the programs of your user. **Show those of root** switches to the list of root.
- **More → Save the list for the next start** is `pm2 save`. It helps only if `pm2 startup` was set up once.
- **Remove from PM2** takes a program off the list. Its files stay.

## Follow a log

| You want | Do this |
|---|---|
| The log of a service | **Services** → click it → **Log** |
| The journal | **Logs** → enter a service or leave it empty → choose the level → **Follow the journal** |
| Kernel messages | **Logs → Kernel** |
| A log in the usual places | **Logs** → click it → **Follow** |
| Any file | **Logs → Any file** |
| The log of a project | the menu of the project → **Follow …** |

The log opens in the dock below. There you can pause it, filter it, mark words, wrap long lines and save the whole log as a file.
The window keeps the newest 5,000 lines; **Save** writes everything.

If the user may not read all of it, press **Read it with sudo**.

## Logs of a project

Edit the project and fill in **Log files**, separated by commas: relative to its folder, or full paths. A folder stands for the
newest file in it, which suits programs that write one file a day.

## Search older logs

Click a file and press **Search older ones too**. VYRON looks through the file and its older versions, also compressed ones
(`.gz`, `.xz`, `.bz2`, `.zst`), oldest first. Upper and lower case do not matter.

## Count the visits in an access log

Choose the log of a web server and press **Count visits**. You see which addresses ask the most, which pages, and which of them
fail. This is the quick way to find out who puts load on a server. A format VYRON does not know is refused.

## Empty a log

Click a file and press **Empty**. The file becomes empty but stays the same file, so the program that writes to it goes on.
Deleting it instead would free no space until that program restarts.
