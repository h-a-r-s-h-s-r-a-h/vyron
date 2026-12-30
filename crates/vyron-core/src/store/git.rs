//! Accounts for git hosts, and which one was used where.

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::secret::Secret;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum GitAuth {
    /// A personal access token, used over HTTPS.
    Token { token: Secret },
    Key {
        private_key: Secret,
        passphrase: Option<Secret>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitAccount {
    pub id: String,
    pub label: String,
    /// `github.com`, or `git.example.com:8443`.
    pub host: String,
    #[serde(default)]
    pub username: String,
    pub auth: GitAuth,
    /// The name the host reported when the token was checked.
    #[serde(default)]
    pub login: Option<String>,
    /// Picture as a `data:` address, so that showing it needs no network.
    #[serde(default)]
    pub avatar: Option<String>,
}

/// The account last used for a repository. Without an account: the server's own login.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitChoice {
    pub server: String,
    pub path: String,
    pub account: Option<String>,
}

/// Brings what people paste (`https://GitHub.com/`) into the saved form.
fn clean_host(host: &str) -> String {
    let host = host.trim().to_lowercase();
    let host = host
        .strip_prefix("https://")
        .or_else(|| host.strip_prefix("http://"))
        .unwrap_or(&host);
    host.split('/').next().unwrap_or_default().to_owned()
}

impl GitAccount {
    /// Tidies the fields and refuses what cannot work. The host and the name become part of
    /// git options, so only their usual characters are allowed.
    ///
    /// # Errors
    /// Names the first field that is not usable.
    pub fn validate(&mut self) -> Result<()> {
        self.host = clean_host(&self.host);
        let (name, port) = self.host.split_once(':').unwrap_or((&self.host, "443"));
        let valid = !name.is_empty()
            && !name.starts_with(['-', '.'])
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
            && port.parse::<u16>().is_ok_and(|port| port > 0);
        if !valid {
            return Err(Error::invalid_input("The host is not a valid name.")
                .with_hint("Enter only the name, for example github.com."));
        }
        self.username = self.username.trim().to_owned();
        if self
            .username
            .chars()
            .any(|c| c.is_control() || c.is_whitespace())
        {
            return Err(Error::invalid_input("The user name is not valid."));
        }
        if let GitAuth::Token { token } = &mut self.auth {
            let text = token.expose().trim();
            if text.is_empty() || text.chars().any(|c| c.is_control() || c.is_whitespace()) {
                return Err(Error::invalid_input("Paste the token of this account."));
            }
            *token = Secret::new(text);
        }
        self.label = self.label.trim().to_owned();
        if self.label.is_empty() {
            self.label = if self.username.is_empty() {
                self.host.clone()
            } else {
                self.username.clone()
            };
        }
        Ok(())
    }

    /// The host without its port.
    pub(crate) fn host_name(&self) -> &str {
        self.host.split(':').next().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(host: &str, token: &str) -> GitAccount {
        GitAccount {
            id: String::new(),
            label: String::new(),
            host: host.to_owned(),
            username: " octo ".to_owned(),
            auth: GitAuth::Token {
                token: Secret::new(token),
            },
            login: None,
            avatar: None,
        }
    }

    #[test]
    fn hosts_are_tidied_and_checked() {
        let mut good = account("https://GitHub.com/octo", " tok ");
        good.validate().unwrap();
        assert_eq!(
            (good.host.as_str(), good.label.as_str()),
            ("github.com", "octo")
        );
        assert_eq!(
            good.auth,
            GitAuth::Token {
                token: Secret::new("tok")
            }
        );
        assert!(account("git.example.com:8443", "t").validate().is_ok());
        for bad in ["", "-x", "a b", "a'b", "host:0", "host:x", "a=b"] {
            assert!(account(bad, "t").validate().is_err(), "{bad}");
        }
        assert!(account("github.com", " ").validate().is_err());
    }
}
