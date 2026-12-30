# Progress

What is done, how it was verified, and what is **not** verified. Updated after every milestone.

Rules for this file:

- "Verified" means a test proved it or it was run and seen to work. The method is named.
- Anything that could not be run on an operating system is "untested on <OS>", never "done".
- Nothing is removed from the "not verified" lists until it has been checked.

## Build machine

All work so far was done on one machine: Linux x86-64 (Pop!_OS 26.04), 16 cores.

| Tool | Version | Note |
|---|---|---|
| Rust (stable) | 1.99.0 | |
| Node | 24.11.1 | |
| pnpm | 11.22.0 | |
| Docker | 29.10.2, Compose 5.8.1 | used only for containers labelled `vyron-test` |
| Chrome | present | used headless to render the mark |
| Desktop build libraries (WebKitGTK 4.1 and friends) | **missing** | installing them needs the owner's password |

Consequences, stated once and referred to below:

- **No macOS or Windows machine is available.** Everything is untested on macOS and untested on Windows until CI
  runs there. CI workflows are written but have never run, because nothing is pushed without the owner asking.
- **The desktop shell is built in a container** because the build libraries are not installed here (`docs/guides/SETUP.md`).

## Summary

| # | Milestone | State |
|---|---|---|
| R | Research and gap analysis | **Done** (29 Dec 2026) |
| 0 | Scaffold | **Done on Linux**; macOS and Windows not run |
| 1 | Vault, settings, app lock | **Done on Linux**; macOS and Windows not run |
| 2 | Servers, connections, probe, activity log | **Done on Linux**; macOS and Windows not run |
| 3 | Files, editor, transfers, drag-and-drop | **Done on Linux** except dropping from a real desktop (untested); macOS and Windows not run |
| 4 | Terminal and dock | **Done on Linux**; drawing by a graphics driver and macOS/Windows not run |
| 5 | Git accounts, git panel, account popup | **Done on Linux**; checking a token with a real host and macOS/Windows not run |
| 6 | Projects, commands, deploy, history, rollback | **Done on Linux**; real frameworks and macOS/Windows not run |
| 7 | Overview metrics, spikes, processes, ports, fleet home | **Done on Linux**; macOS and Windows not run |
| 8 | Docker | **Done on Linux**; macOS and Windows not run |
| 9 | Tunnels, database, backups | **Done on Linux**; macOS and Windows not run |
| 10 | Services, PM2, logs | Done on Linux |
| 11 | Web server, certificates, cron, firewall, packages, power, snippets | Done on Linux |
| 12 | Researched additions | Done on Linux |
| 13 | Polish | **Done on Linux**, except memory: 464 MB with one terminal instead of 250 MB |
| 14 | Final gap check, packaging, release, user docs | **Done on Linux**, except the size of the AppImage; macOS and Windows only on build machines |

---

## Before milestone R: repository rules

| Item | Verified how |
|---|---|
| Banned-words scan finds names in text and in binary files | Run on the supplied logo before cleaning: 25 hits, exit code 1 |
| Scan passes on the cleaned tree | `node scripts/rule0-scan.mjs --tree`: clean, exit code 0 (re-run before every commit by the hook) |
| Commit-message check rejects trailers | Four sample messages: two plain ones pass, a sign-off line and a `Refs:` trailer are both rejected |
| Hooks are active in this clone | `git config --get core.hooksPath` prints `scripts/hooks` |
| The spec file and the supplied logo are not tracked | Both names are in `.git/info/exclude`; `git status --ignored` lists the spec as ignored; the supplied logo was deleted at the owner's request after its copy was verified |
| Logo copy is the same picture | SHA-256 over header and pixel data identical before and after metadata removal |
| The mark matches the logo | Rendered at 2× in headless Chrome and compared with the same crop of the logo: mean absolute difference 6.2 of 255 per channel (the glow, left out on purpose, included) |

Not verified:

- The mark's rendering in WebKit (macOS, Linux webview) and WebView2 (Windows). Checked only in Chrome.
- `--history` mode of the scan on a repository with commits (there were none yet when it was written). It is run after the first commits; the result is recorded under milestone 0.

