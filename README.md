<p align="center"><img src="brand/vyron-logo.png" alt="VYRON" width="480"></p>

A fast, light desktop app that manages many Linux servers over SSH: files and editor, terminal, git pulls with an account
picker, one-click deploys, live metrics, Docker, databases, services and logs.

Nothing is installed on your servers. Everything you save stays on your computer, encrypted. No account, no cloud, no telemetry.

| | |
|---|---|
| ![Overview of a server](docs/images/overview.png) | ![Choosing the account for a pull](docs/images/pull.png) |
| ![A project with its deploy](docs/images/project.png) | ![Containers and their log](docs/images/docker.png) |

The pictures show made-up servers.

**State:** built and tested on Linux. The Windows and macOS versions have not been run yet.
[docs/PROGRESS.md](docs/PROGRESS.md) lists exactly what is verified and what is not.

## Install

There is no public download yet. The release workflow makes these files; until it has run, [build VYRON yourself](#build-from-source).

The builds are **not signed**, so each system warns once. Compare the checksum of your download with `SHA256SUMS.txt` first.

| System | File | The warning, and how to go on |
|---|---|---|
| Windows 10 (1809+), 11 | `VYRON_…-setup.exe` or `.msi` | "Windows protected your PC": **More info**, then **Run anyway** |
| macOS 12+ | `VYRON_…_universal.dmg` | "VYRON was not opened": close it, open **System Settings → Privacy & Security**, then **Open Anyway** |
| Debian, Ubuntu 22.04+ | `VYRON_….deb` | None: `sudo apt install ./VYRON_*.deb` |
| Fedora, openSUSE | `VYRON-….rpm` | None: `sudo dnf install ./VYRON-*.rpm` |
| Other Linux | `VYRON_….AppImage` | None: `chmod +x VYRON_*.AppImage`, then start it |

The texts of the Windows and macOS warnings come from their documentation, not from a test.

## Quick start

1. **Add a server.** Press **Add server**, type its address and how you log in. VYRON shows the fingerprint of its host key
   before it connects for the first time. Compare it, then trust it.
2. **Pull.** Open **Files**, go to a folder with a git repository and press **Pull**. Choose the account: the token or key is
   used for this one command and never stored on the server.
3. **Deploy.** Open **Projects**, press **Add project** and choose the folder. VYRON looks at what is in it and proposes the commands. Check
   them, save, and press **Deploy**: pull, build, restart, health check. **Roll back** in its menu brings the last version back.

`Ctrl+K` finds everything. `?` shows all keys. More: [docs/README.md](docs/README.md).

## Build from source

You need git, Rust (stable), Node 24 and pnpm, and the libraries of your system:

| System | Also install |
|---|---|
| Debian, Ubuntu | `sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev` |
| macOS | `xcode-select --install` |
| Windows | "Desktop development with C++" from the Visual Studio Build Tools |

```sh
pnpm install
pnpm --dir app tauri build
```

The installers are in `target/release/bundle/`. Details, and a way without the Linux libraries: [docs/guides/SETUP.md](docs/guides/SETUP.md).

## Security in short

- Passwords, keys and tokens are in one encrypted file. Its key is in the keychain of your system or comes from your master password.
- Host keys are always checked. There is no switch to skip that. A changed key stops the connection.
- Secrets never appear in command lines, logs or files on the server, except a short-lived key folder for one git command.
- Tunnels listen on `127.0.0.1` only. Pages of servers cannot call the app.
- Deleting goes to a trash on the server first. On production servers you type the name before anything destructive.

All of it, with the limits: [docs/SECURITY.md](docs/SECURITY.md). Every command VYRON runs: [docs/REMOTE_COMMANDS.md](docs/REMOTE_COMMANDS.md).

## Questions

**Does it need anything on the server?** SSH and a normal shell. Git, Docker and the like only for the parts that use them.

**Which servers work?** Linux with GNU tools or BusyBox (tested: Debian 13 and Alpine).

**Do I need root?** No. What needs root uses `sudo`, and the app says so before.

**I forgot my master password.** It cannot be recovered. Delete `vault.bin` and start again, or import an export.

**Does it look for updates?** No. The updater is built in but switched off until there is a place for releases.

**What leaves my computer?** SSH to your servers. If you check a git token, one question to that git host.

## Not in this version

Ideas for later, none of them started: remote desktop and other protocols (RDP, VNC, Telnet, serial), automation of DNS, reverse
proxies and issuing certificates, mobile or hosted versions, cloud sync and teams, Kubernetes, managing Windows or macOS servers, a
light theme, ARM64 builds for Windows and Linux, checking that fail2ban watches the real SSH port.

## Licence

All rights reserved.
