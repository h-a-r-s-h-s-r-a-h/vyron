//! Commands the interface can call. Each has a typed wrapper in `app/src/lib/ipc/`.

use std::path::PathBuf;

use serde::Serialize;
use serde_json::Value;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Runtime, State};
use vyron_core::core::{Core, StreamMessage};
use vyron_core::store::Settings;
use vyron_core::vault::{Status, Vault};
use vyron_core::{Error, Result};
use zeroize::Zeroizing;

#[derive(Debug, Serialize)]
pub struct AppInfo {
    name: &'static str,
    version: &'static str,
    /// `linux`, `macos` or `windows`.
    os: &'static str,
    /// Whether this build looks for updates.
    updates: bool,
}

/// Name, version and system, for the About dialog.
#[tauri::command]
pub fn app_info<R: Runtime>(app: AppHandle<R>) -> AppInfo {
    AppInfo {
        name: "VYRON",
        version: vyron_core::VERSION,
        os: std::env::consts::OS,
        updates: crate::update::configured(app.config()),
    }
}

/// Runs vault work off the main thread: key derivation takes a moment, and a keychain may ask
/// the user something.
async fn with_vault<T: Send + 'static>(
    state: State<'_, Core>,
    work: impl FnOnce(&mut Vault) -> Result<T> + Send + 'static,
) -> Result<T> {
    let core = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        core.input();
        work(&mut core.vault())
    })
    .await
    .map_err(|_| Error::internal("The action stopped unexpectedly."))?
}

#[derive(Debug, Serialize)]
pub struct VaultInfo {
    status: Status,
    app_lock: bool,
}

#[tauri::command]
pub async fn vault_status(state: State<'_, Core>) -> Result<VaultInfo> {
    with_vault(state, |vault| {
        let status = vault.status()?;
        let app_lock = vault.has_app_lock() || status == Status::Locked;
        Ok(VaultInfo { status, app_lock })
    })
    .await
}

#[tauri::command]
pub async fn vault_create(state: State<'_, Core>, password: Option<String>) -> Result<()> {
    let password = password.map(Zeroizing::new);
    with_vault(state, move |vault| {
        vault.create(password.as_ref().map(|p| p.as_str()))
    })
    .await
}

/// Returns `true` when the vault was damaged and the backup was used.
#[tauri::command]
pub async fn vault_unlock(state: State<'_, Core>, password: Option<String>) -> Result<bool> {
    let password = password.map(Zeroizing::new);
    with_vault(state, move |vault| {
        vault.unlock(password.as_ref().map(|p| p.as_str()))
    })
    .await
}

#[tauri::command]
pub fn vault_lock(state: State<'_, Core>) -> Result<()> {
    if !state.vault().has_app_lock() {
        return Err(Error::invalid_input("Set a master password first."));
    }
    state.lock();
    Ok(())
}

/// Switches app lock on, or changes the password; the current one is needed when there is one.
#[tauri::command]
pub async fn vault_set_password(
    state: State<'_, Core>,
    current: Option<String>,
    password: String,
) -> Result<()> {
    let (current, password) = (current.map(Zeroizing::new), Zeroizing::new(password));
    with_vault(state, move |vault| {
        if vault.has_app_lock() {
            vault.verify_password(current.as_ref().map_or("", |p| p.as_str()))?;
        }
        vault.set_password(&password)
    })
    .await
}

#[tauri::command]
pub async fn vault_remove_password(state: State<'_, Core>, current: String) -> Result<()> {
    let current = Zeroizing::new(current);
    with_vault(state, move |vault| vault.remove_password(&current)).await
}

#[tauri::command]
pub async fn vault_export(state: State<'_, Core>, path: PathBuf, password: String) -> Result<()> {
    let password = Zeroizing::new(password);
    with_vault(state, move |vault| vault.export_to(&path, &password)).await
}

#[tauri::command]
pub async fn vault_import(state: State<'_, Core>, path: PathBuf, password: String) -> Result<()> {
    let password = Zeroizing::new(password);
    with_vault(state, move |vault| vault.import_from(&path, &password)).await
}

/// The user moved the mouse or pressed a key; restarts the auto-lock clock.
#[tauri::command]
pub fn user_input(state: State<'_, Core>) {
    state.input();
}

#[tauri::command]
pub async fn settings_get(state: State<'_, Core>) -> Result<Settings> {
    with_vault(state, |vault| Ok(vault.data()?.settings.clone())).await
}

#[tauri::command]
pub async fn settings_set(state: State<'_, Core>, settings: Settings) -> Result<()> {
    with_vault(state, move |vault| {
        settings.validate()?;
        vault.update(|data| {
            data.settings = settings;
            Ok(())
        })
    })
    .await
}

/// Every request about saved data and servers. The core reads, checks and answers it.
#[tauri::command]
pub async fn core_call(
    state: State<'_, Core>,
    area: String,
    server: Option<String>,
    request: Value,
) -> Result<Value> {
    state.call(&area, server.as_deref(), request).await
}

/// Opens a terminal or another stream. Output arrives as bytes, the end as one JSON object.
#[tauri::command]
pub async fn stream_open(
    state: State<'_, Core>,
    server: String,
    request: Value,
    channel: Channel<InvokeResponseBody>,
) -> Result<u64> {
    state.open_stream(&server, request, move |message| {
        // Sending fails only when the window is gone.
        let _ = channel.send(match message {
            StreamMessage::Output(bytes) => InvokeResponseBody::Raw(bytes),
            StreamMessage::End(end) => InvokeResponseBody::Json(
                serde_json::to_string(&end).unwrap_or_else(|_| "{}".into()),
            ),
        });
    })
}

/// Not `async`, so that inputs keep their order.
#[tauri::command]
pub fn stream_input(state: State<'_, Core>, id: u64, text: String) -> Result<()> {
    state.stream_input(id, text.into_bytes())
}

#[tauri::command]
pub fn stream_resize(state: State<'_, Core>, id: u64, columns: u16, rows: u16) {
    state.stream_resize(id, columns, rows);
}

/// The interface has shown this many bytes, so more may come.
#[tauri::command]
pub fn stream_shown(state: State<'_, Core>, id: u64, bytes: usize) {
    state.stream_shown(id, bytes);
}

#[tauri::command]
pub async fn stream_close(state: State<'_, Core>, id: u64) -> Result<()> {
    state.stream_close(id);
    Ok(())
}

/// Shows a started Adminer in a window of its own.
#[tauri::command]
pub async fn adminer_open<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, Core>,
    server: String,
    id: u64,
) -> Result<()> {
    crate::adminer::open(&app, state.inner(), &server, id)
}