## Milestone R: research and gap analysis — done

Deliverables:

| Document | Contents |
|---|---|
| `docs/RESEARCH.md` | 150 candidates (132 decided one by one, 18 expected by the brief), each with the page it was seen on, effort, risk, a decision and a reason |
| `docs/COMMAND_COVERAGE.md` | 176 rows covering 317 command forms, each mapped to a panel and action; 20 rows are "terminal only", each with the reason |
| `docs/STACKS.md` | Deploy, restart, log and debug commands for 10 application stacks, 4 web servers and 4 data stores, from their official pages |
| `docs/FEATURES_ADDED.md` | The 99 additions chosen for v1; those of milestones 2–4 are fully specified with "Accept" checks |
| `docs/TECH_NOTES.md` | Current stable versions and APIs of every dependency, and 12 traps |
| `docs/REMOTE_COMMANDS.md` | Rules for remote scripts and the GNU / BusyBox portability table |

Decisions: 81 "Add in v1" found by research, 18 "Add in v1" that the brief expected, 2 already in the brief,
39 "Roadmap", 8 "Reject". Counted by script from the tables.

Verified:

| Item | How |
|---|---|
| Every candidate has a decision and a source | Script over the tables: no row with an empty decision; every row has a link or names the document that carries the links |
| Web sources were actually read | Each feature is attributed only to a page that was fetched during the research; pages that failed to load are listed in `docs/RESEARCH.md` section 11 |
| No banned names in the research notes | Scan of the tree is clean |

Not verified (carried forward):

- **Nothing in the research was tried hands-on.** The other tools were studied through their documentation only.
- **No remote command from the research has run on the rig yet.** Each is tested on Debian and Alpine in the milestone that uses it.
- BusyBox differences were read from the BusyBox source, not yet observed on the Alpine rig server.
- Library notes in `docs/TECH_NOTES.md` were read from documentation; nothing was compiled against them yet.
- Vote counts and "latest version" figures are as of 29 December 2026.

## Milestone 0: scaffold — done on Linux

Checked on 29 December 2026 with `pnpm check`: all 12 checks pass, none skipped.

| Item | Verified how |
|---|---|
| Test rig | 9 smoke tests: both SSH servers, keys, host-key change, git accounts, MySQL, PostgreSQL, clean-up after a crash |
| Release build of the desktop app | Built in a container; `.deb`, `.rpm` and `.AppImage` produced |
| The app launches and reaches the core | Release binary started on a virtual screen; the About dialog showed "Version 0.1.0 for Linux", which comes from the core; screenshots reviewed |
| Security policy in a release build | Same run: styles, fonts, images and the call to the core work with it on |
| Only the main window may call commands | Two tests: `main` gets an answer, a window labelled `adminer` is refused |
| Interface at 800, 1280, 1920 and 2560 px | Browser tests: nothing overflows, no page errors; screenshots at 800 and 1280 reviewed by eye |
| Contrast | 59 colour pairs at 4.5:1 or better |
| Scan of the history | Clean |

Found and fixed on the way: an endless update loop in the command list, which the first version of the browser tests did
not notice. They now fail on any page error (confirmed by putting the bug back: 6 of 6 failed).

Not verified:

- **The brief's own condition, "builds and launches on all three systems in CI", is not met.** The workflows are written and
  parse, but have never run: nothing is pushed without the owner asking. The versions of the actions they use were checked in milestone 14.
- 150% and 200% scaling. Installing the packages. Single instance and remembered window position.

Over budget (section 9 of the brief), to be handled in milestone 13:

| Metric | Budget | Measured |
|---|---|---|
| Core process memory | 60 MB with 3 servers | 163 MB resident at start with no server (includes shared GUI libraries) |
| Installer size | 25 MB | `.deb` and `.rpm` 4.3 MB; **`.AppImage` 91 MB** because it carries the whole web engine |

## Milestone 1: vault, settings, app lock — done on Linux

Checked on 29 December 2026. Guide: `docs/guides/VAULT.md`; details: `docs/SECURITY.md`.

