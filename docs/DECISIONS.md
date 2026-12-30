# Decisions

Every decision that is not spelled out in the build brief is recorded here: what was chosen,
why, and what it replaces. Newest entries go at the bottom. Each new dependency is justified here too.

Format: **D-number — title** (date). *Context*, *Decision*, *Reason*, and *Consequences* when there are any.

---

## D-001 — The banned-words scan is a dependency-free Node script (2026-12-29)

- **Context:** The scan must run identically on Windows, macOS and Linux, locally and in CI, and must also read binary files (image metadata).
- **Decision:** `scripts/rule0-scan.mjs`, plain Node with no packages. The word list lives outside the repository at `~/.config/vyron-dev/rule0-words.txt` (override with `VYRON_RULE0_WORDS`). Hooks live in `scripts/hooks/` and are switched on with `git config core.hooksPath scripts/hooks`.
- **Reason:** `grep` word-boundary syntax differs between GNU and BSD; Node is already required for the UI, so nothing new has to be installed. Versioned hooks mean every clone gets the same checks after one command.
- **Consequences:** A machine without the word list cannot commit until it is set up (see `docs/guides/RULE0.md`). CI skips the scan with a warning when the secret is absent.

## D-002 — The committed logo has its metadata removed (2026-12-29)

- **Context:** The supplied logo PNG contained one non-image chunk (about 21 KB of embedded metadata) that fails the banned-words scan.
- **Decision:** `brand/vyron-logo.png` is the supplied image rewritten by `scripts/brand/strip-png-metadata.mjs`, which keeps only the chunks needed to draw the picture.
- **Reason:** The rule covers metadata embedded in assets. The picture itself must not change.
- **Verification:** SHA-256 over the image header and pixel data is identical before and after (`68c4632a…ef03fb71`); the scan failed on the original and passes on the committed file.
- **Consequences:** `brand/vyron-logo.png` is now the only copy in the project. The originally supplied file was never tracked and was deleted from the working folder at the owner's request once this copy was verified; its name stays in `.git/info/exclude` so it cannot be added by accident.

## D-003 — The mark is traced by hand from measurements (2026-12-29)

- **Context:** The brief asks for a faithful vector trace of the mark (the V and the terminal frame, without the wordmark). No tracing tool is installed on the build machine, and automatic colour tracers turn the smooth gradients into bands.
- **Decision:** `brand/vyron-mark.svg` is written by hand. Edge positions, corner radii and gradient stops were measured from the pixels of `brand/vyron-logo.png`; the SVG keeps the logo's pixel coordinates so it can be re-checked.
- **Left out on purpose:** the soft outer glow of the raster logo. It is a blur effect, not a shape; it would blur the mark at small sizes. The app adds glow with CSS where the design calls for it.
- **Verification:** rendered at 2x next to the same crop of the logo and compared by eye and by pixel difference (mean absolute difference 6.2 of 255 per channel, the glow included). Method in `docs/guides/BRAND.md`.

## D-004 — Repository tooling scripts are Node `.mjs` files without dependencies (2026-12-29)

- **Context:** Helper scripts (scan, brand tools, contrast check) must run on all three desktop systems.
- **Decision:** Write them as Node ES modules that use only the standard library. No shell-only or Python-only tooling in the repository.
- **Reason:** One runtime that every contributor and every CI runner already has.

## D-005 — The test rig drives the `docker` command directly (2026-12-29)

- **Decision:** `vyron-testkit` uses only the standard library and the `docker` command; no container library.
- **Reason:** no extra dependencies, and holding the container's standard input gives clean-up even after a crash.

## D-006 — The desktop shell can be built in a container (2026-12-29)

- **Context:** the build machine lacks the GUI libraries and installing them needs the owner's password.
- **Decision:** `scripts/desktop/` builds, tests and launches the Linux app in a container.
- **Consequences:** packages built there need a recent glibc (Debian 13). Release packages are built on Ubuntu 22.04 by the release workflow.

## D-007 — Interface tooling choices (2026-12-29)

