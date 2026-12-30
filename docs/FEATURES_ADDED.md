# Features added beyond the brief

The build brief lists the minimum for v1. Research (`docs/RESEARCH.md`) found more that is worth having.
Every such addition is specified here **before** it is coded, in the same form as the brief's own features:
what to build, and an "Accept" check that proves it works.

- **99 additions** were chosen on 29 December 2026: 81 found by research and 18 the brief already expected.
- Additions never delay or weaken the brief's own features. When there is a conflict, the brief's feature comes first.
- An addition that cannot pass its "Accept" check is moved to the README roadmap with the reason. Its row stays here, with status `roadmap`.

## How an addition gets built (steps)

1. At the start of a milestone, do the short gap check for that area and append any new rows to `docs/RESEARCH.md`.
2. Fill in "What to build" and "Accept" for every row of that milestone below. Status becomes `specified`.
3. Write the failing test that expresses "Accept", then the code.
4. Add the exact remote commands to `docs/REMOTE_COMMANDS.md` and run them on both rig servers (Debian and Alpine).
5. Update the feature's rows in `docs/COMMAND_COVERAGE.md` ("Built" = yes).
6. Set the status here to `accepted` and record how it was verified in `docs/PROGRESS.md`.

## Status values

| Status | Meaning |
|---|---|
| `listed` | Chosen, not specified yet. Specified at the start of its milestone. |
| `specified` | "What to build" and "Accept" are written. Not coded yet. |
| `built` | Coded; "Accept" not yet demonstrated. |
| `accepted` | "Accept" demonstrated by a test or a recorded manual check. |
| `roadmap` | Did not qualify after all; moved to the README roadmap with the reason. |

IDs are `A<milestone>-<number>`. "Also in" names another milestone that builds part of the feature.


## Milestone 2: Servers and connections

### A2-01 Reusable identities (one saved login used by many servers)

- **Status:** `accepted`
- **What to build:** An **identity** is a saved login: label, username and one authentication method (password, private key with optional passphrase, or agent). A server either carries its own login or points at an identity. Editing an identity changes every server that uses it. Deleting one that is in use is refused and lists the servers.
- **Accept:** Two rig servers share one identity; replacing the identity's key makes both log in with the new key without editing either server; deleting the identity while in use fails with the list of servers; the vault migration test covers a vault with and without identities.

### A2-02 Read-only lock per server, enforced in the core

- **Status:** `accepted`
- **What to build:** A per-server switch. While it is on, the core refuses every action classified as changing the server (write, delete, restart, pull, run command, edit crontab …) before anything is sent, with the typed error `server_read_only`. Reading (browse, view, metrics, logs) keeps working. Terminals are refused too, because a shell can change anything. Every core action declares whether it reads or changes.
- **Accept:** With the lock on, a table-driven test calls every changing action of the core and each returns `server_read_only` with nothing written to the activity log as executed; browsing and metrics still work; the lock cannot be bypassed by calling the IPC command directly (shell-level test).

### A2-03 Redacted connection diagnostics that can be copied

- **Status:** `accepted`
- **What to build:** When a connection fails, the error dialog has **Copy diagnostics**: time, VYRON version, host and port, the stage that failed (DNS, TCP, key exchange, host key, authentication), algorithms offered by the server, authentication methods tried and those the server still accepts, and the error text. User names are kept; passwords, key material, tokens and passphrases never appear, and the host can be masked with one switch.
- **Accept:** A failed login against the rig produces a report that names the failed stage and the remaining methods; a test greps the report for the password and the private key used and finds neither.

### A2-04 Notes per server and per project

- **Status:** `accepted`
- **What to build:** A plain-text notes field (rendered as text, never as HTML) on each server and each project, stored in the vault, searchable from the command palette.
- **Accept:** Notes survive lock and unlock; a test confirms the note text is not readable in the vault file; a note containing HTML is shown as text.

### A2-05 Import preview that marks duplicates

- **Status:** `accepted`
- **What to build:** Importing from `~/.ssh/config` shows a checklist before anything is saved. Entries identical to an existing server (host, port, user) are marked and cannot be selected; entries with the same address but a different user are listed unselected.
- **Accept:** Importing the same config twice adds nothing the second time; a fixture config with `Host`, `HostName`, `User`, `Port`, `IdentityFile`, `ProxyJump`, wildcards and `Include` parses into the expected entries.


