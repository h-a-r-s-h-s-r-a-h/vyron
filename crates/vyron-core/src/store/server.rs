//! Saved servers, reusable logins and trusted host keys.

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::secret::Secret;
use crate::store::Variable;

/// How VYRON proves who the user is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum Auth {
    /// Without a saved password it is asked for on every connect.
    Password { password: Option<Secret> },
    /// OpenSSH, PKCS#8, PKCS#1 or PuTTY format.
    Key {
        private_key: Secret,
        passphrase: Option<Secret>,
    },
    /// The SSH agent of this computer.
    Agent,
    /// Answers the questions of the server, for example one-time codes.
    Interactive,
}

/// A saved login that several servers can share.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    pub id: String,
    pub label: String,
    pub username: String,
    pub auth: Auth,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum Login {
    Own { username: String, auth: Auth },
    Identity { id: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum Sudo {
    #[default]
    None,
    Passwordless,
    /// Ask, and remember only until disconnect or lock.
    Ask,
    Saved {
        password: Secret,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Server {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub login: Login,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Name of a colour in the interface, empty for none.
    #[serde(default)]
    pub color: String,
    /// Destructive actions need the name typed.
    #[serde(default)]
    pub production: bool,
    /// The core refuses everything that changes this server.
    #[serde(default)]
    pub read_only: bool,
    /// Spikes are recorded, but nobody is told.
    #[serde(default)]
    pub mute_alerts: bool,
    #[serde(default)]
    pub start_folder: String,
    /// Id of the server to connect through.
    #[serde(default)]
    pub jump: Option<String>,
    #[serde(default)]
    pub sudo: Sudo,
    /// Shell for project commands; empty chooses bash when it exists.
    #[serde(default)]
    pub shell: String,
    /// Runs when a terminal opens, before the shell.
    #[serde(default)]
    pub terminal_command: String,
    /// `docker`, `sudo docker` or `podman`; empty finds out by itself.
    #[serde(default)]
    pub container_command: String,
    #[serde(default = "default_keepalive")]
    pub keepalive_seconds: u16,
    #[serde(default)]
    pub legacy_algorithms: bool,
    #[serde(default)]
    pub notes: String,
    /// Folders the user marked.
    #[serde(default)]
    pub bookmarks: Vec<String>,
    /// Values for the placeholders of snippets. Not for passwords.
    #[serde(default)]
    pub variables: Vec<Variable>,
}

fn default_keepalive() -> u16 {
    15
}

/// A host key the user accepted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustedKey {
    pub host: String,
    pub port: u16,
    /// One line in OpenSSH format, without a comment.
    pub key: String,
}

/// Checks what is typed as a host name or address. It never reaches a shell, but a clear
/// message now is better than a confusing connection error later.
pub(crate) fn check_host(host: &str) -> Result<()> {
    let allowed = |c: char| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ':' | '%');
    if host.is_empty() || host.starts_with('-') || !host.chars().all(allowed) {
        return Err(
            Error::invalid_input("The host is not a valid name or address.")
                .with_hint("Enter only the name or address, without ssh:// and without the user."),
        );
    }
    Ok(())
}

pub(crate) fn check_username(username: &str) -> Result<()> {
    if username.is_empty()
        || username
            .chars()
            .any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(Error::invalid_input("Enter the user name to log in with."));
    }
    Ok(())
}

impl Server {
    /// Checks the fields that do not depend on other saved data.
    ///
    /// # Errors
    /// Names the first field that is not usable.
    pub fn validate(&self) -> Result<()> {
        if self.name.trim().is_empty() {
            return Err(Error::invalid_input("Give the server a name."));
        }
        check_host(&self.host)?;
        if self.port == 0 {
            return Err(Error::invalid_input(
                "The port must be between 1 and 65535.",
            ));
        }
        if let Login::Own { username, .. } = &self.login {
            check_username(username)?;
        }
        if !(5..=300).contains(&self.keepalive_seconds) {
            return Err(Error::invalid_input(
                "Keepalive must be between 5 and 300 seconds.",
            ));
        }
        if !matches!(
            self.container_command.as_str(),
            "" | "docker" | "sudo docker" | "podman"
        ) {
            return Err(Error::invalid_input(
                "The container command must be docker, sudo docker or podman.",
            ));
        }
        for variable in &self.variables {
            if !super::is_name(&variable.name) {
                return Err(Error::invalid_input(format!(
                    "“{}” cannot be the name of a variable.",
                    variable.name
                ))
                .with_hint("Use letters, digits, - and _, beginning with a letter."));
            }
        }
        Ok(())
    }
}
