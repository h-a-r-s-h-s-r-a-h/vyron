//! Web servers, PHP and the SSH server: their sites and files, a test before every reload,
//! and certificates.

mod read;

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::{Command, Session, failure, json};
use crate::error::{Error, ErrorCode, Result};
use crate::ssh::{Exit, Script};
use crate::store::check_host;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    Nginx,
    Apache,
    Caddy,
    Php,
    Ssh,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum Request {
    /// Web servers, their sites and files.
    List,
    /// Says whether the configuration is right. Reloads after that when asked to.
    Test {
        kind: Kind,
        #[serde(default)]
        reload: bool,
    },
    /// The whole configuration as the program reads it.
    Show { kind: Kind },
    /// Switches a site on or off, tests, and reloads.
    Switch { kind: Kind, path: String, on: bool },
    Certificates {
        /// Certificates that the sites use, besides those of certbot.
        #[serde(default)]
        paths: Vec<String>,
        #[serde(default)]
        root: bool,
    },
    /// The certificate that a site shows to visitors.
    Served { host: String, port: u16 },
}

/// Renews certificates, or only tries it.
#[derive(Debug, Deserialize)]
pub(crate) struct Open {
    dry_run: bool,
}

impl Open {
    pub(crate) const fn changes(&self) -> bool {
        !self.dry_run
    }

    pub(crate) fn command(&self) -> Command {
        Command {
            action: "Renew certificates",
            script: Script::new(if self.dry_run {
                "certbot renew --non-interactive --dry-run 2>&1"
            } else {
                "certbot renew --non-interactive 2>&1"
            }),
            root: true,
        }
    }
}

impl Kind {
    fn from_word(word: &str) -> Option<Self> {
        Some(match word {
            "nginx" => Self::Nginx,
            "apache" => Self::Apache,
            "caddy" => Self::Caddy,
            "php" => Self::Php,
            "ssh" => Self::Ssh,
            _ => return None,
        })
    }

    const fn word(self) -> &'static str {
        match self {
            Self::Nginx => "nginx",
            Self::Apache => "apache",
            Self::Caddy => "caddy",
            Self::Php => "php",
            Self::Ssh => "ssh",
        }
    }

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Nginx => "nginx",
            Self::Apache => "Apache",
            Self::Caddy => "Caddy",
            Self::Php => "PHP-FPM",
            Self::Ssh => "the SSH server",
        }
    }

    /// Whose configuration a file belongs to.
    pub(crate) fn of_file(path: &str) -> Option<Self> {
        const PLACES: [(&str, Kind); 9] = [
            ("/etc/nginx/", Kind::Nginx),
            ("/etc/apache2/", Kind::Apache),
            ("/etc/httpd/", Kind::Apache),
            ("/etc/caddy/", Kind::Caddy),
            ("/etc/php-fpm.conf", Kind::Php),
            ("/etc/php-fpm.d/", Kind::Php),
            ("/etc/ssh/sshd_config", Kind::Ssh),
            ("/etc/php/", Kind::Php),
            ("/etc/php.ini", Kind::Php),
        ];
        PLACES
            .iter()
            .find(|(place, _)| path.starts_with(place))
            .map(|(_, kind)| *kind)
            .filter(|kind| {
                *kind != Self::Php || !path.starts_with("/etc/php/") || path.contains("/fpm/")
            })
    }

    fn script(self) -> Result<Script> {
        Ok(Script::default()
            .set("kind", self.word())?
            .text(include_str!("tools.sh")))
    }

    /// Fails with what the program says when the configuration is wrong. Runs as root, because
    /// keys and logs belong to root.
    pub(crate) async fn test(self, session: &Session) -> Result<String> {
        let output = session
            .job("Test a configuration", self.script()?.text("check 2>&1"))
            .root(true)
            .limit(60)
            .output()
            .await?;
        let said = String::from_utf8_lossy(&output.out).trim().to_owned();
        match output.exit {
            Exit::Code(0) => Ok(said),
            Exit::Code(127) => Err(Error::new(
                ErrorCode::NotSupported,
                format!("The program of {} was not found.", self.name()),
            )),
            Exit::Code(_) => Err(self.wrong(&said)),
            Exit::Signal(_) => Err(failure("Test a configuration", &output)),
        }
    }

    fn wrong(self, said: &str) -> Error {
        Error::new(
            ErrorCode::TestFailed,
            format!("The configuration of {} is not right.", self.name()),
        )
        .with_detail(said)
    }
}

