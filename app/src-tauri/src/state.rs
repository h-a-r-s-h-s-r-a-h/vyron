//! What the shell keeps between commands.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use tauri::{AppHandle, Emitter, Runtime};
use vyron_core::vault::{IdleLock, OsKeychain, Status, TICK, Vault};

/// Sent to the interface when the vault was locked by itself.
const LOCKED_EVENT: &str = "vault-locked";

#[derive(Clone)]
pub struct AppState(Arc<Inner>);

struct Inner {
    vault: Mutex<Vault>,
    idle: Mutex<IdleLock>,
}

// A panic in another command must not make the vault unusable: its own functions leave it
// unchanged when they fail, so a poisoned lock can be taken over.
fn take<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl AppState {
    pub fn new(folder: PathBuf) -> Self {
        let keys = Box::new(OsKeychain::new("app.vyron.desktop"));
        Self(Arc::new(Inner {
            vault: Mutex::new(Vault::new(folder, keys)),
            idle: Mutex::new(IdleLock::new(SystemTime::now())),
        }))
    }

    pub fn vault(&self) -> MutexGuard<'_, Vault> {
        take(&self.0.vault)
    }

    pub fn input(&self) {
        take(&self.0.idle).input(SystemTime::now());
    }

    /// Locks when it is time to. Returns whether it did.
    fn tick(&self) -> bool {
        let mut vault = self.vault();
        let settings = match vault.data() {
            Ok(data) if vault.has_app_lock() => data.settings.clone(),
            // Nothing to lock, but keep the clock running so that unlocking is not mistaken for waking up.
            _ => {
                let mut idle = take(&self.0.idle);
                idle.tick(SystemTime::now(), &vyron_core::store::Settings::default());
                return false;
            }
        };
        let due = take(&self.0.idle).tick(SystemTime::now(), &settings);
        if due {
            vault.lock();
        }
        due && matches!(vault.status(), Ok(Status::Locked))
    }
}

/// Starts the thread that locks the vault after idling or sleeping.
pub fn watch_idle<R: Runtime>(app: AppHandle<R>, state: AppState) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("idle-lock".into())
        .spawn(move || {
            loop {
                std::thread::sleep(TICK);
                if state.tick() {
                    let _ = app.emit_to("main", LOCKED_EVENT, ());
                }
            }
        })?;
    Ok(())
}
