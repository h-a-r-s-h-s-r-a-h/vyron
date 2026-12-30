//! Updates of the app itself. They stay switched off until `tauri.conf.json` names the owner's
//! public key and a release location (`docs/guides/RELEASE.md`); without both, nothing here
//! makes a request. The key decides what is installed, not the place it came from.

use serde::Serialize;
use tauri::{AppHandle, Config, Runtime};
use tauri_plugin_updater::{Update, UpdaterExt as _};
use vyron_core::error::{Error, ErrorCode, Result};

/// Whether this build has a key to check updates with and knows where they are.
pub fn configured(config: &Config) -> bool {
    let Some(updater) = config.plugins.0.get("updater") else {
        return false;
    };
    let key = updater["pubkey"].as_str().unwrap_or_default();
    let places = updater["endpoints"].as_array().map_or(0, Vec::len);
    !key.trim().is_empty() && places > 0
}

#[derive(Serialize)]
pub struct Available {
    version: String,
    notes: String,
}

fn failed(error: impl std::fmt::Display) -> Error {
    Error::new(
        ErrorCode::Internal,
        "The update could not be fetched or verified. Nothing was changed.",
    )
    .with_detail(error.to_string())
}

async fn newest<R: Runtime>(app: &AppHandle<R>) -> Result<Option<Update>> {
    if !configured(app.config()) {
        return Err(Error::invalid_input(
            "This build does not look for updates.",
        ));
    }
    let updater = app.updater().map_err(failed)?;
    updater.check().await.map_err(failed)
}

/// Asks the release location. Only when the user clicks.
#[tauri::command]
pub async fn update_check<R: Runtime>(app: AppHandle<R>) -> Result<Option<Available>> {
    Ok(newest(&app).await?.map(|update| Available {
        version: update.version.clone(),
        notes: update.body.clone().unwrap_or_default(),
    }))
}

/// Fetches the update, checks its signature, installs it and starts the app again.
#[tauri::command]
pub async fn update_install<R: Runtime>(app: AppHandle<R>) -> Result<()> {
    let update = newest(&app)
        .await?
        .ok_or_else(|| Error::invalid_input("This is the newest version."))?;
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(failed)?;
    app.request_restart();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::configured;

    #[test]
    fn updates_need_a_key_and_a_place() {
        let with = |updater: serde_json::Value| {
            let mut config = tauri::Config::default();
            config.plugins.0.insert("updater".into(), updater);
            configured(&config)
        };
        assert!(!configured(&tauri::Config::default()));
        assert!(!with(
            serde_json::json!({ "pubkey": "", "endpoints": ["https://a"] })
        ));
        assert!(!with(
            serde_json::json!({ "pubkey": "key", "endpoints": [] })
        ));
        assert!(with(
            serde_json::json!({ "pubkey": "key", "endpoints": ["https://a"] })
        ));
    }
}