## Milestone 3: Files, editor, transfers

### A3-01 Overwrite prompt shows size and time of both files

- **Status:** `accepted`
- **What to build:** The overwrite dialog shows, for the existing and the incoming file, size and modification time, and marks which is newer. Choices: replace, skip, keep both, and **replace only if newer**; each can be applied to all remaining conflicts.
- **Accept:** Uploading a folder that conflicts on three files with 'replace only if newer, apply to all' replaces exactly the older ones (checked on the rig).

### A3-02 Optional checksum verification after a transfer

- **Status:** `accepted`
- **What to build:** A per-transfer and default setting **Verify after transfer**: SHA-256 of the local file is compared with `sha256sum` on the server (falls back to `openssl dgst -sha256`, then reports 'cannot verify' when neither exists). A mismatch marks the transfer failed and removes the temporary file.
- **Accept:** A file corrupted on purpose on the server during the test is reported as failed; verification works on both rig servers.

### A3-03 Exclude patterns for folder transfers (`node_modules`, `.git`)

- **Status:** `accepted`
- **What to build:** Folder uploads and downloads take a list of glob patterns to skip (default: `node_modules`, `.git`, `vendor`, `.DS_Store`; editable, can be emptied). The finished transfer says how many entries were skipped.
- **Accept:** Uploading a fixture project skips exactly the matching folders and reports the count; with the list emptied everything is sent.

### A3-04 Trash restore refuses to overwrite what now sits at that path

- **Status:** `accepted`
- **What to build:** Restoring from `~/.vyron-trash` checks the original path first. If something exists there, the restore stops and offers: restore under a new name, or cancel. If an item cannot be moved to the trash (another file system, no permission) the user is told before anything is deleted.
- **Accept:** Delete a file, create a new file at the same path, restore: the new file is untouched and the restored one gets the offered new name.

### A3-05 Fetch a URL to the server; checksums

Also in: milestone 12.

- **Status:** `accepted`
- **What to build:** Files → **Fetch URL to this folder** downloads with `curl -fL` (fallback `wget`) on the server, with progress and cancel; the URL is validated as http or https and quoted. Files → Properties → **Checksums** shows SHA-256 and MD5 on demand.
- **Accept:** Fetching from the rig's git server lands the expected bytes; a URL with shell metacharacters is fetched literally or rejected, never executed; checksums match those computed locally.


## Milestone 4: Terminal

### A4-01 Start-up command per server (for example attach to tmux when present)

- **Status:** `accepted`
- **What to build:** A per-server **start-up command** that runs when a terminal opens (after the folder change). A ready-made choice: `command -v tmux >/dev/null && exec tmux new -A -s vyron`. VYRON never installs anything.
- **Accept:** On the Debian rig server with tmux installed for the test, closing the app's terminal and reopening it shows the same running session; on a server without tmux a normal shell opens.

### A4-02 Multi-line paste shown in an editable preview before it runs

- **Status:** `accepted`
- **What to build:** Pasting text that contains a line break opens a small editor with the text, the line count and the target terminal(s). The user can edit, then **Paste**, or cancel. Bracketed paste is used when the shell supports it. A setting turns the preview off.
- **Accept:** Component test: pasting two lines opens the preview and nothing reaches the terminal until confirmed; a single line pastes directly.

### A4-03 Bell and "unseen output" marker on background terminal tabs, optional notification

- **Status:** `accepted`
- **What to build:** A terminal tab that is not visible shows a dot when new output arrived and a bell icon when the bell rang. Optional system notification on bell, at most one per five seconds per tab, with a setting to leave the host name out.
- **Accept:** Component test with a mocked stream: output to a hidden tab sets the dot, viewing the tab clears it; two bells within five seconds raise one notification.

### A4-04 "cd terminal here" from the file panel

