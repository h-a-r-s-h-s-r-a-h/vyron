//! Ports on which something listens.

use serde::Serialize;

use super::MISSING_TOOL;
use crate::core::{Session, failure};
use crate::error::{Error, ErrorCode, Result};
use crate::ssh::{Exit, Script};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Listener {
    pub pid: u32,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Port {
    /// `tcp` or `udp`.
    pub protocol: String,
    /// `0.0.0.0`, `127.0.0.1`, `::` …
    pub address: String,
    pub port: u16,
    /// Empty when this user may not see who listens.
    pub listeners: Vec<Listener>,
}

/// `users:(("nginx",pid=12,fd=6),("nginx",pid=13,fd=6))`
fn from_ss(text: &str) -> Vec<Listener> {
    let mut found: Vec<Listener> = Vec::new();
    for part in text.split("(\"").skip(1) {
        let Some((name, rest)) = part.split_once("\",pid=") else {
            continue;
        };
        let pid = rest.split(|c: char| !c.is_ascii_digit()).next();
        if let Some(pid) = pid.and_then(|pid| pid.parse().ok())
            && !found.iter().any(|known| known.pid == pid)
        {
            found.push(Listener {
                pid,
                name: name.to_owned(),
            });
        }
    }
    found
}

/// `12/nginx: master`
fn from_netstat(text: &str) -> Vec<Listener> {
    text.split_once('/')
        .and_then(|(pid, name)| {
            Some(Listener {
                pid: pid.trim().parse().ok()?,
                name: name.trim().trim_end_matches(':').to_owned(),
            })
        })
        .into_iter()
        .collect()
}

pub(super) fn parse(text: &str) -> Vec<Port> {
    let (tool, rows) = text.split_once('\n').unwrap_or((text, ""));
    let mut found: Vec<Port> = Vec::new();
    for line in rows.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some(protocol) = words.first().map(|word| word.trim_end_matches('6')) else {
            continue;
        };
        if !matches!(protocol, "tcp" | "udp") {
            continue;
        }
        let (local, listeners) = if tool == "ss" {
            let users = line.split_once("users:(").map(|(_, users)| users);
            (words.get(4), users.map(from_ss).unwrap_or_default())
        } else {
            // Without a state there is one column less.
            let at = if protocol == "tcp" { 6 } else { 5 };
            (
                words.get(3),
                from_netstat(&words.get(at..).unwrap_or_default().join(" ")),
            )
        };
        let Some((address, port)) = local.and_then(|local| local.rsplit_once(':')) else {
            continue;
        };
        let Ok(port) = port.parse() else { continue };
        let address = address.trim_start_matches('[').trim_end_matches(']');
        let entry = Port {
            protocol: protocol.to_owned(),
            address: if address == "*" { "::" } else { address }.to_owned(),
            port,
            listeners,
        };
        // Several threads may listen on the same socket address.
        match found.iter_mut().find(|known| {
            (&known.protocol, &known.address, known.port) == (&entry.protocol, &entry.address, port)
        }) {
            Some(known) => {
                for listener in entry.listeners {
                    if !known.listeners.contains(&listener) {
                        known.listeners.push(listener);
                    }
                }
            }
            None => found.push(entry),
        }
    }
    found.sort_by(|a, b| (a.port, &a.protocol, &a.address).cmp(&(b.port, &b.protocol, &b.address)));
    found
}

pub(super) async fn list(session: &Session, root: bool) -> Result<Vec<Port>> {
    let action = "Read the open ports";
    let output = session
        .job(action, Script::new(include_str!("ports.sh")))
        .repeated()
        .root(root)
        .output()
        .await?;
    match output.exit {
        Exit::Code(MISSING_TOOL) => Err(Error::new(
            ErrorCode::NotSupported,
            "This server has neither ss nor netstat.",
        )
        .with_hint(
            "Install the package iproute2 (Debian, Alpine) or iproute (Fedora and others).",
        )),
        exit if exit.is_success() => Ok(parse(&String::from_utf8_lossy(&output.out))),
        _ => Err(failure(action, &output)),
    }
}