| Item | Verified how |
|---|---|
| Accept: a wrong password never opens the vault | Core test; also typed into the release app |
| Accept: no readable secret in the files | Core test searches vault, backup and export; the launch check searches the whole home folder and the log |
| Accept: a damaged vault falls back to the backup with a message | Core test with four kinds of damage; browser test for the message |
| Old password opens nothing after a change | Core test, main file and backup |
| Key in the real system keychain | Linux only, throw-away keychain; a second program saw the entry |
| No keychain: a master password is required | Release app in a container without a keychain |
| Create, restart, unlock in the real app | `scripts/desktop/launch-check.sh`, pictures reviewed |
| Settings are saved at once, bad values refused | Core and browser tests |
| Export and import | Core test. **The file pickers and the import dialog were not used in the real app** |

Not verified:

- Locking after idling and after sleep: the decision is tested with a simulated clock. The running app was not left idle
  and no computer was put to sleep.
- The keychains of macOS and Windows.
- The font, scrollback, editor, git, trash, confirmation and interval settings are stored but nothing uses them until the
  milestones that build those features.

Deriving the key from a password takes about 130 ms on the development machine (release build).

## Milestone 2: servers and connections — done on Linux

Checked on 30 December 2026. Guide: `docs/guides/SERVERS.md`.

| Item | Verified how (all against test containers) |
|---|---|
| Accept: password and key logins | `tests/ssh.rs`: password, OpenSSH and PuTTY keys, passphrases, questions of the server |
| Accept: a changed host key is refused | `tests/ssh.rs`, and `tests/servers.rs` during an automatic reconnect |
| Accept: a killed server is reconnected | `tests/servers.rs`: the SSH service is killed and started again |
| Accept: ten servers at once | `tests/servers.rs`: ten connections to two test servers; all answer, the list of servers takes under 100 ms |
| Commands: output, limits, cancel, `sudo`, no secret in the process list | `tests/ssh.rs` (24 tests) |
| Secrets never reach the interface or the files | `tests/servers.rs` searches the answers, the vault and the history file |
| Shared logins, key helper, read-only lock, diagnostics, jump host circles | `tests/servers.rs`; the key helper on Debian and Alpine |
| Import from the SSH configuration | Unit test with `Include`, wildcards, quoted names and `ProxyJump` |
| Screens at 800, 1280, 1920 and 2560 px | `e2e/servers.spec.ts` with a pretend backend; pictures reviewed |

Not verified: login through an SSH agent, second factors after a key, legacy algorithms, importing a real
`~/.ssh/config` in the running app, and everything on Windows and macOS.

## Milestone 3: files, editor, transfers — done on Linux

Checked on 30 December 2026. Guide: `docs/guides/FILES.md`.

| Item | Verified how (all against test containers) |
|---|---|
| Accept: strange names survive every operation | `tests/files.rs`: 14 names (spaces, quotes, `$()`, line break, leading dash, bytes that are not text) through 20 actions, on Debian and Alpine |
| Accept: 10,000 entries scroll smoothly | `e2e/files.spec.ts`: fewer than 80 rows exist, frames stay under 50 ms; listing over SSH takes less than 5 s |
| Accept: unchanged save is byte-identical | `tests/files.rs` (CRLF, no final line break) and `setup.test.ts` (mixed endings) |
| Accept: a file changed by others is not overwritten | `tests/files.rs`, `e2e/files.spec.ts` |
| Accept: 1 GB with flat memory | Release build: up 2.4 s, down 2.4 s, 22 MB more memory, same checksums (`one_gigabyte_with_flat_memory`, run by hand) |
| Accept: 2,000 small files | `tests/transfers.rs`: checksums of all files compared |
| Accept: cancelling leaves nothing | `tests/transfers.rs`, both directions, then retried to the end |
| Conflicts, checksums, left-out names, trash, fetching (A3-01 to A3-05) | `tests/transfers.rs`, `tests/files.rs` |
| Root folders and files through `sudo` | Both test programs |
| Moving by dragging inside the app | `e2e/files.spec.ts` (Chrome) |

