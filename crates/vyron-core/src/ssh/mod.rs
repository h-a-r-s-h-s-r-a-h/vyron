//! Everything that talks SSH.

mod auth;
mod connect;
mod exec;
mod forward;
mod probe;
mod script;

pub use auth::{Prompt, Questions};
pub(crate) use auth::{generate_key, needs_passphrase, read_key};
pub use connect::{ConnectFailure, Connection, HostKey, Report, Stage, Target, connect};
pub(crate) use exec::Data;
pub use exec::{Chunk, Elevation, Exit, Input, Output, Shell, TerminalRun};
pub use probe::Probe;
pub(crate) use script::shown_word;
pub use script::{Script, quote};
