//! Windows that show an Adminer.
//!
//! They load a page of a server, so they may do nothing: no capability lists them, they stay on
//! their one address, and they keep nothing on this computer.

use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, Runtime, Url, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use vyron_core::core::Core;
use vyron_core::{Error, ErrorCode, Result};

/// Adminer would ask its website for a newer version. VYRON decides which version runs.
const NO_VERSION_CHECK: &str = "
if (!document.cookie.includes('adminer_version=')) {
  document.cookie = 'adminer_version=0; path=/; samesite=lax';
  addEventListener('DOMContentLoaded', () => { window.onload = null; });
}";

fn label(id: u64) -> String {
    format!("adminer-{id}")
}

/// Opens the window. Closing it stops the Adminer.
pub fn open<R: Runtime>(app: &AppHandle<R>, core: &Core, server: &str, id: u64) -> Result<()> {
    let (address, title) = core.adminer(server, id)?;
    let failed = |error: String| {
        Error::new(ErrorCode::Internal, "The window could not be opened.").with_detail(error)
    };
    let address: Url = address.parse().map_err(|_| failed(String::new()))?;
    let origin = address.origin();
    let window = WebviewWindowBuilder::new(app, label(id), WebviewUrl::External(address))
        .title(format!("{title} - Adminer"))
        .inner_size(1100.0, 760.0)
        .incognito(true)
        .initialization_script(NO_VERSION_CHECK)
        .on_navigation(move |url| url.origin() == origin)
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .build()
        .map_err(|error| failed(error.to_string()))?;
    let core = core.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::Destroyed = event {
            let core = core.clone();
            tauri::async_runtime::spawn(async move { core.adminer_closed(id).await });
        }
    });
    Ok(())
}

/// The Adminer has ended, so its window goes too.
pub fn close<R: Runtime>(app: &AppHandle<R>, id: u64) {
    if let Some(window) = app.get_webview_window(&label(id)) {
        let _ = window.destroy();
    }
}
