//! VYRON core: everything the app does, with no dependency on the desktop shell or the UI.
//!
//! The desktop shell (`app/src-tauri`) only translates commands and streams; all logic,
//! and every test of it, lives here. This crate must build and pass its tests on a machine
//! that has no GUI libraries at all.
//!
//! Modules are added milestone by milestone (see `docs/ARCHITECTURE.md`):
//!
//! | Module | Milestone | Purpose |
//! |---|---|---|
//! | [`error`] | 0 | The one error type that crosses the boundary to the UI |
//! | [`vault`] | 1 | The encrypted file that holds everything the user saves |
//! | [`core`] | 2 | Ties everything together; the one entrance for the desktop shell |
//! | [`history`] | 2 | What VYRON did, kept in `history.sqlite` |
//! | `files`, `transfer` | 3 | Files on the server, the editor, uploads and downloads |
//! | `metrics`, `processes` | 7 | Live values, spikes, alerts, programs and ports |
//! | `docker` | 8 | Containers, images, volumes, networks and stacks |
//! | `tunnels`, `databases` | 9 | Tunnels, Adminer, backups |
//! | `services`, `logs` | 10 | systemd, OpenRC, Supervisor, PM2; files and the journal |
//! | [`secret`] | 2 | Text that is wiped from memory and never printed |
//! | [`ssh`] | 2 | Connecting, logging in, checking host keys, running scripts |
//! | [`store`] | 1 | What is inside the vault: settings now, servers and the rest later |
//!
//! Rules that hold for every module in this crate:
//!
//! - No secret is ever logged, put in an error message, or placed in a remote argument list.
//! - Every value that is interpolated into a remote command goes through the one quoting
//!   function ([`ssh::quote`]).
//! - Nothing here talks to a real server in tests: tests use the rig in `vyron-testkit`.

mod calendar;
pub mod core;
mod cron;
mod databases;
mod disks;
mod docker;
pub mod error;
mod files;
mod firewall;
mod git;
pub mod history;
mod host;
mod logs;
mod metrics;
mod network;
mod packages;
mod processes;
mod projects;
mod redact;
pub mod secret;
mod security;
mod services;
mod snippets;
pub mod ssh;
pub mod store;
mod sync;
mod transfer;
mod tunnels;
mod users;
pub mod vault;
mod web;

pub use redact::Redactor;

pub use error::{Error, ErrorCode, Result};

/// The product version. It is defined once, in the workspace manifest.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::VERSION;

    #[test]
    fn version_is_semver_like() {
        let parts: Vec<&str> = VERSION.split('.').collect();
        assert_eq!(
            parts.len(),
            3,
            "version {VERSION} should be MAJOR.MINOR.PATCH"
        );
        assert!(
            parts
                .iter()
                .all(|p| p.chars().all(|c| c.is_ascii_digit()) && !p.is_empty())
        );
    }
}
