//! Lists every command of the app. A command that is not listed here, or not granted to the
//! main window in `capabilities/main.json`, cannot be called by any window.

const COMMANDS: &[&str] = &[
    "app_info",
    "update_check",
    "update_install",
    "vault_status",
    "vault_create",
    "vault_unlock",
    "vault_lock",
    "vault_set_password",
    "vault_remove_password",
    "vault_export",
    "vault_import",
    "user_input",
    "settings_get",
    "settings_set",
    "core_call",
    "stream_open",
    "stream_input",
    "stream_resize",
    "stream_shown",
    "stream_close",
    "adminer_open",
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))?;
    Ok(())
}
