# Security

How VYRON protects what you save. Extended by every milestone that adds something to protect.

## Report a problem

Found a way around something described here? Write to [harshvirat894@gmail.com](mailto:harshvirat894@gmail.com) and not in a public
issue or on Discord, so that it can be fixed first. Say which version and system you use and how to repeat it. Never send real
passwords or keys.

## The vault

Everything you save is in one encrypted file in the app data folder (Linux: `~/.local/share/app.vyron.desktop/`):

| File | What it is |
|---|---|
| `vault.bin` | The vault |
| `vault.bak` | The vault before the last change; used by itself when `vault.bin` is damaged, with a message |

- Encryption: XChaCha20-Poly1305 with a new random nonce for every write. The header is authenticated too, so changing
  any byte of the file makes it unreadable instead of silently different.
- Both files are readable only by your user (mode 0600 on Linux and macOS).
- Writing goes through a temporary file, a flush to disk and a rename, so a crash leaves the old or the new file.

### Where the key is

| Mode | Key | Protects against |
|---|---|---|
| System keychain (default) | 32 random bytes in the keychain of the operating system | Someone who copies the files or the disk |
| App lock | Derived from your master password with Argon2id (64 MiB, 3 passes); stored nowhere | Also someone who uses your unlocked computer |

Without a usable keychain, app lock is required. **A forgotten master password cannot be recovered.**

Changing the password re-encrypts the backup as well; an old password opens neither file.

### Locking

VYRON locks after 15 minutes without input and after the computer slept (both adjustable in Settings), and with
Ctrl+Shift+L. Locking removes the key and the content from the core, and the interface is closed.

### Limits, stated plainly

- While the vault is open its content is in memory. A program running as your user can read that memory.
- The key is wiped from memory when the vault locks. Passwords typed into the interface are cleared from the form, but
  the web engine may keep copies until it frees them.
- Copies you make of `vault.bin` before a password change still open with the old password.

## Export and import

An export is the whole configuration, secrets included, encrypted the same way with a password you choose for it.
Importing replaces the content of your vault; your own app lock stays as it is.

## Git accounts

A token or key is used for one command and never stored on a server:

- It travels inside the script on standard input, never as an argument.
- A token exists only in the environment of that one git command. The credential helpers of the server are switched off for it.
- A key is written to a folder in memory that only your user can read, and removed when the command ends. If a server has
  neither `$XDG_RUNTIME_DIR` nor `/dev/shm`, `/tmp` is used.
- The activity log records the command and the name of the account.

Limit: while the command runs, `root` on the server could read the token or key. Hooks of the repository run with it too. Use
tokens that can only read.

## Who may call the core

Only the window `main` ([ARCHITECTURE.md](ARCHITECTURE.md)).

## Tunnels and databases

- Ports that VYRON opens on this computer listen on `127.0.0.1` only.
- The window of Adminer shows a page of the server. It may call no command of VYRON, cannot leave its address, opens no other
  window and keeps its cookies only while it is open.
- Adminer listens on `127.0.0.1` of the server. While its window is open, other users **of that server** can reach its login page;
  they still need the password of the database.
- VYRON logs in to Adminer from the core. The password goes through the SSH tunnel to Adminer on the server; the window and the
  interface get only the cookies of that session, and the session ends with Adminer.
- For a database on the server itself without a login of its own, the user and password of the server are tried. They are sent to
  no other machine and to no container.
- Passwords of databases are in the vault. On the server they are only in the environment of the program that needs them.

## Changes to the system

- The firewall is not switched on without a rule for SSH, and the port you are connected through cannot be closed. The core
  checks this, not only the interface.
- A configuration that fails the test of its program is not loaded, and saving it brings the old one back.
- Restarting and shutting down need the name of the server, typed, whatever the settings say.
- Each value of a snippet is quoted as one word. Values are not logged. While the command runs, others on the server may see them
  in the list of programs: use the vault and the environment of your app for real secrets.

- System files opened from the pages under **More** are read and written with sudo. The editor says so.
- Copying between two servers goes through this computer. No server gets a login of the other.

## This computer

- A terminal on this computer runs as your user, like any other terminal program. It opens only while the vault is open.
- The updater is switched off. With a key and an address ([guides/RELEASE.md](guides/RELEASE.md)) it asks only when you click, and
  installs nothing whose signature does not match.

## How this is tested

| Claim | Test |
|---|---|
| A wrong password never opens the vault | `only_the_right_password_opens_it` |
| Nothing readable on disk | `nothing_readable_reaches_the_disk`; also `launch-check.sh` against the real app |
| Any changed byte is noticed | `any_changed_byte_is_noticed` |
| A damaged vault falls back to the backup | `a_damaged_vault_is_repaired_from_its_backup` |
| The real Linux keychain keeps the key | `node scripts/desktop/run.mjs dbus-run-session scripts/desktop/keychain-check.sh` |