/// A site lies in the folder of its server.
fn check_site(kind: Kind, path: &str) -> Result<()> {
    if matches!(kind, Kind::Nginx | Kind::Apache)
        && Kind::of_file(path) == Some(kind)
        && !path.split('/').any(|part| part == "..")
    {
        Ok(())
    } else {
        Err(Error::invalid_input("This is not a site of this server."))
    }
}

impl crate::core::Request for Request {
    fn changes(&self) -> bool {
        matches!(self, Self::Test { reload: true, .. } | Self::Switch { .. })
    }

    async fn handle(self, session: &Arc<Session>) -> Result<Value> {
        match self {
            Self::List => {
                let script = Script::new("kind=\n")
                    .text(include_str!("tools.sh"))
                    .text(include_str!("list.sh"));
                let text = session
                    .job("List web servers", script)
                    .limit(30)
                    .text()
                    .await?;
                json(read::servers(&text))
            }
            Self::Test { kind, reload } => {
                let said = kind.test(session).await?;
                if reload {
                    session
                        .job("Reload a configuration", kind.script()?.text("again"))
                        .root(true)
                        .limit(60)
                        .done()
                        .await?;
                }
                json(said)
            }
            Self::Show { kind } => {
                let script = kind.script()?.text(include_str!("show.sh"));
                let text = session
                    .job("Show a configuration", script)
                    .root(true)
                    .limit(60)
                    .text()
                    .await?;
                json(text)
            }
            Self::Switch { kind, path, on } => {
                check_site(kind, &path)?;
                let script = kind
                    .script()?
                    .set("path", &path)?
                    .set("on", if on { "yes" } else { "no" })?
                    .text(include_str!("switch.sh"));
                let output = session
                    .job("Switch a site", script)
                    .root(true)
                    .limit(60)
                    .output()
                    .await?;
                match output.exit {
                    Exit::Code(0) => json(()),
                    Exit::Code(95) => {
                        let said = [output.out, output.err].concat();
                        Err(kind
                            .wrong(String::from_utf8_lossy(&said).trim())
                            .with_hint("The change was taken back."))
                    }
                    _ => Err(failure("Switch a site", &output)),
                }
            }
            Self::Certificates { paths, root } => {
                let script = Script::default()
                    .list(&paths)?
                    .text(include_str!("certificates.sh"));
                let text = session
                    .job("List certificates", script)
                    .root(root)
                    .limit(60)
                    .text()
                    .await?;
                json(read::certificates(&text))
            }
            Self::Served { host, port } => {
                check_host(&host)?;
                let address = if host.contains(':') {
                    format!("[{host}]")
                } else {
                    host.clone()
                };
                let script = Script::default()
                    .set("host", &host)?
                    .set("address", address)?
                    .set("port", port.to_string())?
                    .text(include_str!("served.sh"));
                let text = session
                    .job("Look at the certificate of a site", script)
                    .limit(30)
                    .text()
                    .await?;
                json(read::certificates(&text).pop())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_know_their_server() {
        for (path, kind) in [
            ("/etc/nginx/sites-available/default", Some(Kind::Nginx)),
            ("/etc/apache2/apache2.conf", Some(Kind::Apache)),
            ("/etc/php/8.4/fpm/pool.d/www.conf", Some(Kind::Php)),
            ("/etc/php/8.4/cli/php.ini", None),
            ("/etc/ssh/sshd_config.d/x.conf", Some(Kind::Ssh)),
            ("/etc/ssh/ssh_config", None),
            ("/srv/etc/nginx/nginx.conf", None),
        ] {
            assert_eq!(Kind::of_file(path), kind, "{path}");
        }
        assert!(check_site(Kind::Nginx, "/etc/nginx/../passwd").is_err());
        assert!(check_site(Kind::Nginx, "/etc/apache2/x").is_err());
    }
}