Not verified: **dropping files from a real desktop** (needs a desktop session), system notifications, the native
file dialogs, Windows and macOS. Known limit: BusyBox `find` cannot search for a name that is not valid text.

---

## Milestone 4: terminals — done on Linux

Checked on 30 December 2026. Guide: `docs/guides/TERMINAL.md`.

| Item | Verified how |
|---|---|
| Accept: `vim`, `htop`, `nano`, `less` start and redraw after a resize | `tests/terminals.rs` on Debian, by what they print; not looked at in the real window |
| Accept: pasting 1 MB | `tests/terminals.rs`: every line arrives; the interface sends it in one piece |
| Accept: typing delay | Not measured against another client. The core sends the first bytes at once and then at most every 8 ms |
| Endless output cannot fill the memory, Ctrl-C still works | `tests/terminals.rs`: `yes` stops after 4 MB until the interface confirms |
| Folder with strange names, sessions of tmux and screen, start command, lock, read-only (A4-01, A4-04) | `tests/terminals.rs` on Debian and Alpine |
| Paste preview, bell mark, several terminals, splits, reopening (A4-02, A4-03) | `e2e/terminal.spec.ts` with a pretend shell; pictures reviewed |

Not verified: typing with an input method (IME), system notifications, copy and paste in the real app.
Known limit: after a lost connection a terminal opens in its last folder with bash and fish; with other shells it opens in
the folder it started in.

## Milestone 5: git — done on Linux

Checked on 30 December 2026. Guide: `docs/guides/GIT.md`.

| Item | Verified how |
|---|---|
| Accept: pull with a token when the remote is in SSH form and in HTTPS form | `tests/git.rs` on Debian and Alpine, against a git server with HTTPS and private repositories |
| Accept: two accounts work only for their own repositories | `tests/git.rs`: four clones, two succeed and two are refused |
| Accept: no trace of the token | `tests/git.rs`: while pulling and pushing, the arguments of all processes are recorded; afterwards all files in the home folders, `/etc`, `/tmp`, `/run`, `/dev/shm` and `/var` are searched, with a credential store switched on. Nothing found on both servers |
| Accept: switching to a branch that exists only on the remote | `tests/git.rs` |
| A key account: the key lies in memory, readable only by its owner, and is gone afterwards | `tests/git.rs` with a protected key, on both servers |
| Stash, discard, clean, commit, revert, reset, rebase, conflict, abort, reflog, blame, trust | `tests/git.rs`; the first group on both servers |
| Popup with two keys, fixes for failures, all views at four sizes | `e2e/git.spec.ts` with a pretend repository; pictures reviewed |

Found on the way: Alpine has no `ssh` program by default, which looked like a refused account. It has its own message now.

Not verified: asking GitHub, GitLab, Bitbucket or Gitea who a token belongs to (tested only against a pretend host), pictures
of accounts, submodules with real content, very large repositories.

## Milestone 6: projects and deploys — done on Linux

Checked on 30 December 2026. Guide: `docs/guides/PROJECTS.md`.

| Item | Verified how |
|---|---|
| Accept: a command that needs the PATH of a version manager | `tests/projects.rs`: `vmtool` exists only in the interactive login shell |
| Accept: a failing step stops the deploy and is marked | `tests/projects.rs` on Debian and Alpine; `e2e/projects.spec.ts` |
| Accept: cancel stops the program on the server | `tests/projects.rs`: the program receives Ctrl-C and writes that it stopped |
| Accept: rollback restores the previous commit | `tests/projects.rs` on both servers: to a chosen run, to the one before, and forward again |
| One run at a time, time limit, typing, other folder, wrong branch | `tests/projects.rs` |
| Saved output is encrypted and without passwords | `tests/projects.rs`: the login password in the output is replaced |
| Env workflow: edit, save, **Restart now** | `e2e/projects.spec.ts` |
| Proposals for nine kinds of project | fixtures in `projects/detect.rs`; the search itself on both servers |

Found on the way: the list of files belonged to the tab that opened it first and could stop updating after a change of tabs.

