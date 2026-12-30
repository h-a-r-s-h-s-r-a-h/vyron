<p align="center"><img src="brand/vyron-logo.png" alt="VYRON" width="480"></p>

<p align="center">
  <a href="#download">Download</a> ·
  <a href="#documentation">Documentation</a> ·
  <a href="https://discord.gg/pJyRcQwfP">Discord</a> ·
  <a href="LICENSE">MIT licence</a>
</p>

A fast, light desktop app that manages many Linux servers over SSH: files and editor, terminal, git pulls with an account
picker, one-click deploys, live metrics, Docker, databases, services and logs.

Nothing is installed on your servers. Everything you save stays on your computer, encrypted. No account, no cloud, no telemetry.

| | |
|---|---|
| ![Overview of a server](docs/images/overview.png) | ![Choosing the account for a pull](docs/images/pull.png) |
| ![A project with its deploy](docs/images/project.png) | ![Containers and their log](docs/images/docker.png) |

The pictures show made-up servers.

**State: beta.** Tested on Linux. On Windows and macOS the checks pass and the app starts on build machines, but it has hardly been
used by hand there. No independent expert has reviewed its security. Try it with a less important server first.
[docs/PROGRESS.md](docs/PROGRESS.md) lists exactly what is verified and what is not.

## Download