- **Status:** `accepted`
- **What to build:** Folder context menu → **cd terminal here** types `cd -- '<quoted path>'` and Enter into the active terminal of that server (or opens one). Disabled while the terminal runs a full-screen program is not detectable, so the action asks for confirmation when the terminal is in the alternate screen.
- **Accept:** On the rig: after the action `pwd` in that terminal prints the folder, including for a path with spaces and quotes.

### A4-05 List detached tmux or screen sessions and attach

- **Status:** `accepted`
- **What to build:** When `tmux` or `screen` exists on the server, the new-terminal menu lists detached sessions (`tmux ls`, `screen -ls`); choosing one opens a tab attached to it.
- **Accept:** With a detached tmux session created by the test, it appears in the list and attaching shows its content; the menu entry is absent on a server without either tool.


## Milestone 5: Git

### A5-01 Preview of incoming commits; mark for new commits

- **Status:** `accepted`
- **What to build:** the git bar shows how many commits the remote has that the server does not have, as of the last fetch. It opens the list of commits and changed files, with **Pull**.
- **Accept:** on the rig, after a fetch the preview lists exactly the new commit and its file, and the pull brings it.

### A5-02 Label of the deployed version

- **Status:** `accepted`
- **What to build:** the bar shows `git describe --tags`, also when no branch is checked out.
- **Accept:** on the rig, a checked-out tag is shown by its name.

### A5-03 Compare two versions

- **Status:** `accepted`
- **What to build:** **Compare versions** takes any two branches, tags or commits and lists commits and files between them.
- **Accept:** on the rig, `v1.0.0` against `main` lists the one commit between them.

### A5-04 Reflog and undoing a pull

- **Status:** `accepted`
- **What to build:** the reflog with **Reset to this**; **Undo the last pull** goes back to the state before it. Both need the branch name typed.
- **Accept:** on the rig, after the reset the file has its content from before the pull. Undo is refused when the last change was not a pull.

### A5-05 Delete untracked files with a preview

- **Status:** `accepted`
- **What to build:** **Delete new files** lists what would be deleted first. Ignored files are never touched.
- **Accept:** on the rig, the preview names exactly the new file and only that file is deleted.

### A5-06 File history, line authors, revert, checking out a version

Also in: milestone 6.

- **Status:** `accepted`
- **What to build:** in the menu of a file: **Git history** and **Who changed each line**. In the history: **Revert this commit** and **Check out this version**.
- **Accept:** on the rig, the history of a file lists only its commits, the author view shows the last commit of a line, and a revert creates a commit.


## Milestone 6: Projects and deploy

### A6-01 Roll back to any earlier successful run, not only the last

- **Status:** `accepted`
- **What to build:** **Go back to this version** in the history of a project goes to the commit of any earlier successful run.
- **Accept:** on the rig, going back to an older deploy restores its commit, and the steps after the pull run again.

### A6-02 Health check with retries, timeout, start-up wait, expected status and expected text

- **Status:** `accepted`
- **What to build:** the health check waits, tries several times with a time limit, and checks the status and a text of the answer.
- **Accept:** on the rig, a check against a closed port tries as often as told and fails the deploy; answers of `curl` and `wget` are read from fixtures.

### A6-03 A pipeline step may be marked "may fail" (warn, do not stop)

- **Status:** `accepted`
- **What to build:** **May fail** beside each step.
- **Accept:** on the rig, a failing step with this mark is shown as a warning and the next step runs.

### A6-04 Keep the last N run logs per project, clear older ones

- **Status:** `accepted`
- **What to build:** the output of the newest runs is kept (setting **Saved output**, 50 by default); older runs keep their entry. **Delete saved output** clears it.
- **Accept:** a test adds more runs than are kept: the old output is gone, the entries stay.

### A6-05 Maintenance mode commands in the Laravel preset (`artisan down` / `up`)

- **Status:** `accepted`
- **What to build:** **Maintenance on** and **Maintenance off** in the proposal for Laravel.
- **Accept:** the proposal contains both and can be saved.

### A6-06 `.env` compared with `.env.example`

- **Status:** `accepted`
- **What to build:** the project card names the variables of `.env.example` that `.env` lacks. Values never leave the core.
- **Accept:** on the rig, exactly the missing and the extra names are found and no value is in the answer.

### A6-07 More project presets: WordPress, Rails with Puma, FastAPI, one generic systemd service

