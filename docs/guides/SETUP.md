# Set up a machine to build VYRON

Follow section 1 for your system, then section 2.

## 1. Tools

Everyone needs: **git**, **Rust** (stable, from <https://rustup.rs>), **Node 24 or newer**, and
**pnpm** (`npm install -g pnpm@11.22.0`). **Docker** is needed for the test rig (`TEST_RIG.md`).

### Linux (Debian, Ubuntu and relatives)

```sh
sudo apt update
sudo apt install -y libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev \
  libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

No administrator password at hand? Skip this. The desktop shell can be built in a container instead (section 3).

### macOS (untested)

`xcode-select --install`. For a universal build also: `rustup target add aarch64-apple-darwin x86_64-apple-darwin`.

### Windows (untested)

Install "Desktop development with C++" from the Visual Studio Build Tools. WebView2 is part of Windows 10 (1809+) and 11.

## 2. The project

```sh
git config core.hooksPath scripts/hooks    # once per clone: switches on the commit checks
pnpm install
pnpm check:quick
```

Set up the banned-words list as described in [RULE0.md](RULE0.md); without it you cannot commit.

Start the app:

```sh
pnpm dev      # the real desktop app, reloads when you edit the interface
```

## 3. Linux without the GUI libraries

`scripts/desktop/run.mjs` runs any command in a container that has them:

```sh
node scripts/desktop/run.mjs cargo test -p vyron-app
node scripts/desktop/run.mjs pnpm --dir app tauri build --bundles deb,rpm,appimage
```

Packages appear in `target/desktop/release/bundle/`. To see the built app run on a virtual screen:

```sh
node scripts/desktop/run.mjs xvfb-run -a -s "-screen 0 1280x800x24" dbus-run-session \
  scripts/desktop/launch-check.sh target/desktop/release/vyron-app target/desktop/launch
```

It saves `home.png` and `about.png` in `target/desktop/launch/`.
`pnpm check` uses the container by itself when the libraries are missing.
