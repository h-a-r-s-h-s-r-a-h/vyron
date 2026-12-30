//! Saved tunnels and logins of databases.

use serde::{Deserialize, Serialize};

use super::server::check_host;
use crate::error::{Error, Result};
use crate::secret::Secret;

/// Where a tunnel begins and ends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Route {
    /// From a port of this computer to an address as the server sees it. Port 0 takes a free one.
    Local {
        local_port: u16,
        host: String,
        port: u16,
    },
    /// From a port of the server to an address as this computer sees it.
    Remote {
        remote_port: u16,
        /// Also for other computers, not only for programs on the server.
        #[serde(default)]
        everywhere: bool,
        host: String,
        port: u16,
    },
    /// A SOCKS proxy on this computer; the server connects to whatever is asked for.
    Socks { local_port: u16 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tunnel {
    pub id: String,
    pub server: String,
    pub name: String,
    pub route: Route,
    /// Starts when the server is connected.
    #[serde(default)]
    pub auto_start: bool,
    /// Leads to a web page.
    #[serde(default)]
    pub web: bool,
}

impl Tunnel {
    /// # Errors
    /// Names the first field that is not usable.
    pub fn validate(&self) -> Result<()> {
        if self.name.trim().is_empty() {
            return Err(Error::invalid_input("Give the tunnel a name."));
        }
        match &self.route {
            Route::Local { host, port, .. } | Route::Remote { host, port, .. } => {
                check_host(host)?;
                if *port == 0 {
                    return Err(Error::invalid_input(
                        "The port must be between 1 and 65535.",
                    ));
                }
            }
            Route::Socks { .. } => {}
        }
        if matches!(self.route, Route::Remote { remote_port: 0, .. }) {
            return Err(Error::invalid_input("Choose the port on the server."));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Engine {
    Mysql,
    Postgres,
    Mongo,
    Redis,
}

/// How VYRON logs in to a database for backups and quick info.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DatabaseLogin {
    Password {
        username: String,
        password: Option<Secret>,
    },
    /// With what the container knows from its own variables. They are read inside it.
    Container,
    /// As the administrator of the server: `root` for MySQL, `postgres` for PostgreSQL.
    System,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Database {
    /// Empty when it is not saved.
    #[serde(default)]
    pub id: String,
    pub server: String,
    pub name: String,
    pub engine: Engine,
    /// Name of the container; empty for a service of the server or another host.
    #[serde(default)]
    pub container: String,
    pub host: String,
    pub port: u16,
    pub login: DatabaseLogin,
}

impl Database {
    /// # Errors
    /// Names the first field that is not usable.
    pub fn validate(&self) -> Result<()> {
        check_host(&self.host)?;
        if self.port == 0 {
            return Err(Error::invalid_input(
                "The port must be between 1 and 65535.",
            ));
        }
        match &self.login {
            DatabaseLogin::Password { username, .. }
                if username.is_empty()
                    || username.starts_with('-')
                    || username.chars().any(char::is_control) =>
            {
                Err(Error::invalid_input("Enter the user name to log in with."))
            }
            DatabaseLogin::Container if self.container.is_empty() => {
                Err(Error::invalid_input("This database has no container."))
            }
            _ => Ok(()),
        }
    }
}

/// An Adminer that VYRON started and has not stopped yet, to clean up after a crash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Leftover {
    pub server: String,
    pub port: u16,
    /// Name of the container; without one it is a process.
    pub container: Option<String>,
    pub podman: bool,
    pub root: bool,
}
