//! Questions to the network, asked from the server: what it reaches, and how fast.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::{Command, Session, json};
use crate::error::{Error, Result};
use crate::metrics::sections;
use crate::ssh::Script;

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum Request {
    /// Addresses, routes and who answers questions about names.
    Look,
}

#[derive(Debug, Serialize)]
struct Setup {
    addresses: Vec<String>,
    routes: Vec<String>,
    resolvers: Vec<String>,
}

/// A test that is watched while it runs.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "tool", rename_all = "snake_case")]
pub(crate) enum Open {
    Ping { host: String },
    Trace { host: String },
    Lookup { host: String, record: String },
    Port { host: String, port: u16 },
    Http { url: String },
}

fn check_host(host: &str) -> Result<()> {
    let fine = !host.is_empty()
        && host.len() <= 253
        && !host.starts_with('-')
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b':'));
    if fine {
        Ok(())
    } else {
        Err(Error::invalid_input("Enter a name or an address."))
    }
}

const RECORDS: [&str; 9] = ["A", "AAAA", "CNAME", "MX", "NS", "TXT", "SOA", "CAA", "PTR"];

impl Open {
    pub(crate) fn command(&self) -> Result<Command> {
        let script = Script::new("exec 2>&1\nPATH=\"$PATH:/usr/sbin:/sbin\"\n");
        let (action, script) = match self {
            Self::Ping { host } => {
                check_host(host)?;
                let text = "exec ping -c 5 \"$host\"";
                ("Ping", script.set("host", host)?.text(text))
            }
            Self::Trace { host } => {
                check_host(host)?;
                let text = include_str!("trace.sh");
                ("Trace a route", script.set("host", host)?.text(text))
            }
            Self::Lookup { host, record } => {
                check_host(host)?;
                if !RECORDS.contains(&record.as_str()) {
                    return Err(Error::invalid_input("VYRON does not know this record."));
                }
                let script = script.set("host", host)?.set("record", record)?;
                ("Look up a name", script.text(include_str!("lookup.sh")))
            }
            Self::Port { host, port } => {
                check_host(host)?;
                let script = script
                    .set("host", host)?
                    .text("port=")
                    .number(*port)
                    .text("\n");
                ("Try a port", script.text(include_str!("port.sh")))
            }
            Self::Http { url } => {
                if !url.starts_with("http://") && !url.starts_with("https://") {
                    return Err(Error::invalid_input(
                        "The address has to begin with http:// or https://.",
                    ));
                }
                let script = script.set("url", url)?;
                ("Try a web address", script.text(include_str!("http.sh")))
            }
        };
        Ok(Command {
            action,
            script,
            root: false,
        })
    }
}

impl crate::core::Request for Request {
    fn changes(&self) -> bool {
        false
    }

    async fn handle(self, session: &Arc<Session>) -> Result<Value> {
        let text = session
            .job("Look at the network", Script::new(include_str!("look.sh")))
            .text()
            .await?;
        let found = sections(&text);
        let lines = |name: &str| {
            found
                .get(name)
                .into_iter()
                .flatten()
                .map(|line| line.trim().to_owned())
                .collect::<Vec<_>>()
        };
        json(Setup {
            addresses: lines("addresses"),
            routes: lines("routes"),
            resolvers: lines("resolvers"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_are_checked() {
        for good in [
            "example.com",
            "10.0.0.1",
            "2001:db8::1",
            "_dmarc.example.com",
        ] {
            assert!(check_host(good).is_ok(), "{good}");
        }
        for bad in ["", "-f", "a b", "a;b", "$(id)", "a/b", "a'b"] {
            assert!(check_host(bad).is_err(), "{bad}");
        }
        let open = Open::Http {
            url: "file:///etc/passwd".to_owned(),
        };
        assert!(open.command().is_err());
    }
}