Not verified: the proposed commands with real Laravel, Node, Django and so on; a health check that succeeds against a real
web server (the answers come from fixtures); notifications of long runs.
Known limit: when VYRON locks itself while a deploy runs, the deploy goes on, but a pull that comes later in it fails, because
the account is locked away. Put the pull first.

## Milestone 7: live values, programs, ports — done on Linux

Checked on 30 December 2026. Guide: `docs/guides/MONITORING.md`.

| Item | Verified how |
|---|---|
| Accept: numbers match `free` and `df` | `tests/metrics.rs` on Debian and Alpine: total and size exactly, available memory within 5%, used space within 1% |
| Accept: numbers match `top` | the shares of the CPU are computed as `top` does and tested with known numbers; not compared with a running `top`, whose value belongs to another moment |
| Accept: fixtures of Debian, Alma and Alpine | `metrics/tests.rs`, `processes/tests.rs`; captured from containers of the three |
| Accept: polling adds under 1% CPU | measured in the Debian container: 5 ms of processor time per reading with disks, 2 ms without; every 2 s that is under 0.3% of one core. The SSH service itself is not counted |
| Spikes with programs and log, encrypted, without passwords | `tests/metrics.rs` |
| Programs: list, details, signal, priority, own connection protected | `tests/metrics.rs` on both servers |
| Ports with programs | `tests/metrics.rs` on both servers, through sudo |
| Charts, markers, fleet list, alert settings | `e2e/metrics.spec.ts` at four window sizes, screenshots looked at |

Also changed: tests that could fail on a busy computer. The databases of the test rig keep their data in memory, two tests wait
for a service instead of half a second, and the count of late frames runs alone.

Not verified: a real software RAID, a real out-of-memory kill, a kernel that is out of date (`needs-restarting`), notifications on
a real desktop, servers with hundreds of cores or disks.

## Milestone 8: Docker — done on Linux

Checked on 30 December 2026. Guide: `docs/guides/DOCKER.md`. The tests use a server with an engine of its own inside a container,
never the engine of the computer they run on.

| Item | Verified how |
|---|---|
| Containers: list, values, start, stop, delete, rename, limits, copy, log, shell | `tests/docker.rs` against Docker 29 |
| Stacks: find, start, one service, update, take down with volumes, check a file | `tests/docker.rs` |
| Images, volumes, networks, disk use, cleaning up | `tests/docker.rs` |
| Without the right to use Docker: a clear error, then sudo; read-only servers | `tests/docker.rs` |
| Podman: list and basic actions | `tests/docker.rs` |
| Log viewer: search, only matches, pause, time range, 5000 lines at most, server text shown as text | `e2e/docker.spec.ts`, `log-lines.test.ts` |
| All parts at four window sizes | `e2e/docker.spec.ts`; screenshots looked at for 800 and 1280 |

Also changed: tabs that do not fit are in a menu at the end of their row; what is typed while a terminal opens is no longer lost.

Not verified: a container killed for memory, Docker older than 29, `podman-compose`, private registries, saving a log through the
real file dialog.

---

## Milestone 9: Tunnels, database, backups — done on Linux

Checked on 30 December 2026. Guide: `docs/guides/DATABASES.md`.

| Item | Verified how |
|---|---|
| Tunnels in all three directions, only on `127.0.0.1`, count of connections, errors in words | `tests/tunnels.rs` against real SSH servers |
| They come back on the same port, start by themselves, and end after a refused login | `tests/tunnels.rs` |
| Databases are found as services and in containers; info; login by password, container or administrator | `tests/databases.rs`: MariaDB, MySQL 8.4, PostgreSQL 17 and 18 |
| Backup and restore, compressed and plain; a damaged file is refused; a failed backup keeps the older file | `tests/databases.rs` |
| Adminer: opened through the tunnel and logged in, closed to other machines, gone after closing, locking and a broken connection | `tests/databases.rs`, with Docker and with PHP |
| The Adminer window can call no command | test in `app/src-tauri/src/lib.rs` |
| Adminer asks no other website | the page in Chrome: one request without the script of the window, none with it |
| The tabs at four window sizes | `e2e/databases.spec.ts`; screenshots looked at for 800 and 1280 |