- **Status:** `accepted`
- **What to build:** proposals for Docker Compose, Laravel, WordPress, Rails, Django, Python, Node, a systemd service and a static site.
- **Accept:** fixtures: each proposal passes the checks of a project; one folder can offer several.

### A6-08 Graceful reload chosen per stack (`pm2 reload`, HUP for Gunicorn, Puma phased restart, `queue:restart`)

- **Status:** `accepted`
- **What to build:** the proposal uses the gentle way where there is one: `pm2 reload`, `systemctl reload` when the unit defines it, `pumactl phased-restart`, `queue:restart`.
- **Accept:** fixtures: a unit with `ExecReload` gets **Reload** as its restart command, one without gets **Restart**.

### A6-09 Maintenance-mode buttons for Laravel and WordPress

- **Status:** `accepted`
- **What to build:** maintenance buttons for Laravel and WordPress.
- **Accept:** both proposals contain them.


## Milestone 7: Metrics, processes, alerts

### A7-01 CPU time split: iowait, steal, irq, blocked tasks

- **Status:** `accepted`
- **What to build:** the CPU tile shows programs, system, waiting for disks and time taken by the host.
- **Accept:** computed from two readings of `/proc/stat` in a test with known numbers.

### A7-02 Pressure (stall) for CPU, memory and I/O

- **Status:** `accepted`
- **What to build:** **Waiting for CPU, memory, disks** under *Limits and faults*; left out when the kernel has no `/proc/pressure`.
- **Accept:** read from fixtures of Debian, Alpine and AlmaLinux.

### A7-03 Out-of-memory kills: counter and victims

- **Status:** `accepted`
- **What to build:** the number of programs the kernel stopped, and a spike with the lines of the kernel log that name them.
- **Accept:** a rising counter gives one spike (test). The lines themselves were not seen: the test servers cannot run out of memory safely.

### A7-04 Hours-until-full forecast for disks and inodes

- **Status:** `accepted`
- **What to build:** **Full in about 31 h** under a disk, from the growth in the last ten minutes to six hours. Inodes show their share, without a forecast.
- **Accept:** a test with a disk that grows steadily gives the right hour.

### A7-05 Disk busy time and wait; swap-in and swap-out rate; committed and dirty memory

- **Status:** `accepted`
- **What to build:** busy time and time per access of each disk; swap in and out per second; promised memory and memory not written yet.
- **Accept:** computed in a test with known numbers; shown in the browser test.

### A7-06 Limit headroom: open files, process ids, connection tracking

- **Status:** `accepted`
- **What to build:** threads, open files and tracked connections with their limits; yellow from 80%.
- **Accept:** read from the fixtures. A kernel without a limit for open files shows no line.

### A7-07 Network health: TCP retransmits, listen-queue overflows, per-interface errors and drops

- **Status:** `accepted`
- **What to build:** segments sent again, connections refused because a queue was full, errors and dropped packets per network card.
- **Accept:** read from the fixtures.

### A7-08 Zombie and uninterruptible process counts

- **Status:** `accepted`
- **What to build:** both counts under *Limits and faults*, and as filters in **Processes**.
- **Accept:** counted in a test; the filter in the browser test.

### A7-09 Software RAID state

- **Status:** `accepted`
- **What to build:** each software RAID with its state and the progress of a repair; left out when there is none.
- **Accept:** a healthy and a degraded array are read from text in the form of the kernel. No real array was available.

### A7-10 Spike capture also stores the nearby warning log lines

- **Status:** `accepted`
- **What to build:** a spike stores the last warnings of the system log together with the five largest programs.
- **Accept:** on the rig, a spike has programs, the login password in a command line is replaced, and nothing is readable in the history file.

### A7-11 Alert rules with warn and critical levels, raise and clear thresholds, minimum duration, mute

- **Status:** `accepted`
- **What to build:** **Settings → Alerts**: per value a warning and a critical limit, a lower limit that ends it, and a time it has to last. A server can be muted.
- **Accept:** tests for each of these; the settings in the browser test.

### A7-12 Kill safety: check the process is still the same one, protect VYRON's own SSH session, signal picker, renice

