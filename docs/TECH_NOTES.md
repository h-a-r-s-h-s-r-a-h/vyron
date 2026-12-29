# Technology notes: verified versions and APIs

Checked on **29 December 2026** against the registries (crates.io, npm), docs.rs, the published
package sources and the official documentation sites. Nothing here comes from memory.
Where something could not be confirmed from a primary source it is marked **unverified**.

Rule: use the latest **stable** release of every dependency. Never an alpha, beta or release candidate.
Re-check this file whenever a dependency is upgraded, and update it in the same commit.

## 1. Things that differ from what older tutorials say

Read these first. Each one cost someone a day at some point.

1. **Every custom Tauri command is callable from every local window by default.** To restrict commands
   to the main window you must list them with `tauri_build::AppManifest::commands` in `build.rs` and then
   grant them per window in a capability file. Remote pages are blocked from custom commands only from
   tauri 2.12.0 onwards, so the minimum Tauri version for VYRON is **2.12**.
2. **`Channel<Vec<u8>>` sends a JSON array of numbers.** For binary data (terminal output) use
   `Channel<InvokeResponseBody>` and `channel.send(InvokeResponseBody::Raw(bytes))`; JavaScript receives an `ArrayBuffer`.
3. **`npm install typescript` now installs 7.x**, which the lint tooling does not accept yet. VYRON pins `typescript ~6.0.3`.
4. **jsdom 31 needs Node ≥ 24.15** (or 22.22.2+, or 26+). Use `happy-dom` for component tests, or upgrade Node.
5. **russh changed a lot**: there is no separate `russh-keys` crate any more (use `russh::keys`);
   `client::Config` cannot be built with struct-literal syntax; handlers use plain `async fn`;
   turning off default features drops most algorithms; `nodelay` defaults to `false`.
6. **russh-sftp 4** pipelines 16 requests and has a 10 s per-request timeout that breaks healthy transfers on slow links. Raise it.
7. **The effective minimum Rust version is 1.94** (set by two Tauri plugins, not by Tauri itself).
8. **keyring 4** has a single default feature; the per-OS feature flags of 3.x are gone.
9. **Tauri CSP**: `ipc:` sources are not added for you, and Tauri's nonce injection makes `'unsafe-inline'` styles ineffective
   unless style-src modification is switched off. This shows up only in release builds.
10. **The updater plugin fails at start-up without a public key.** To ship with updates off, do not register it.
11. **Renamed or removed packages**: `lucide-svelte` → `@lucide/svelte`; `xterm` → `@xterm/xterm`; the xterm canvas
    renderer no longer exists; the single-instance plugin has no npm package.
12. **`create-tauri-app`'s Svelte template is SvelteKit.** VYRON uses plain Svelte + Vite, so the app is scaffolded by hand.

## 2. Versions

### Rust crates

| Crate | Latest stable | Notes |
|---|---|---|
| tauri / tauri-build / tauri-cli | 2.13.1 / 2.8.1 / 2.13.1 | a 3.0 alpha exists: do not use |
| tauri-plugin-dialog | 2.9.0 | needs Rust 1.94 |
| tauri-plugin-notification | 2.8.1 | |
| tauri-plugin-single-instance | 2.5.5 | Rust only, register it first |
| tauri-plugin-window-state | 2.5.1 | needs Rust 1.94 |
| tauri-plugin-updater | 2.14.1 | not registered until signing keys exist |
| tauri-plugin-opener | 2.7.3 | |
| tauri-plugin-os / -process | 2.4.0 | |
| tauri-plugin-clipboard-manager | 2.5.0 | default permission grants nothing |
| russh | 0.67.1 | minimum Rust 1.89 |
| russh-sftp | 4.0.0 | |
| tokio / tokio-util / bytes | 1.55.1 / 0.7.20 / 1.12.2 | |
| rusqlite | 0.44.0 | `bundled` feature |
| argon2 / chacha20poly1305 / zeroize | 0.6.0 / 0.11.0 / 1.9.2 | |
| keyring | 4.2.0 | a 5.0 alpha exists: do not use |
| serde / serde_json | 1.0.230 / 1.0.157 | |
| thiserror / tracing | 2.0.27 / 0.1.45 | |
| rand / sha2 / base64 / uuid | 0.10.5 / 0.11.3 / 0.23.1 / 1.30.0 | |
| time | 0.3.55 | |
| reqwest | 0.13.6 | only for the optional git-account check |
| portable-pty | 0.9.0 | local shell tab |
| proptest / tempfile | 1.12.0 / 3.27.0 | tests |

