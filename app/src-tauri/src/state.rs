//! Connects the core with the window: events go out, the auto-lock clock runs.

use std::path::PathBuf;

use tauri::{AppHandle, Emitter, Runtime};
use vyron_core::Result;
use vyron_core::core::{Core, Event};
use vyron_core::vault::{OsKeychain, TICK};

/// Sent to the interface when the vault was locked by itself.
const LOCKED_EVENT: &str = "vault-locked";
/// Carries every event of the core.
const CORE_EVENT: &str = "core-event";

pub fn start<R: Runtime>(app: &AppHandle<R>, folder: PathBuf) -> Result<Core> {
    let keys = Box::new(OsKeychain::new("app.vyron.desktop"));
    let window = app.clone();
    Core::new(folder, keys, move |event| {
        if let Event::AdminerClosed { id } = event {
            crate::adminer::close(&window, id);
        }
        let _ = window.emit_to("main", CORE_EVENT, event);
    })
}

/// Starts the thread that locks the vault after idling or sleeping.
pub fn watch_idle<R: Runtime>(app: AppHandle<R>, core: Core) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("idle-lock".into())
        .spawn(move || {
            loop {
                std::thread::sleep(TICK);
                if core.tick() {
                    let _ = app.emit_to("main", LOCKED_EVENT, ());
                }
            }
        })?;
    Ok(())
}