- **Status:** `accepted`
- **What to build:** signals and priority are refused when the number now belongs to another program, or when the program carries VYRON's own connection.
- **Accept:** on Debian and Alpine: a wrong start time is refused, and every program of the own connection is refused also with sudo.

### A7-13 Process detail: working folder, limits, open-file count, owning service, environment variable **names**

- **Status:** `accepted`
- **What to build:** a double click on a program shows folder, limits, open files, service and the **names** of its environment variables.
- **Accept:** on the rig, no value of a variable is in the answer.

### A7-14 Fleet "needs attention" list: expiring certificates, failed units, security updates, reboot required

Also in: milestone 11.

- **Status:** `accepted`
- **What to build:** **Needs attention** above the server cards: spikes, disks that fill up, failed services, security updates, a needed restart, a failed connection. Certificates are added in milestone 11.
- **Accept:** unit test and browser test.


## Milestone 8: Docker

### A8-01 One-click stack update: pull, recreate, prune the old image

- **Status:** `accepted`
- **What to build:** **Docker → Stacks → Update**: pulls the images, creates the changed containers again and removes images without a name.
- **Accept:** run against a real engine in `tests/docker.rs`; the button in `e2e/docker.spec.ts`.

### A8-02 Actions on one service inside a stack

- **Status:** `accepted`
- **What to build:** each service of a stack has **Actions**: log, shell, start, restart, stop, update, build, create again.
- **Accept:** `services: ['db']` stops only the database (browser test); one service restarted on a real engine.

### A8-03 Rebuild without cache, force recreate, guarded down-with-volumes

- **Status:** `accepted`
- **What to build:** **More** of a stack: *Build without the cache*, *Create the containers again*, *Take down and delete volumes*. The last one asks for the name of the stack on production.
- **Accept:** tasks run in `tests/docker.rs`; the question in the browser test.

### A8-04 Validate a compose file before saving it

- **Status:** `accepted`
- **What to build:** saving a compose file asks Docker first. A complaint is shown and the file stays unsaved until **Save anyway**. The text goes to Docker through standard input; nothing is written.
- **Accept:** `tests/docker.rs` (good and bad file); browser test.

### A8-05 Logs for a time range

- **Status:** `accepted`
- **What to build:** **Time range** in the log: from and until, as `2h`, `30m` or a date.
- **Accept:** browser test of the form; both ends of the range on a real engine in `tests/docker.rs`.

### A8-06 Volumes: used-by, size, create

- **Status:** `accepted`
- **What to build:** **Docker → Volumes**: used by, size (when asked, because Docker reads every file for it), new volume. A volume in use cannot be deleted.
- **Accept:** `tests/docker.rs`; browser test.

### A8-07 Networks: create, remove, inspect, connect, disconnect

- **Status:** `accepted`
- **What to build:** **Docker → Networks**: new, delete, inspect with a double click, **Members** to connect and disconnect.
- **Accept:** `tests/docker.rs`; browser test.

### A8-08 Prune unused images by age; view and prune the build cache

- **Status:** `accepted`
- **What to build:** **Docker → Disk use → Clean up**: images without a name, unused images older than 30 days, all unused images, build cache and more, each with its own question.
- **Accept:** `tests/docker.rs`; browser test.

### A8-09 Restart policy and CPU/memory limits: show and change on a live container

- **Status:** `accepted`
- **What to build:** double click a container → **Limits**: restart policy, memory, processors. It says that compose replaces them.
- **Accept:** read back from a real container in `tests/docker.rs`. A limit cannot be taken away again without a new container: Docker refuses that.

### A8-10 Stack status that treats a one-shot container exiting 0 as fine

- **Status:** `accepted`
- **What to build:** a service that ended with 0 and has no restart policy does not make its stack *Partly running*.
- **Accept:** unit test and a real stack in `tests/docker.rs`.

### A8-11 Alerts on the overview: unhealthy, restart loop, killed for memory

- **Status:** `accepted`
- **What to build:** unhealthy, keeps restarting, killed for memory: on **Overview** and under *Needs attention* on the home view, looked for every 30 seconds.
- **Accept:** unit test of the rules; browser test of both places. A container really killed for memory was not tried.