Checked again after VYRON learned to log in to Adminer itself (D-065): `tests/databases.rs` with the login of the server, of a
container and a saved one; and in the built app against a test server: opened without typing a login, asked once when none fits,
a table made in the window was in the database, closing the window ended Adminer on the server.

Not verified: downloads from the Adminer window; the download of the Adminer file on a
server with PHP only (the test puts the file there); the 30 idle minutes in real time (only the rule); MongoDB and Redis with
their own programs; databases larger than a few kilobytes.

---

## Milestone 10: Services, PM2, logs — done on Linux

Checked on 30 December 2026. Guide: `docs/guides/SERVICES.md`.

| Item | Verified how |
|---|---|
| systemd: list, start, stop, restart, reload, enable, disable, forget failures, unit file and drop-ins, timers | `tests/services.rs` against a server that runs systemd |
| Supervisor: refused without sudo, then list, stop, apply changed files, live log | `tests/services.rs` |
| PM2: list, restart, stop, delete, save, logs; looking at it does not start it; variables of programs are not read | `tests/services.rs` |
| OpenRC on Alpine: list, start, stop, enable, disable, script | `tests/services.rs` |
| Logs: follow through a rotation, end on the server when closed, sudo, journal by service and level, kernel, search in compressed versions, save, empty | `tests/services.rs` |
| The tabs at four window sizes | `e2e/services.spec.ts`; screenshots looked at for 800 and 1280 |

Not verified: init scripts without systemd or OpenRC (only the reading of their list, in a unit test); saving a log through the
real file dialog; journals of many gigabytes.

---

## Milestone 11: Web server, certificates, cron, firewall, updates, power, snippets — done on Linux

Checked on 30 December 2026. Guides: `docs/guides/SYSTEM.md`, `docs/guides/SNIPPETS.md`.

| Item | Verified how |
|---|---|
| nginx, Apache, Caddy, PHP-FPM, SSH server: list, test, reload, switch a site, whole configuration; a wrong one is not loaded | `tests/system.rs` against a server that runs systemd |
| Certificates: files, days left, what a site serves; a renewal is started | `tests/system.rs` |
| Cron: list, words, next runs, save, refused when changed meanwhile, run now | `tests/system.rs`, unit tests |
| Firewall: ufw and firewalld, status, add, delete, on, off; the SSH port stays open | `tests/system.rs` |
| Updates: list, refresh, automatic updates; shutting down | `tests/system.rs`; dnf and apk lists in unit tests |
| Snippets: placeholders, variables of servers, chosen files, sudo, quotes, two servers side by side | `tests/system.rs`, `e2e/system.spec.ts` |
| Saving a configuration tests it and puts the old one back | `tests/files.rs`, `e2e/system.spec.ts` |
| The screens at four window sizes | `e2e/system.spec.ts`; screenshots looked at for 800 and 1280 |

Found and corrected on the way: after saving a file, the editor lost the keyboard, so that typing went nowhere
(`e2e/system.spec.ts` now types after saving).

Not verified: a renewal that gets a real certificate; a real restart of a server (only the shutdown was run); updates of dnf and
apk on servers with pending ones; services that run old versions;
copying to the clipboard of the real app.

---

## Milestone 12: Researched additions — done on Linux

All 20 are built; see `FEATURES_ADDED.md`. Guides: `guides/SYSTEM.md`, `guides/FILES.md`, `guides/SERVICES.md`,
`guides/DATABASES.md`.

| Checked | How |
|---|---|
| Network tools, disks, users, login keys, check-up, fail2ban, name and time, access logs | `tests/tools.rs`, on Debian with systemd and on Alpine |
| Find and replace: hostile names, a file that changes in between, history | `tests/tools.rs`, on Debian and Alpine |
| Copy between servers: content, rights, links, changed and deleted files, a folder without rights | `tests/tools.rs`, Debian to Alpine and back |
| Redis | `tests/databases.rs`. MongoDB 8 by hand: with the login of its container, and with a wrong one |
| Screens at four sizes, questions, dialogs | `e2e/tools.spec.ts`, 13 tests; pictures looked at |

