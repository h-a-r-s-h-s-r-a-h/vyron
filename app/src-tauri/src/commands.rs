//! Commands the interface can call. Each has a typed wrapper in `app/src/lib/ipc/`.

use serde::Serialize;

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
