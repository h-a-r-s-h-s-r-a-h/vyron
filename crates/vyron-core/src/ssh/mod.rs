//! Everything that talks SSH.

mod auth;
mod connect;
mod exec;
mod script;

pub use auth::{Prompt, Questions};
pub use connect::{ConnectFailure, Connection, HostKey, Report, Stage, Target, connect};
pub use exec::{Chunk, Elevation, Exit, Input, Output};
pub use script::{Script, quote};
