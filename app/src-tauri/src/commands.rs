//! Commands the interface can call. Each has a typed wrapper in `app/src/lib/ipc/`.

use std::path::PathBuf;

use serde::Serialize;
use tauri::State;
use vyron_core::store::Settings;
use vyron_core::vault::{Status, Vault};
use vyron_core::{Error, Result};
use zeroize::Zeroizing;

use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct AppInfo {
    name: &'static str,
    version: &'static str,
    /// `linux`, `macos` or `windows`.
    os: &'static str,
}

/// Name, version and system, for the About dialog.
#[tauri::command]
pub fn app_info() -> AppInfo {
    AppInfo {
        name: "VYRON",
        version: vyron_core::VERSION,
        os: std::env::consts::OS,
    }
}

/// Runs vault work off the main thread: key derivation takes a moment, and a keychain may ask
/// the user something.
async fn with_vault<T: Send + 'static>(
    state: State<'_, AppState>,
    work: impl FnOnce(&mut Vault) -> Result<T> + Send + 'static,
) -> Result<T> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        state.input();
        work(&mut state.vault())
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
pub async fn vault_status(state: State<'_, AppState>) -> Result<VaultInfo> {
    with_vault(state, |vault| {
        let status = vault.status()?;
        let app_lock = vault.has_app_lock() || status == Status::Locked;
        Ok(VaultInfo { status, app_lock })
    })
    .await
}

#[tauri::command]
pub async fn vault_create(state: State<'_, AppState>, password: Option<String>) -> Result<()> {
    let password = password.map(Zeroizing::new);
    with_vault(state, move |vault| {
        vault.create(password.as_ref().map(|p| p.as_str()))
    })
    .await
}

/// Returns `true` when the vault was damaged and the backup was used.
#[tauri::command]
pub async fn vault_unlock(state: State<'_, AppState>, password: Option<String>) -> Result<bool> {
    let password = password.map(Zeroizing::new);
    with_vault(state, move |vault| {
        vault.unlock(password.as_ref().map(|p| p.as_str()))
    })
    .await
}

#[tauri::command]
pub async fn vault_lock(state: State<'_, AppState>) -> Result<()> {
    with_vault(state, |vault| {
        if !vault.has_app_lock() {
            return Err(Error::invalid_input("Set a master password first."));
        }
        vault.lock();
        Ok(())
    })
    .await
}

/// Switches app lock on, or changes the password; the current one is needed when there is one.
#[tauri::command]
pub async fn vault_set_password(
    state: State<'_, AppState>,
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
pub async fn vault_remove_password(state: State<'_, AppState>, current: String) -> Result<()> {
    let current = Zeroizing::new(current);
    with_vault(state, move |vault| vault.remove_password(&current)).await
}

#[tauri::command]
pub async fn vault_export(
    state: State<'_, AppState>,
    path: PathBuf,
    password: String,
) -> Result<()> {
    let password = Zeroizing::new(password);
    with_vault(state, move |vault| vault.export_to(&path, &password)).await
}

#[tauri::command]
pub async fn vault_import(
    state: State<'_, AppState>,
    path: PathBuf,
    password: String,
) -> Result<()> {
    let password = Zeroizing::new(password);
    with_vault(state, move |vault| vault.import_from(&path, &password)).await
}

/// The user moved the mouse or pressed a key; restarts the auto-lock clock.
#[tauri::command]
pub fn user_input(state: State<'_, AppState>) {
    state.input();
}

#[tauri::command]
pub async fn settings_get(state: State<'_, AppState>) -> Result<Settings> {
    with_vault(state, |vault| Ok(vault.data()?.settings.clone())).await
}

#[tauri::command]
pub async fn settings_set(state: State<'_, AppState>, settings: Settings) -> Result<()> {
    with_vault(state, move |vault| {
        settings.validate()?;
        vault.update(|data| {
            data.settings = settings;
            Ok(())
        })
    })
    .await
}