### A8-12 Memory shown in MB/GB next to percent

- **Status:** `accepted`
- **What to build:** the container list shows MB and GB; details add the limit and the percentage.
- **Accept:** browser test, looked at.

### A8-13 Docker: copy in and out, events, processes in a container, compose validation

- **Status:** `accepted`
- **What to build:** **Copy files** in the details, **Follow events** under *Disk use*, **Programs** in the details, compose check when saving.
- **Accept:** all four run in `tests/docker.rs`.


## Milestone 9: Tunnels and database

### A9-01 "Open in browser": tunnel a loopback-only web page or a container's published port to a free local port

- **Status:** `accepted`
- **What to build:** **Docker → right-click a container → Open port … in the browser**, and **Open in browser** for tunnels marked as a web page.
- **Accept:** `e2e/databases.spec.ts` (address and port); the tunnel itself in `tests/tunnels.rs`. A real browser opening was not tried.

### A9-02 Tunnels reconnect by themselves, and do not retry after an authentication failure

- **Status:** `accepted`
- **What to build:** tunnels wait while the connection is repaired and keep their port. After a refused login they end.
- **Accept:** `tests/tunnels.rs`: SSH server stopped and started, then the password changed.

### A9-03 Database quick info for MySQL and PostgreSQL: alive, version, size per database, connections

- **Status:** `accepted`
- **What to build:** **Database**: version, running time, connections of the highest number allowed, size of each database.
- **Accept:** `tests/databases.rs` against MariaDB, MySQL 8.4 and PostgreSQL 17 and 18.


## Milestone 10: Services and logs

### A10-01 Show a unit's file and drop-ins

- **Status:** `accepted`
- **What to build:** double-click a service, or **More → Status and files**.
- **Accept:** `tests/services.rs` (unit file and drop-in), `e2e/services.spec.ts`.

### A10-02 systemd timers

- **Status:** `accepted`
- **What to build:** **Services → Timers**: schedule, next and last run, run now, switch off.
- **Accept:** `tests/services.rs`; the buttons in `e2e/services.spec.ts` only as a view.

### A10-03 Supervisor

- **Status:** `accepted`
- **What to build:** **Services → Supervisor**, with sudo where needed.
- **Accept:** `tests/services.rs` against Supervisor on Debian 13.

### A10-04 Search rotated and compressed logs

- **Status:** `accepted`
- **What to build:** **Logs → Search older ones too**.
- **Accept:** `tests/services.rs`: plain and gzip versions, in order of age.

### A10-05 Empty a log file safely (`truncate -s 0`)

- **Status:** `accepted`
- **What to build:** **Logs → Empty**, after a question.
- **Accept:** `tests/services.rs`: the file keeps its owner; refused without rights.

### A10-06 Services panel for OpenRC (Alpine)

- **Status:** `accepted`
- **What to build:** **Services** on Alpine.
- **Accept:** `tests/services.rs` against OpenRC.


## Milestone 11: Web server, certificates, cron, firewall, packages, snippets

### A11-01 Restore the previous config automatically when the test fails after an edit

- **Status:** `accepted`
- **What to build:** saving a configuration of nginx, Apache, Caddy, PHP-FPM or the SSH server runs the test of the program. When it fails, the old content comes back and the editor shows what is wrong. **Save anyway** skips the test.
- **Accept:** `tests/files.rs`; the messages in `e2e/system.spec.ts`.

### A11-02 Certificate expiry surfaced on the fleet overview

- **Status:** `accepted`
- **What to build:** **All servers** warns 14 days before a certificate ends, in red 3 days before. Read at connecting and every 6 hours.
- **Accept:** `tests/system.rs` for reading; `attention.ts` in unit tests.

### A11-03 Cron: disable a job without deleting it, run it now with output, next run times

- **Status:** `accepted`
- **What to build:** **More → Cron**: **Switch off** makes the line a comment; **More → Run now** shows the output; the next run stands under each job.
- **Accept:** `tests/system.rs`, `e2e/system.spec.ts`, unit tests of `cron/schedule.rs`.

### A11-04 Firewall: refuse to enable it while the current SSH port is not allowed, offer to allow it first