Not verified: changing the name of a server (containers do not allow it); ping and names of the internet (the test servers have
none); a wrong clock; denials of SELinux or AppArmor; a broken fstab; shrinking a large journal; copies of many gigabytes.

---

## Milestone 13: Polish — done on Linux, one budget missed

Checked on 30 December 2026. Guides: `docs/guides/KEYBOARD.md`, `docs/guides/TERMINAL.md`. Numbers: `docs/PERFORMANCE.md`.

| Item | Verified how |
|---|---|
| Palette for servers, paths, tabs, views, bookmarks, snippets; list of shortcuts | `e2e/polish.spec.ts` |
| First steps: shown once, can be shown again | `e2e/polish.spec.ts` |
| Terminal on this computer | unit tests of the core with a real shell; `e2e/polish.spec.ts` for the interface |
| Accessibility: every view against the rules of axe; contrast of 59 colour pairs | `e2e/polish.spec.ts`, `scripts` in `pnpm check` |
| Scaling of 150% and 200%, small windows | `e2e/polish.spec.ts` |
| Start, click, keystroke, listing, transfers, cost of the metrics | measured, see `PERFORMANCE.md` |
| Memory of the whole app under 250 MB | **missed**: 464 MB with one terminal. An empty page of the same web engine needs 122 MB here |
| The built app with a real test server | `scripts/desktop/server-check.sh`: host key, every view, edit and save, terminal; pictures looked at |

Found in the built app and corrected: an opened file did not get the keyboard, a path with a dot did not offer editing first, and
menus and tick boxes were drawn grey by the web engine.

---

## Milestone 14: Final gap check, packages, release, guides — done on Linux

Checked on 30 December 2026. Guide: `docs/guides/RELEASE.md`.

| Item | Verified how |
|---|---|
| Final comparison with other tools | `RESEARCH.md` |
| `.deb` 8.0 MB, `.rpm` 8.7 MB | built. The `.deb` was installed on a clean Ubuntu 22.04 |
| AppImage under the budget | **missed**: 86 MB from the build machine, 95 MB here, because it brings the web engine |
| Updater: signed, only when asked, off without a key | unit tests and `e2e/polish.spec.ts`; never with a real key |
| Workflows | run on Linux, Windows and macOS; a draft release with all installers |
| Known weaknesses of dependencies | `pnpm audit --prod` and `cargo audit`: none. Three packages of the desktop shell are no longer maintained (`zbus_names`, `zvariant`, `zvariant_derive`) |
| Guides, README with pictures | written; the commands in them were run on Linux |

---

## Unverified or unfinished (running list)

1. macOS and Windows: on build machines the checks pass, the app builds, starts and stays open for 15 seconds, and the
   installers are made (30 December 2026, version 0.1.0). Nobody has used the app there: windows, terminal, password store,
   dropping files, sleep, and the installers themselves are untested. The tests with real servers run on Linux only.
2. The desktop shell: runs on Linux in a container with a virtual screen; not yet on a real desktop.
3. The release workflow made one draft. Its `.deb` was installed and started on a clean Ubuntu 22.04; the `.rpm` and the
   AppImage were not tried.
4. Code signing: no certificates (owner). Builds will be unsigned.
5. Two budgets are missed: memory of the whole app and size of the AppImage (`PERFORMANCE.md`).
6. In the running app: locking by itself and on sleep, file pickers, dropping files, notifications, input methods, the clipboard.
7. Logins: SSH agent, a second factor after a key, old algorithms, import of a real `~/.ssh/config`.
8. Git: tokens at real hosts, submodules with content. Projects: the proposed commands with real frameworks.
9. The warnings of the systems about unsigned builds.
10. The updater with a real key: it is off until the owner makes one (`guides/RELEASE.md`).
11. Screen readers with a person who uses one. Rules and names are checked by a program only.
12. What each milestone lists under "Not verified".

Known limits:

- BusyBox `find` cannot search for names that are not valid text, and such names cannot be copied to another server.
- Terminals open again in their last folder only with bash and fish.
- When the app locks in the middle of a deploy, a pull that comes later in it fails.
- Alerts pause while the window is hidden.