- TypeScript is pinned to 6.0.x: the lint tooling does not support 7 yet.
- Component tests use happy-dom: current jsdom needs a newer Node than the one installed.
- `pnpm` is the package manager. The updater plugin is not registered, because it fails at start-up without a public key.
- Styles allow `'unsafe-inline'` in the security policy because the editor and terminal libraries insert style elements. Scripts do not.

## D-008 — Extra colour tokens (2026-12-29)

- **Context:** the brief's accent `#5B38FC` is too dark for text on the dark surfaces.
- **Decision:** `--accent-text` for accent-coloured text, plus tinted status surfaces and the terminal palette. The brief's own tokens are unchanged.
- **Verification:** `scripts/check-contrast.mjs`, 59 pairs at 4.5:1 or better.

## D-009 — Vault format and dependencies (2026-12-29)

- **Decision:** one header plus one encrypted block (`vault/crypto.rs`). The backup is always written with the current key.
- **Reason:** with an older key, the previous master password would keep opening the backup.
- **Alternatives considered:** a separate key file wrapped by the password (more files that must stay consistent).
- **Dependencies added:** `argon2`, `chacha20poly1305` (named by the brief's design), `zeroize` (wipes keys), `getrandom`
  (random numbers of the system), `keyring` (the three system keychains), `serde_json` (content format), `tempfile` (tests only).

## D-010 — Sleep is noticed by a gap in the clock (2026-12-29)

- **Decision:** a timer runs every 5 seconds; a gap of more than 30 seconds means the computer slept.
- **Reason:** the same code works on all three systems, without a system-specific sleep notification.
- **Consequences:** the lock happens just after waking, within 5 seconds, not before sleeping.

## D-011 — Commands are built from literals and quoted values only (2026-12-29)

- **Decision:** `ssh::Script` accepts text only as `&'static str` and everything else through the one quoting function.
  Values are bytes, because file names on Linux need not be valid text.
- **Reason:** joining user input into a command by accident does not compile.
- **Exception:** `Script::written_by_user`, for project commands and snippets, which are the user's own scripts.

## D-012 — The sudo password is checked once before it is used (2026-12-29)

- **Context:** `sudo -S` reads up to three passwords from its input. A wrong saved password followed by the script would
  count as three failed logins, and servers with a login-failure limit would lock the account.
- **Decision:** `sudo -v` gets the password alone first. Only then the script is sent, behind a marker line, because `sudo`
  may not read the password a second time.
- **Verification:** the log of `sudo` on the test server shows one attempt.

## D-013 — SSH-RSA with SHA-1 needs the legacy switch (2026-12-29)

- **Context:** the SSH library offers it for host keys by default.
- **Decision:** removed from the defaults; only servers with "allow legacy algorithms" get it.
- **Not verified:** the legacy mode itself. The test rig has no server that old.

## D-014 — Dependencies for SSH (2026-12-29)

`russh` (SSH, named by the brief), `tokio` and `tokio-util` (needed by it; cancelling), `uuid` (ids of saved servers),
`proptest` (tests only: random values through the quoting function).

## D-015 — One entrance for requests about servers (2026-12-30)

- **Decision:** the interface sends every request through one command, `core_call(area, server, request)`. Each area has a
  typed list of requests in the core, and every request says whether it changes the server.
- **Reason:** the locked vault, the read-only lock and the activity log are checked in one place and cannot be forgotten.
  Everything can be tested without the desktop shell. The vault and settings keep their own commands.
- **Consequences:** only the main window may call it, as before (tested).

## D-016 — Secrets are shown to the interface as `true` (2026-12-30)

- **Decision:** saved objects are sent with `true` in place of every secret; `true` sent back keeps the saved one.
- **Verification:** a test fills every secret field and searches the result.

## D-017 — Locking keeps connections open (2026-12-30)

- **Decision:** locking the vault refuses every request but does not cut connections; typed `sudo` passwords are forgotten.
- **Reason:** a running deploy must not die because the user went for coffee.
- **Consequences:** while connected, the login of that server stays in memory, so that a lost connection can be repaired.

## D-018 — Repeated commands are logged once per connection (2026-12-30)

- **Context:** the brief wants every command in the activity log; metrics run every two seconds.
- **Decision:** commands that VYRON repeats by itself are logged the first time per connection.

## D-019 — `rusqlite` (2026-12-30)

Named by the brief, with SQLite built in, for `history.sqlite`.

## D-020 — File names travel as text with escaped bytes (2026-12-30)

- **Context:** names on Linux are bytes; the interface and JSON use text.
- **Decision:** a byte that is not valid text becomes a character of a private range (U+EF80 to U+EFFF) and comes back as the
  same byte. Tested with random bytes.

## D-021 — Root files through a second file service (2026-12-30)

- **Decision:** "with sudo" starts the server's own `sftp-server` through `sudo`, with the password on standard input.
- **Reason:** listing, uploads and downloads then work the same as for the normal user, without copies in `/tmp`.

## D-022 — Transfers keep the change time of files (2026-12-30)

- **Reason:** "replace if newer" is only meaningful when times are kept. Rights are kept too; a replaced file keeps its own
  rights and owner.

## D-023 — Dependencies of milestone 3 (2026-12-30)

- `russh-sftp` (named by the brief; with `raw-string`, or strange names break), `sha2` (checksums), `base64` (images,
  keys), `futures-util` (many files at once; already used by others).
- CodeMirror packages, one per language, each loaded when a file needs it. Named by the brief.

## D-024 — Terminals are refused on read-only servers (2026-12-30)

- **Reason:** nobody can know what will be typed, and "read-only" promises that nothing changes.

## D-025 — Terminal output waits for the interface (2026-12-30)

- **Context:** the SSH library reads one connection in one loop. A channel nobody reads stops the whole connection.
- **Decision:** output is always read, up to 4 MB ahead of what the interface has shown. Only then reading stops.

## D-026 — Terminal packages (2026-12-30)

- `@xterm/xterm` with its fit, search, web-links, webgl and unicode11 add-ons, as the brief names them. They load with the
  first terminal. When a graphics driver is missing, the normal drawing is used.

## D-027 — Credentials for one git command (2026-12-30)

- **Token:** as the brief describes, with three additions. The helper answers only for the host of the account. The rewrite
  uses the real start of the remote address, so other users and ports work as well. Git's background maintenance is off for
  that command, because it would keep the token in its environment afterwards.
- **Key:** a folder in memory that is removed by a trap. Agent forwarding was considered: it would put the agent within reach of
  every process of that user while git runs, and needs `AllowAgentForwarding` on the server.
- **A key's passphrase** is used in VYRON; the server gets the opened key for the length of the command.
- **A password inside the remote address** is not overridden silently. VYRON refuses and offers to remove it.

## D-028 — `reqwest` (2026-12-30)

Only to ask a git host who a token belongs to. Redirects are not followed, so the token cannot travel to another host.
TLS uses the certificates of the operating system.

## D-029 — "What now" after a failure goes through the account list again (2026-12-30)

- **Reason:** the brief asks for the account at every network action. The last account is already chosen, so it costs one key.

## D-030 — Rolling back moves the branch (2026-12-30)

- **Decision:** `git reset --hard` to the older commit instead of checking it out without a branch.
- **Reason:** the next deploy pulls as always. The price, losing changes that are not committed, is said before the name is typed.

## D-031 — Commands that follow a log are not runs (2026-12-30)

- **Reason:** `pm2 logs` never ends. It would block every deploy and fill the history.

## D-032 — What is typed between two commands is dropped (2026-12-30)

- **Reason:** a key pressed during a pull could answer a question of the migration after it.

## D-033 — The project's branch is checked, not switched (2026-12-30)

- **Reason:** somebody left another branch there for a reason. Switching could fail half way or hide their work.

## D-034 — uPlot for charts (2026-12-30)

- **Decision:** `uplot` 1.6.32, as the brief names it. No further packages come with it.
- **Colours:** `--chart-1` and `--chart-2`, checked for colour blindness against the panel colour.

## D-035 — Programs are read from `/proc`, not from `ps` (2026-12-30)

- **Reason:** `ps` shows the average since the start of a program, BusyBox has other options, and minimal systems have no `ps` at all.
  VYRON compares two readings, as `top` does.

## D-036 — The interface sets the pace of readings (2026-12-30)

- **Decision:** the core reads when asked and has no timer of its own.
- **Reason:** nothing is read while the window is hidden or VYRON is locked, without a second rule for it. Alerts therefore pause
  too; the guide says so.
- These requests do not count as activity of the user, or the app would never lock.

## D-037 — A spike is an alert (2026-12-30)

- **Decision:** one mechanism with the limits of the brief (90%, three samples, disks at once) as its defaults.

## D-038 — The test engine runs inside a container (2026-12-30)

- **Brief:** the test server uses the Docker engine of the host.
- **Decision:** a privileged container with its own engine.
- **Reason:** the tests delete and prune. On the engine of the host that could reach containers of the developer.

## D-039 — Sudo for Docker is chosen, not assumed (2026-12-30)

- **Decision:** VYRON first tries without. When Docker refuses, a button offers sudo; the choice holds until VYRON closes.
- **Reason:** sudo is only used for what the user asked for.

## D-040 — Values of variables are hidden (2026-12-30)

- **Reason:** passwords are often given to containers as variables. **Show values** shows them; they are not written down.

## D-041 — A log keeps 5000 lines (2026-12-30)

- **Reason:** a busy log would fill the memory. **Save** writes the whole log to a file without going through the window.

## D-042 — No removal of limits (2026-12-30)

- **Reason:** `docker update` can lower or raise a memory limit but not take it away. The form says so instead of failing.

## D-043 — Adminer has a fixed version (2026-12-30)

- **Decision:** 6.3.4, by image tag, or as a file compared with its SHA-256. Its question for newer versions is switched off.
- **Reason:** what runs beside a database should not change without a new version of VYRON, and VYRON makes no network call that
  is not described.

## D-044 — The port of Adminer is checked in `/proc` (2026-12-30)

- **Brief:** `ss -ltn`.
- **Decision:** the script reads `/proc/net/tcp` and `/proc/net/tcp6`.
- **Reason:** small systems have no `ss`. The content is the same.

## D-045 — No Adminer on read-only servers (2026-12-30)

- **Reason:** VYRON cannot see or stop what is changed inside it.

## D-046 — A PostgreSQL restore is one transaction (2026-12-30)

- **Decision:** `BEGIN` first, `COMMIT` only after the whole file has arrived. MySQL has no such thing for tables; the question
  before the restore says so.

## D-047 — Locking stops Adminer, not tunnels (2026-12-30)

- **Reason:** Adminer shows data. A tunnel is used by other programs, which would break when the user leaves the desk.

## D-048 — systemd in tests without a privileged container (2026-12-30)

- **Decision:** the test server gets its own, writable cgroup tree and temporary folders, nothing more.
- **Reason:** a privileged container could change the computer the tests run on.

## D-049 — Looking at PM2 does not start it (2026-12-30)

- **Decision:** without a running PM2 the list is empty.
- **Reason:** every `pm2` command starts its background program when there is none. Looking must not change the server.

## D-050 — Sudo for a log is offered, not taken (2026-12-30)

- **Decision:** a log is read as the user first. When the server refuses or says that lines are hidden, a button reads it with
  sudo. Files in the usual places that the user cannot read are marked "uses sudo" before they are opened.

## D-051 — A failed test after saving brings the old file back (2026-12-30)

- **Decision:** saving a configuration of a web server, PHP-FPM or SSH runs its test at once. **Save anyway** skips it.
- **Reason:** a broken file does no harm until the next restart, and that may come at night.

## D-052 — Variables stand outside quotes in snippets (2026-12-30)

- **Decision:** a placeholder inside quotes is refused when the snippet runs.
- **Reason:** VYRON quotes each value itself. Inside other quotes that would break the command or let the value run as one.

## D-053 — Snippets have no "ask first" switch (2026-12-30)

- **Decision:** the dialog with the command, the values and the servers always comes first; it names production servers.
- **Reason:** a second question after it would only be clicked away.

## D-054 — Updates run in a terminal (2026-12-30)

- **Decision:** the command is typed into a new terminal instead of running unseen.
- **Reason:** package managers ask questions, for example about changed configuration files.

## D-055 — Copies between servers do not use rsync (2026-12-30)

- **Brief:** copy and sync between servers, with `rsync` where possible.
- **Decision:** VYRON compares lists of both sides (size and time) and sends a `tar` stream through this computer.
- **Reason:** `rsync` between two servers needs a login of one on the other. That would put a key on a server, or forward one.
  This way also works where `rsync` is not installed.
- **Price:** a changed large file is sent as a whole.

## D-056 — System files open with sudo from the pages that name them (2026-12-30)

- **Decision:** **Edit** on the pages under More, and in a service, opens the file with sudo when the user is not root. The editor
  says "with sudo".
- **Reason:** without it the file can be read but not saved, and its test cannot run.

## D-057 — Find and replace takes the text as it is (2026-12-30)

- **Decision:** no patterns. Every change is shown before it is made.
- **Reason:** `grep`, `sed` and VYRON would each read a pattern a little differently, and the preview could then lie.

## D-058 — No repair button in the check-up (2026-12-30)

- **Decision:** the check-up explains and leads to the right place, it changes nothing.
- **Reason:** switching off passwords or closing ports with one click can lock the owner out.

## D-059 — The local shell uses `portable-pty` (2026-12-30)

- **Decision:** a terminal on this computer uses `portable-pty` 0.9.
- **Reason:** it covers Linux, macOS and the ConPTY of Windows. Writing that ourselves needs unsafe code, which the project forbids.
- **Note:** inside an AppImage, the variables that point to the libraries of the AppImage are taken out, or programs would break.

## D-060 — `@axe-core/playwright` for tests (2026-12-30)

- **Decision:** a development dependency that checks every view for accessibility. It is not part of the app.

## D-061 — Uploads use packets of 128 KB (2026-12-30)

- **Decision:** 16 writes of 128 KB at a time instead of 64 of 32 KB. The amount on the way stays 2 MB.
- **Reason:** uploads reached 59 to 65% of `scp`; now about 82%. OpenSSH accepts 256 KB in all versions.
- **Risk:** a different SFTP server without the `limits` extension may refuse them. None was tested.

## D-062 — The updater exists but has no key (2026-12-30)

- **Decision:** `tauri-plugin-updater` starts only when `tauri.conf.json` has a public key and an address.
- **Reason:** the brief asks for it wired but disabled. Without both, no request can happen.

## D-063 — The first steps are a bar, not a dialog (2026-12-30)

- **Decision:** a bar above the dock names the next of three steps. A step is done when the thing exists.
- **Reason:** a dialog would stand in front of what it explains.

## D-064 — macOS builds are signed ad hoc (2026-12-30)

- **Decision:** `signingIdentity: "-"` until there is a certificate; the workflow checks the result.
- **Reason:** macOS calls a downloaded app with an incomplete signature "damaged" and offers no way to open it.

## D-065 — VYRON logs in to Adminer itself (2026-12-30)

- **Decision:** the core fills in the login form of Adminer through the tunnel and gives the window only the cookies of the
  session. It uses the saved login of the database, then that of the container, and for a database of the server itself the user
  and password of the server. Only when none fits does VYRON ask, once.
- **Reason:** the owner wants to open a database and edit it without logging in twice. The brief had the password typed into
  Adminer; its rules stay: no password in an address, and none sent to the interface.
- **Limits:** the login of the server is tried only on the server it belongs to, and only at a database on the loopback address.
  A login with a key has no password to try. Adminer refuses empty passwords.