- **Status:** `accepted`
- **What to build:** **More → Firewall → Switch on** offers to allow the SSH port first. The core refuses without it, and refuses to close that port.
- **Accept:** `tests/system.rs` with ufw and firewalld, `e2e/system.spec.ts`.

### A11-05 Pending updates listed with security updates first; automatic-update status

- **Status:** `accepted`
- **What to build:** **More → Updates**: security first; a line says whether the server installs updates by itself.
- **Accept:** `tests/system.rs`, unit tests for apt, dnf and apk, `e2e/system.spec.ts`.

### A11-06 Per-server variables usable in snippets

- **Status:** `accepted`
- **What to build:** edit a server: **Variables for snippets**.
- **Accept:** `tests/system.rs`.

### A11-07 Run a snippet on the selected files (paths passed in)

- **Status:** `accepted`
- **What to build:** right-click files: **Run a snippet on it**. `{{files}}` stands for the paths.
- **Accept:** `tests/system.rs` (names with spaces and quotes), `e2e/system.spec.ts`.

### A11-08 Copy the fully expanded command instead of running it

- **Status:** `accepted`
- **What to build:** **Copy command** in the dialog that runs a snippet. **Put into the terminal** types it without pressing Enter.
- **Accept:** `tests/system.rs` for the text; the clipboard of the real app is not verified.

### A11-09 Caddy

- **Status:** `accepted`
- **What to build:** **More → Web server** lists, tests and reloads Caddy.
- **Accept:** `tests/system.rs`.

### A11-10 Check the certificate a site actually serves; days-left without date arithmetic

- **Status:** `accepted`
- **What to build:** **More → Certificates → What a site shows to visitors**.
- **Accept:** `tests/system.rs` against nginx, `e2e/system.spec.ts`.

### A11-11 Test-then-reload for PHP-FPM; "test SSH config"

Also in: milestone 12.

- **Status:** `accepted`
- **What to build:** **Test** and **Test and reload** for PHP-FPM and the SSH server.
- **Accept:** `tests/system.rs`.

### A11-12 Show the full merged web server config (`nginx -T`, `httpd -S`)

- **Status:** `accepted`
- **What to build:** **Whole configuration**.
- **Accept:** `tests/system.rs`.

### A11-13 Services that need a restart after updates

- **Status:** `accepted`
- **What to build:** **More → Updates** names them after **Look for new ones**, which uses sudo.
- **Accept:** the reading is tested in `tests/system.rs`; no server with really outdated services was tried.


## Milestone 12: Researched additions

### A12-01 Access-log summary on demand: status mix, share of 5xx, top addresses and paths

- **Status:** `accepted`
- **What to build:** **Logs → Count visits** on a file: kinds of answers, visitors, pages, errors of the server, pages that were not found. Knows the usual format of nginx and Apache, and that of Caddy.
- **Accept:** `tests/tools.rs` on Debian and Alpine, `e2e/tools.spec.ts`.

### A12-02 fail2ban: jails, banned addresses, unban; refuses to ban your own address

- **Status:** `accepted`
- **What to build:** **More → Security → fail2ban**: rules, who is shut out, let in again, shut out. The core refuses the address you come from.
- **Accept:** `tests/tools.rs` with a running fail2ban, `e2e/tools.spec.ts`.

### A12-03 Reclaim-space assistant: sizes first, then confirm each clean-up

- **Status:** `accepted`
- **What to build:** **More → Disks → Make room**: sizes first, then a question for each: downloaded packages, journal, old packed logs. Docker has its own page for this.
- **Accept:** `tests/tools.rs` for packages and logs. Shrinking a large journal was not tried.

### A12-04 Clock drift and time-sync state

- **Status:** `accepted`
- **What to build:** **More → System → Clock** compares with this computer and says whether the time is kept right over the network.
- **Accept:** `tests/tools.rs`; the difference in `e2e/tools.spec.ts`. No server with a really wrong clock was tried.

### A12-05 Mandatory access control state and recent denials in the security check-up

- **Status:** `accepted`
- **What to build:** part of the security check-up.
- **Accept:** unit tests. No server with SELinux or AppArmor denials was tried.

### A12-06 Active login sessions with disconnect