### npm packages

| Package | Latest stable | Notes |
|---|---|---|
| @tauri-apps/api / @tauri-apps/cli | 2.13.0 / 2.13.1 | the `next` tag is the 3.0 alpha |
| @tauri-apps/plugin-dialog, -notification, -window-state, -opener, -os, -process, -clipboard-manager | 2.9.0, 2.8.1, 2.5.1, 2.7.3, 2.4.0, 2.4.0, 2.5.0 | |
| svelte | 5.63.0 | runes |
| @sveltejs/vite-plugin-svelte | 7.4.0 | needs vite 8 |
| vite | 8.4.6 | |
| typescript | **pin ~6.0.3** | 7.1.2 is `latest` but unsupported by the lint tooling |
| svelte-check | 4.8.2 | |
| vitest | 5.1.2 | |
| @playwright/test | 1.66.1 | |
| @testing-library/svelte / jest-dom / user-event | 5.4.2 / 8.0.0 / 14.6.15 | |
| happy-dom | 21.0.4 | used instead of jsdom (see surprise 4) |
| @xterm/xterm | 6.0.0 | |
| @xterm/addon-fit, -search, -web-links, -webgl, -unicode11 | 0.11.0, 0.16.0, 0.12.0, 0.19.0, 0.9.0 | |
| codemirror | 6.0.2 | ignore the stray 6.65.7 on npm |
| @codemirror/state, view, language, commands, search, merge, legacy-modes | 6.7.6, 6.44.5, 6.13.1, 6.11.2, 6.7.3, 6.13.0, 6.5.5 | |
| @codemirror/lang-json, yaml, javascript, php, python, go, rust, sql, html, css, markdown, xml | 6.0.2, 6.1.4, 6.2.5, 6.0.2, 6.2.1, 6.0.1, 6.0.2, 6.10.0, 6.4.12, 6.3.1, 6.5.3, 6.1.0 | lazy-loaded |
| uplot | 1.6.32 | |
| @lucide/svelte | 1.96.0 | per-icon import: `@lucide/svelte/icons/<name>` |
| @fontsource-variable/inter, @fontsource-variable/jetbrains-mono | 6.0.1 | bundled, never from a CDN |
| eslint / typescript-eslint / eslint-plugin-svelte | 10.17.0 / 8.79.0 / 3.24.1 | typescript-eslint accepts TypeScript < 6.1 |
| prettier / prettier-plugin-svelte | 3.10.3 / 4.2.0 | |

Sources: `https://crates.io/crates/<name>` and `https://www.npmjs.com/package/<name>` for each row.

## 3. Tauri 2

Docs: <https://v2.tauri.app>, <https://docs.rs/tauri/2.13.1>

### Layout in a Cargo workspace

- The CLI looks for `tauri.conf.json` in the current folder or in `./src-tauri`; the frontend folder is the current folder when it has a `package.json`. So run every `tauri` command **from `app/`**.
- Root `Cargo.toml`: `[workspace] members = ["crates/vyron-core", "crates/vyron-testkit", "app/src-tauri"]`.
  `[profile.release]` must be in the root manifest. `target/` and `Cargo.lock` are at the root (CI caches and artifact paths must point there).
- `app/src-tauri/tauri.conf.json`: `build.frontendDist: "../dist"`, `build.devUrl: "http://localhost:1420"`, `beforeDevCommand`, `beforeBuildCommand`.
- Shell crate conventions: `[lib] crate-type = ["staticlib", "cdylib", "rlib"]`; `main.rs` only calls `vyron_app_lib::run()`.
- Vite: `server: { port: 1420, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } }`, `clearScreen: false`.
- Leaving `version` out of `tauri.conf.json` makes Tauri use the version from `Cargo.toml`, which keeps one source of truth.

