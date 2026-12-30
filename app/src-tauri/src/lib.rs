//! The desktop shell. It only translates commands and streams; all logic is in `vyron-core`.

mod adminer;
mod commands;
mod state;
mod update;

use tauri::{Builder, Manager, Runtime};

/// Label of the one window that may call commands (see `capabilities/main.json`).
const MAIN_WINDOW: &str = "main";

fn with_commands<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    builder.invoke_handler(tauri::generate_handler![
        commands::app_info,
        update::update_check,
        update::update_install,
        commands::vault_status,
        commands::vault_create,
        commands::vault_unlock,
        commands::vault_lock,
        commands::vault_set_password,
        commands::vault_remove_password,
        commands::vault_export,
        commands::vault_import,
        commands::user_input,
        commands::settings_get,
        commands::settings_set,
        commands::core_call,
        commands::stream_open,
        commands::stream_input,
        commands::stream_resize,
        commands::stream_shown,
        commands::stream_close,
        commands::adminer_open,
    ])
}

/// Starts the app and returns when it is closed.
///
/// # Errors
/// Fails when the system webview or the window cannot be created.
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    // Single instance must be registered first: a second start only raises the first window.
    let builder = Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_filter(|label| label == MAIN_WINDOW)
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            if update::configured(app.config()) {
                app.handle()
                    .plugin(tauri_plugin_updater::Builder::new().build())?;
            }
            let core = state::start(app.handle(), app.path().app_data_dir()?)?;
            app.manage(core.clone());
            state::watch_idle(app.handle().clone(), core)?;
            Ok(())
        });
    with_commands(builder)
        .build(tauri::generate_context!())?
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                let core = app.state::<vyron_core::core::Core>().inner().clone();
                // Short: a server that does not answer must not keep the app open.
                let _ = tauri::async_runtime::block_on(async {
                    tokio::time::timeout(std::time::Duration::from_secs(3), core.shut_down()).await
                });
            }
        });
    Ok(())
}

#[cfg(test)]
mod tests {
    use tauri::test::{INVOKE_KEY, get_ipc_response, mock_builder};
    use tauri::webview::InvokeRequest;
    use tauri::{WebviewUrl, WebviewWindowBuilder};

    /// Calls `app_info` from a window with the given label, under the real capabilities.
    fn call_from(label: &str, url: &str) -> Result<serde_json::Value, serde_json::Value> {
        let app = super::with_commands(mock_builder())
            .build(tauri::generate_context!(test = true))
            .unwrap();
        let window = WebviewWindowBuilder::new(&app, label, WebviewUrl::default())
            .build()
            .unwrap();
        let request = InvokeRequest {
            cmd: "app_info".into(),
            callback: tauri::ipc::CallbackFn(0),
            error: tauri::ipc::CallbackFn(1),
            url: url.parse().unwrap(),
            body: tauri::ipc::InvokeBody::default(),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        };
        get_ipc_response(&window, request).map(|body| body.deserialize().unwrap())
    }

    const OWN: &str = if cfg!(any(windows, target_os = "android")) {
        "http://tauri.localhost"
    } else {
        "tauri://localhost"
    };

    #[test]
    fn the_main_window_may_call_commands() {
        let info = call_from("main", OWN).unwrap();
        assert_eq!(info["name"], "VYRON");
        assert_eq!(info["version"], vyron_core::VERSION);
        assert!(info["updates"].is_boolean());
    }

    #[test]
    fn any_other_window_is_refused() {
        // Neither with the page of a server nor, should it ever get there, with our own.
        for url in ["http://127.0.0.1:40123", OWN] {
            assert!(call_from("adminer-1", url).is_err(), "{url}");
        }
    }

    #[test]
    fn a_page_of_a_server_is_refused_in_the_main_window() {
        assert!(call_from("main", "http://127.0.0.1:40123").is_err());
    }
}