- **Status:** `accepted`
- **What to build:** **More → Users → Logged in now → Disconnect**. The core refuses to end the connection of VYRON itself.
- **Accept:** `tests/tools.rs` ends a second real connection; `e2e/tools.spec.ts`.

### A12-07 Network tools run from the server (ping, traceroute, DNS, port check, HTTP check)

- **Status:** `accepted`
- **What to build:** **More → Network**: ping, test a port, look up a name, ask a web address, trace the route.
- **Accept:** `tests/tools.rs`. The test servers have no internet, so ping and names of the internet were not tried.

### A12-08 Disk analyser; mounts and block devices; swap view

- **Status:** `accepted`
- **What to build:** **More → Disks**: file systems with their use, swap, **What is large**, disks and partitions.
- **Accept:** `tests/tools.rs`, `e2e/tools.spec.ts`.

### A12-09 Users and groups, `authorized_keys`, recent and failed logins

- **Status:** `accepted`
- **What to build:** **More → Users**: users with their groups, **Login keys** to add and remove, last and failed logins.
- **Accept:** `tests/tools.rs` (keys with options, of another user, rights of the file), `e2e/tools.spec.ts`.

### A12-10 Runtime versions panel

- **Status:** `accepted`
- **What to build:** **More → System → Installed tools**, as a login of the user finds them, so also those of nvm.
- **Accept:** `tests/tools.rs`. nvm itself was not tried.

### A12-11 Security check-up

- **Status:** `accepted`
- **What to build:** **More → Security → Check-up**: SSH logins, firewall, databases open to everybody, secrets others can read, updates, accounts with the rights of root, sudo rules.
- **Accept:** `tests/tools.rs`, unit tests for each finding, `e2e/tools.spec.ts`.

### A12-12 Find and replace across files with preview

- **Status:** `accepted`
- **What to build:** **Files → … → Find and replace here**: shows each changed line, then changes the chosen files. A file that changed meanwhile is left alone. Old versions go to the history. Plain text only, no patterns.
- **Accept:** `tests/tools.rs`, unit tests, `e2e/tools.spec.ts`.

### A12-13 Compare two files

- **Status:** `accepted`
- **What to build:** select two files and right-click: **Compare the two**. With one file: **Compare with another file**.
- **Accept:** `e2e/tools.spec.ts`.

### A12-14 Server-to-server copy and `rsync` sync

- **Status:** `accepted`
- **What to build:** right-click: **Copy to another server**. Compares first and sends only what is new or different, through this computer. See D-055 for why not `rsync`.
- **Accept:** `tests/tools.rs`: Debian to Alpine and back, 30 MB, changed and deleted files, a folder without rights; `e2e/tools.spec.ts`.

### A12-15 Timezone and hostname

- **Status:** `accepted`
- **What to build:** **More → System**: name and time zone.
- **Accept:** the time zone in `tests/tools.rs`. The name was not changed on a real server: containers do not allow it.

### A12-16 Read-only Redis and MongoDB info

- **Status:** `accepted`
- **What to build:** the database page shows version, connections and sizes of Redis and MongoDB.
- **Accept:** `tests/databases.rs` with Redis; MongoDB 8 was tried by hand in a container.

### A12-17 Deleted files still held open ("df says full, du disagrees")

- **Status:** `accepted`
- **What to build:** **More → Disks → Deleted files that still take room**, with the program that holds them.
- **Accept:** `tests/tools.rs`.

### A12-18 HTTP check with a timing breakdown (DNS, connect, TLS, first byte)

- **Status:** `accepted`
- **What to build:** **More → Network → Ask a web address** says how long each step took.
- **Accept:** `tests/tools.rs` against nginx, without encryption.

### A12-19 Account status: locked or expired

- **Status:** `accepted`
- **What to build:** part of the list of users.
- **Accept:** `tests/tools.rs` with a locked account; expired ones in unit tests.

### A12-20 "Check fstab" before a reboot

- **Status:** `accepted`
- **What to build:** **More → Disks** shows what `findmnt --verify` finds wrong. **Edit fstab** opens it with sudo.
- **Accept:** unit tests. No broken fstab was tried on a server.