### Channels (streams from Rust to the UI)

- Rust: `tauri::ipc::Channel<T>`; a command takes it as a parameter. Messages arrive in the order they were sent.
- Binary, Rust → UI: `Channel<InvokeResponseBody>` + `InvokeResponseBody::Raw(Vec<u8>)` → `ArrayBuffer` in JavaScript.
- Payloads under 1024 bytes (raw) or 8192 bytes (JSON) are delivered by script evaluation, larger ones by an internal fetch.
  Batch terminal output into chunks instead of sending many tiny messages (the brief's 8 ms coalescing does this).
- UI: `new Channel<ArrayBuffer>()` from `@tauri-apps/api/core`; set `onmessage` before calling the command.
- Binary, UI → Rust: `invoke(cmd, uint8Array, { headers })`; in Rust take `request: tauri::ipc::Request<'_>` and read
  `request.body()` (`InvokeBody::Raw`) and `request.headers()`.
- One-shot binary reply: return `tauri::ipc::Response::new(bytes)`.

### Capabilities (who may call what)

- Files: `app/src-tauri/capabilities/<name>.json` with `identifier`, `windows: ["main"]`, `permissions: [...]`.
- Security boundaries follow **window labels**, not titles.
- `build.rs`: `tauri_build::try_build(Attributes::new().app_manifest(AppManifest::new().commands(&["cmd_a", ...])))`.
  This generates `allow-cmd-a` permissions that the main-window capability must list.
- A window that matches no capability has no IPC access at all. The Adminer window gets its own label, appears in no
  capability, and no capability ever gets a `remote` block.
- On Linux Tauri cannot tell an `<iframe>` from its window, so the main window never embeds remote content.

### Content-security policy

- Set in `app.security.csp`. It is off unless set.
- Starting point (to be verified in a release build):
  `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; connect-src ipc: http://ipc.localhost; worker-src 'self' blob:`
- xterm.js and CodeMirror create `<style>` elements at run time. Either set
  `app.security.dangerousDisableAssetCspModification: ["style-src"]` together with `'unsafe-inline'` for styles, or
  give CodeMirror a nonce through `EditorView.cspNonce`. The `worker-src` part is an inference, **unverified**.

### Native file drop

- `app.windows[].dragDropEnabled` (default `true`). While it is on, Windows replaces the webview's own drag handler,
  so HTML5 drag-and-drop inside the page does not work there.
- VYRON keeps it on (the core needs real file paths) and implements in-app dragging with pointer events.
- UI: `getCurrentWebview().onDragDropEvent(cb)`; payload `enter | over | drop | leave`, positions in physical pixels.

### Icons, bundling, CI

- `tauri icon <input>` accepts a square PNG or SVG and writes `32x32.png`, `64x64.png`, `128x128.png`,
  `128x128@2x.png`, `icon.png`, `icon.icns`, `icon.ico` and store logos into `src-tauri/icons`.
- Bundle targets: `deb, rpm, appimage, msi, nsis, app, dmg`. Universal macOS build: `tauri build --target universal-apple-darwin`.
- GitHub Action: `tauri-apps/tauri-action@v1`.
- Linux build packages (Ubuntu 22.04 and newer):
  `libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev` (CI adds `patchelf`).
- Build Linux releases on Ubuntu 22.04 to keep the required glibc version low.
- Set `bundle.macOS.minimumSystemVersion` explicitly (the default is 10.13).

### Plugins

| Plugin | Register | Capability permission |
|---|---|---|
| single-instance | `tauri_plugin_single_instance::init(\|app, args, cwd\| { ... })`, first | none |
| window-state | `Builder::default().build()`; `with_denylist(&["adminer"])` | `window-state:default` |
| notification | `init()` | `notification:default` |
| dialog | `init()` | `dialog:default` |
| opener | `init()` | `opener:default` |
| clipboard-manager | `init()` | list `allow-read-text` / `allow-write-text` explicitly |
| updater | not registered in v1 | - |

### Second window that loads a local URL (Adminer)

- `WebviewWindowBuilder::new(&app, "adminer", WebviewUrl::External(url)).build()`; create it from an async command.
- `on_navigation(|url| ...)` restricts the window to the tunnel's origin.
- Closing: `window.on_window_event` with `WindowEvent::CloseRequested` / `Destroyed`.

### Testing the UI without the shell

- `@tauri-apps/api/mocks`: `mockIPC((cmd, payload) => ...)`, `mockWindows("main")`, `clearMocks()`.
- Channels can be mocked: the handler receives the `Channel` object and can call its `onmessage`.

## 4. russh 0.67.1

Docs: <https://docs.rs/russh/0.67.1>

- Connect: `client::connect(Arc<Config>, addr, handler) -> Handle<H>`; `connect_stream(config, stream, handler)` for jump hosts.
- Config: `let mut c = client::Config::default(); c.keepalive_interval = Some(...);` (the struct is non-exhaustive).
  Defaults: `keepalive_interval: None`, `keepalive_max: 3`, `inactivity_timeout: None`, `window_size: 2 MiB`,
  `maximum_packet_size: 32768`, `nodelay: false` (**set it to `true`**).
- Handler: `async fn check_server_key(&mut self, key: &russh::keys::PublicKeyOrCertificate) -> Result<bool, Self::Error>`.
  The default rejects. Fingerprint: `key.public_key().fingerprint(HashAlg::Sha256)` prints as `SHA256:<base64>`.
- Authentication, all on `&mut Handle`:
  - `authenticate_password(user, password) -> AuthResult`
  - `authenticate_publickey(user, PrivateKeyWithHashAlg::new(Arc<PrivateKey>, hash))`, where for RSA
    `hash = handle.best_supported_rsa_hash().await?.flatten()`
  - `authenticate_keyboard_interactive_start(user, None)` / `..._respond(Vec<String>)` →
    `KeyboardInteractiveAuthResponse::{Success, Failure { .. }, InfoRequest { name, instructions, prompts }}`
  - agent: `authenticate_publickey_with(user, public_key, hash, &mut agent)`; agent client in
    `russh::keys::agent::client::AgentClient` (`connect_env()` on Unix, `connect_pageant()` / `connect_named_pipe(path)` on Windows)
  - `AuthResult::{Success, Failure { remaining_methods, partial_success }}`
- Channels: `channel_open_session()`, `channel_open_direct_tcpip(host, port, origin_host, origin_port)`,
  `tcpip_forward(address, port) -> bound port`; on a channel: `request_pty(want_reply, term, cols, rows, 0, 0, &modes)`,
  `exec`, `request_shell`, `request_subsystem`, `window_change`, `data`, `eof`, `close`, `wait()`, `split()`, `into_stream()`.
- `ChannelMsg` is non-exhaustive: `Data { data }`, `ExtendedData { data, ext }`, `Eof`, `Close`, `ExitStatus { exit_status }`,
  `ExitSignal { .. }`. Always keep a `_ =>` arm.
- Remote forwards arrive in the handler: `server_channel_open_forwarded_tcpip(...)`; the default rejects.
- Keys: `russh::keys::decode_secret_key(text, passphrase)` reads OpenSSH, PKCS#8, PKCS#1 and PuTTY `.ppk`
  (feature `key-encryption`, on by default). Generate: `PrivateKey::random(&mut rng, Algorithm::Ed25519)`,
  `key.to_openssh(LineEnding::LF)`, `key.public_key().to_openssh()`.
- Features: the default crypto backend is `aws-lc-rs` and needs a C toolchain. Choosing `ring` with
  `default-features = false` leaves only Ed25519 + Curve25519 + ChaCha20-Poly1305 unless the algorithm features
  (`key-rsa`, `key-ecdsa`, `cipher-aes-ctr`, `cipher-aes-gcm`, `kex-dh`, `kex-ecdh`, `hash-sha1`, ...) are listed again.
  Whether `aws-lc-rs` needs cmake or NASM on Windows is **unverified**; CI decides.
- Legacy algorithms are opted into through `config.preferred = Preferred { kex: ..., cipher: ..., ..Default::default() }`
  with `russh::kex::DH_G14_SHA1`, `DH_G1_SHA1`, `russh::cipher::AES_256_CBC`, `russh::mac::HMAC_SHA1`.

Confirmed while building milestone 2:

- An unknown host key makes `connect`/`connect_stream` return an error, so the key is noted in the handler first.
- `Preferred::default()` includes `ssh-rsa` (SHA-1) host keys. VYRON removes it.
- A server has several host keys. Ask for the type of the trusted key first, or an unchanged server looks changed.
- Dropping the handler is the reliable sign that a connection ended.
- **OpenSSH 9.8 and newer block an address for a while** (`PerSourcePenalties`) after failed logins and after connections
  without a login. Looking at a host key and going away counts as one second; blocking starts at 15.

## 5. russh-sftp 4.0.0

Docs: <https://docs.rs/russh-sftp/4.0.0>

- `channel.request_subsystem(true, "sftp").await?; SftpSession::new(channel.into_stream()).await?`
- `SftpSession::new_with_config(stream, Config { max_packet_len, max_concurrent_reads: 16, max_concurrent_writes: 16, max_write_packet_len, request_timeout_secs: 10 })`.
  VYRON raises `request_timeout_secs` (issue: <https://github.com/AspectUnk/russh-sftp/issues/118>).
- Methods: `open`, `create`, `open_with_flags`, `read_dir`, `metadata`, `symlink_metadata`, `set_metadata`, `create_dir`,
  `remove_dir`, `remove_file`, `rename`, `posix_rename`, `read_link`, `symlink`, `canonicalize`, `fs_info`, `try_exists`.
- `File` implements `AsyncRead + AsyncWrite + AsyncSeek`. Call `file.close().await`; dropping it loses pending write errors.
- Paths are `SftpString` (bytes, not necessarily UTF-8): use `as_bytes()` / `to_string_lossy()`.

## 6. keyring 4.2.0

Docs: <https://docs.rs/keyring/4.2.0>

- `Entry::new(service, user)`, `set_secret(&[u8])`, `get_secret()`, `delete_credential()`.
- No keychain on Linux: `Error::NoDefaultStore`. Locked or dismissed prompt: `Error::NoStorageAccess`. Missing item: `Error::NoEntry`.
- The API blocks: call it through `tokio::task::spawn_blocking`.

## 7. Adminer 6.3.4

- Single file: `https://github.com/vrana/adminer/releases/download/v6.3.4/adminer-6.3.4.php`
  (SHA-256 `97c850d110c9b3207ccdea5f83c6314f2e4faacff2607e9d9d143ac89a826b70`, as listed in the official image's Dockerfile).
- Official image `adminer`: based on `php:8.6-alpine`, command `php -S [::]:8080 -t /var/www/html`.
  VYRON overrides it: `docker run --rm --network host adminer php -S 127.0.0.1:<port> -t /var/www/html`.
- URL parameters prefill the form: `?server=<host[:port]>` (MySQL/MariaDB), `?pgsql=<host>`, `?sqlite=`, plus `username=`, `db=`.
  A password is never accepted in the URL.

## 8. xterm.js 6

- `terminal.write(data: string | Uint8Array)`.
- `WebglAddon.onContextLoss`: dispose the addon in the handler to fall back to the DOM renderer.
- Unicode 11 addon: load it, then `terminal.unicode.activeVersion = '11'` (needs `allowProposedApi: true`).
- Stylesheet: `@xterm/xterm/css/xterm.css`. The viewport and scroll bar were rewritten in 6.0.

## 9. Svelte 5 and tests

- Runes (`$state`, `$derived`, `$effect`, `$props`) work in `.svelte`, `.svelte.ts` and test files named `*.svelte.test.ts`.
- Vitest: plugins `svelte()` and `svelteTesting()` (from `@testing-library/svelte/vite`), `environment: 'happy-dom'`,
  set-up file importing `@testing-library/jest-dom/vitest`.

## 10. Not verified

- Whether the default russh crypto backend builds on Windows without extra tools (cmake, NASM).
- The complete CSP string above in a release build.
- Nothing in this file was compiled yet when it was written; each milestone confirms the parts it uses and corrects this file.
