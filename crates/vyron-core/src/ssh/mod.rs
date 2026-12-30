//! Everything that talks SSH.

mod auth;
mod connect;
mod exec;
mod probe;
mod script;

pub use auth::{Prompt, Questions};
pub(crate) use auth::{generate_key, needs_passphrase, read_key};
pub use connect::{ConnectFailure, Connection, HostKey, Report, Stage, Target, connect};
pub use exec::{Chunk, Elevation, Exit, Input, Output, Shell, TerminalRun};
pub use probe::Probe;
pub use script::{Script, quote};
