//! Name, clock and time zone of a server, and the languages installed on it.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::{Session, json};
use crate::error::{Error, Result};
use crate::metrics::sections;
use crate::ssh::Script;

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum Request {
    Look,
    SetName {
        name: String,
    },
    SetZone {
        zone: String,
    },
    /// Versions of languages and tools, as a login shell finds them.
    Runtimes,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Host {
    name: String,
    zone: String,
    zones: Vec<String>,
    /// Seconds the clock of the server is ahead of this computer.
    ahead: i64,
    /// Whether the clock is kept right. Nothing when the server does not say.
    synchronized: Option<bool>,
    /// What keeps it right, in its own words.
    source: Vec<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Runtime {
    name: String,
    version: String,
    path: String,
}

fn epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|time| i64::try_from(time.as_secs()).ok())
        .unwrap_or(0)
}

/// `before` and `after` surround the moment the server looked at its clock.
fn read(text: &str, before: i64, after: i64) -> Host {
    let found = sections(text);
    let lines = |name: &str| found.get(name).map(Vec::as_slice).unwrap_or_default();
    let first = |name: &str| lines(name).first().copied().unwrap_or_default();
    let ahead = match first("clock").parse::<i64>() {
        Ok(there) if there > after => there - after,
        Ok(there) if there < before => there - before,
        _ => 0,
    };
    Host {
        name: first("name").to_owned(),
        zone: first("zone").to_owned(),
        zones: lines("zones")
            .iter()
            .map(|zone| (*zone).to_owned())
            .collect(),
        ahead,
        synchronized: match first("synchronized") {
            "yes" => Some(true),
            "no" => Some(false),
            _ => None,
        },
        source: lines("source")
            .iter()
            .map(|line| (*line).to_owned())
            .collect(),
    }
}

/// `node|/usr/bin/node|v24.1.0`, between whatever the files of the shell print.
fn runtimes(text: &str) -> Vec<Runtime> {
    text.lines()
        .filter_map(|line| {
            let mut words = line.trim_end().strip_prefix("vyron-tool|")?.splitn(3, '|');
            Some(Runtime {
                name: words.next()?.to_owned(),
                path: words.next()?.to_owned(),
                version: words.next()?.trim().to_owned(),
            })
        })
        .collect()
}

fn check_name(name: &str) -> Result<()> {
    let part = |part: &str| {
        !part.is_empty()
            && part.len() <= 63
            && !part.starts_with('-')
            && !part.ends_with('-')
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    };
    if name.len() <= 64 && name.split('.').all(part) {
        Ok(())
    } else {
        Err(Error::invalid_input(
            "A name has letters, digits and hyphens, with dots between its parts.",
        ))
    }
}

fn check_zone(zone: &str) -> Result<()> {
    let fine = !zone.is_empty()
        && !zone.starts_with(['/', '-'])
        && !zone.contains("..")
        && zone
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'_' | b'-' | b'+'));
    if fine {
        Ok(())
    } else {
        Err(Error::invalid_input("This is not a time zone."))
    }
}

impl crate::core::Request for Request {
    fn changes(&self) -> bool {
        matches!(self, Self::SetName { .. } | Self::SetZone { .. })
    }

    async fn handle(self, session: &Arc<Session>) -> Result<Value> {
        match self {
            Self::Look => {
                let before = epoch();
                let text = session
                    .job(
                        "Look at name and clock",
                        Script::new(include_str!("look.sh")),
                    )
                    .text()
                    .await?;
                json(read(&text, before, epoch()))
            }
            Self::SetName { name } => {
                check_name(&name)?;
                let script = Script::default()
                    .set("name", &name)?
                    .text(include_str!("name.sh"));
                session
                    .job("Change the name of the server", script)
                    .root(true)
                    .done()
                    .await?;
                json(())
            }
            Self::SetZone { zone } => {
                check_zone(&zone)?;
                let script = Script::default()
                    .set("zone", &zone)?
                    .text(include_str!("zone.sh"));
                session
                    .job("Change the time zone", script)
                    .root(true)
                    .done()
                    .await?;
                json(())
            }
            Self::Runtimes => {
                let script = Script::default()
                    .set("look", include_str!("runtimes.sh"))?
                    .text(
                        "shell=${SHELL:-/bin/sh}\ncase $shell in */bash | */zsh) \"$shell\" -lic \"$look\" ;; *) sh -lc \"$look\" ;; esac 2>/dev/null </dev/null\ntrue",
                    );
                let text = session
                    .job("Look for languages", script)
                    .limit(90)
                    .text()
                    .await?;
                json(runtimes(&text))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_clock() {
        let text =
            "==> name <==\nweb\n==> zone <==\nUTC\n==> clock <==\n1000\n==> synchronized <==\nno\n";
        assert_eq!(read(text, 999, 1001).ahead, 0);
        assert_eq!(read(text, 900, 910).ahead, 90);
        assert_eq!(read(text, 1100, 1110).ahead, -100);
        assert_eq!(read(text, 0, 0).synchronized, Some(false));
    }

    #[test]
    fn names_and_zones() {
        for good in ["web-1", "web.example.com"] {
            assert!(check_name(good).is_ok());
        }
        for bad in ["", "-a", "a b", "a..b", "a;b"] {
            assert!(check_name(bad).is_err(), "{bad}");
        }
        assert!(check_zone("America/Argentina/Buenos_Aires").is_ok());
        for bad in ["", "/etc/passwd", "../x", "a b"] {
            assert!(check_zone(bad).is_err(), "{bad}");
        }
        let found = runtimes("Welcome!\nvyron-tool|node|/usr/bin/node|v24.1.0\r\n");
        assert_eq!(found[0].version, "v24.1.0");
    }
}