| System | File |
|---|---|
| Windows 10 (1809+), 11 | [VYRON_0.1.0_x64-setup.exe](https://github.com/h-a-r-s-h-s-r-a-h/vyron/releases/download/v0.1.0/VYRON_0.1.0_x64-setup.exe), or the [.msi](https://github.com/h-a-r-s-h-s-r-a-h/vyron/releases/download/v0.1.0/VYRON_0.1.0_x64_en-US.msi) |
| macOS 12+, Intel and Apple chips | [VYRON_0.1.0_universal.dmg](https://github.com/h-a-r-s-h-s-r-a-h/vyron/releases/download/v0.1.0/VYRON_0.1.0_universal.dmg) |
| Ubuntu 22.04+, Debian, Pop!_OS, Mint | [VYRON_0.1.0_amd64.deb](https://github.com/h-a-r-s-h-s-r-a-h/vyron/releases/download/v0.1.0/VYRON_0.1.0_amd64.deb) |
| Fedora, openSUSE | [VYRON-0.1.0-1.x86_64.rpm](https://github.com/h-a-r-s-h-s-r-a-h/vyron/releases/download/v0.1.0/VYRON-0.1.0-1.x86_64.rpm) |
| Other Linux | [VYRON_0.1.0_amd64.AppImage](https://github.com/h-a-r-s-h-s-r-a-h/vyron/releases/download/v0.1.0/VYRON_0.1.0_amd64.AppImage) |

All versions: [releases](https://github.com/h-a-r-s-h-s-r-a-h/vyron/releases). Next to the files is [SHA256SUMS.txt](https://github.com/h-a-r-s-h-s-r-a-h/vyron/releases/download/v0.1.0/SHA256SUMS.txt), to check that a
download is complete and unchanged.

## Install

The builds are **not signed** yet, so Windows and macOS warn the first time. The commands below expect the file in your
Downloads folder.

### Windows

1. Double-click `VYRON_0.1.0_x64-setup.exe`.
2. If "Windows protected your PC" appears, press **More info**, then **Run anyway**.
3. Follow the installer, then open **VYRON** from the Start menu.

The same in PowerShell, with the checksum to compare:

```powershell
cd ~\Downloads
Get-FileHash .\VYRON_0.1.0_x64-setup.exe
.\VYRON_0.1.0_x64-setup.exe
```

Remove it: **Settings → Apps → Installed apps → VYRON → Uninstall**.

### macOS

1. Open `VYRON_0.1.0_universal.dmg` and drag **VYRON** onto **Applications**.
2. Open **VYRON** from Applications. If macOS says it was not opened, close the message.
3. Open **System Settings → Privacy & Security**, scroll down, press **Open Anyway** and confirm.

The same in Terminal, with the checksum to compare. Step 3 is still needed:

```sh
cd ~/Downloads
shasum -a 256 VYRON_0.1.0_universal.dmg
hdiutil attach VYRON_0.1.0_universal.dmg -mountpoint /tmp/vyron
cp -R /tmp/vyron/VYRON.app /Applications/
hdiutil detach /tmp/vyron
open /Applications/VYRON.app
```

Remove it: drag **VYRON** from Applications to the Trash.

### Ubuntu, Debian, Pop!_OS, Mint

```sh
cd ~/Downloads
sha256sum VYRON_0.1.0_amd64.deb
sudo apt install ./VYRON_0.1.0_amd64.deb
```

Use `apt` and not `dpkg -i`: only `apt` also installs what VYRON needs. If you used `dpkg` already and VYRON does not open, run
`sudo apt --fix-broken install`.

Remove it: `sudo apt remove vyron`

### Fedora, openSUSE

```sh
cd ~/Downloads
sudo dnf install ./VYRON-0.1.0-1.x86_64.rpm      # Fedora
sudo zypper install ./VYRON-0.1.0-1.x86_64.rpm   # openSUSE
```

Remove it: `sudo dnf remove vyron` or `sudo zypper remove vyron`

### Other Linux

```sh
cd ~/Downloads
chmod +x VYRON_0.1.0_amd64.AppImage
./VYRON_0.1.0_amd64.AppImage
```

Remove it: delete the file.

### What has been tried

The `.deb` was installed and started on Ubuntu 22.04, and is used on Pop!_OS 26.04. The other files are built by the same release but nobody has
installed them yet; the steps for them follow the documentation of each system. Tell us how it went on
[Discord](https://discord.gg/pJyRcQwfP).

## Quick start

1. **Add a server.** Press **Add server**, type its address and how you log in. VYRON shows the fingerprint of its host key
   before it connects for the first time. Compare it, then trust it.
2. **Pull.** Open **Files**, go to a folder with a git repository and press **Pull**. Choose the account: the token or key is
   used for this one command and never stored on the server.
3. **Deploy.** Open **Projects**, press **Add project** and choose the folder. VYRON looks at what is in it and proposes the commands. Check
   them, save, and press **Deploy**: pull, build, restart, health check. **Roll back** in its menu brings the last version back.

`Ctrl+K` finds everything. `?` shows all keys.

## Documentation

Everything is explained step by step: **[all documents](docs/README.md)**.

| I want to … | Guide |
|---|---|
| add servers, import them, log in with a key | [Servers](docs/guides/SERVERS.md) |
| browse, edit, upload and download files | [Files](docs/guides/FILES.md) |
| work in terminals | [Terminal](docs/guides/TERMINAL.md) |
| pull, switch branches, add git accounts | [Git](docs/guides/GIT.md) |
| create a project, deploy, go back | [Projects](docs/guides/PROJECTS.md) |
| look into a database, back it up, open a tunnel | [Databases](docs/guides/DATABASES.md) |
| work with containers and stacks | [Docker](docs/guides/DOCKER.md) |
| watch a server, find what uses a port | [Monitoring](docs/guides/MONITORING.md) |
| start and stop services, read logs | [Services](docs/guides/SERVICES.md) |
| change a web server, certificates, cron, the firewall | [System](docs/guides/SYSTEM.md) |
| run saved commands on several servers | [Snippets](docs/guides/SNIPPETS.md) |
| set a master password, back up, change computers | [Vault](docs/guides/VAULT.md) |
| use the keyboard | [Keyboard](docs/guides/KEYBOARD.md) |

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

**Does it look for updates?** No. The updater is built in but switched off. New versions are on the [releases](https://github.com/h-a-r-s-h-s-r-a-h/vyron/releases) page.

**What leaves my computer?** SSH to your servers. If you check a git token, one question to that git host.

## Not in this version

Ideas for later, none of them started: remote desktop and other protocols (RDP, VNC, Telnet, serial), automation of DNS, reverse
proxies and issuing certificates, mobile or hosted versions, cloud sync and teams, Kubernetes, managing Windows or macOS servers, a
light theme, ARM64 builds for Windows and Linux, checking that fail2ban watches the real SSH port.

## Help and contact

- Questions and ideas: [Discord](https://discord.gg/pJyRcQwfP)
- Something is broken: [open an issue](https://github.com/h-a-r-s-h-s-r-a-h/vyron/issues). Leave out passwords, keys and addresses of your servers.
- A security problem: write to [harshvirat894@gmail.com](mailto:harshvirat894@gmail.com), not in public.

VYRON is made by Harsh.

## Licence

[MIT](LICENSE). The bundled fonts, Inter and JetBrains Mono, have the SIL Open Font License.
