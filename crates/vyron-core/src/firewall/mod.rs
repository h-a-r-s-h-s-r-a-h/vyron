//! Firewall: rules of ufw or firewalld. The way in for VYRON itself is never closed.

mod rules;

use std::net::IpAddr;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::{Session, json};
use crate::error::{Error, ErrorCode, Result};
use crate::metrics::sections;
use crate::ssh::{Probe, Script};

use rules::{Login, Rule, Verdict};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Tool {
    Ufw,
    Firewalld,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum Request {
    Status {
        /// Also the rules the kernel uses.
        #[serde(default)]
        raw: bool,
    },
    Add {
        verdict: Verdict,
        port: String,
        /// `tcp`, `udp`, or empty for both.
        protocol: String,
        /// Empty for everybody.
        from: String,
    },
    Delete {
        id: String,
    },
    Enable {
        /// Adds a rule for the SSH port first, if there is none.
        #[serde(default)]
        allow_ssh: bool,
    },
    Disable,
}

#[derive(Debug, Serialize)]
struct Status {
    tool: Tool,
    active: bool,
    /// What happens to traffic that no rule mentions.
    default: String,
    rules: Vec<Rule>,
    /// The port of this very connection.
    login: Login,
    /// Whether a rule lets this connection in.
    admitted: bool,
    raw: String,
}

impl Status {
    fn parse(tool: Tool, text: &str, login: Login) -> Self {
        let found = sections(text);
        let lines = |name: &str| found.get(name).map(Vec::as_slice).unwrap_or_default();
        let mut apps: Vec<(String, Vec<String>)> = Vec::new();
        for line in lines("apps") {
            if let Some(name) = line.strip_prefix("app ") {
                apps.push((name.to_owned(), Vec::new()));
            } else if let Some((_, ports)) = apps.last_mut() {
                ports.push(line.trim().to_owned());
            }
        }
        let status = lines("status");
        let (active, default, rules) = match tool {
            Tool::Ufw => {
                let policy = status
                    .iter()
                    .find_map(|line| line.strip_prefix("Default: ")?.split(' ').next())
                    .or_else(|| {
                        // Not active: the policy it will have.
                        let word = lines("default").first()?.trim_matches('"');
                        Some(match word {
                            "ACCEPT" => "allow",
                            "REJECT" => "reject",
                            _ => "deny",
                        })
                    });
                (
                    status.contains(&"Status: active"),
                    policy.unwrap_or("deny"),
                    lines("added")
                        .iter()
                        .filter_map(|line| rules::ufw(line, &apps))
                        .collect(),
                )
            }
            Tool::Firewalld => {
                let zone = lines("zone");
                let target = zone
                    .iter()
                    .find_map(|line| line.trim().strip_prefix("target: "));
                let default = match target {
                    Some("ACCEPT") => "allow",
                    Some("DROP") => "deny",
                    _ => "reject",
                };
                (
                    status.contains(&"active"),
                    default,
                    rules::firewalld(zone, &apps),
                )
            }
        };
        let mut status = Self {
            tool,
            active,
            default: default.to_owned(),
            rules,
            login,
            admitted: false,
            raw: text
                .split_once("==> raw <==\n")
                .map(|(_, raw)| raw.to_owned())
                .unwrap_or_default(),
        };
        status.admitted = status.admits(None);
        status
    }

    /// Whether the login gets in, also without one of the rules.
    fn admits(&self, without: Option<&str>) -> bool {
        self.default == "allow"
            || self
                .rules
                .iter()
                .any(|rule| Some(rule.id.as_str()) != without && rule.admits(&self.login))
    }
}

fn shut_out(message: impl Into<String>, port: u16) -> Error {
    Error::invalid_input(message).with_hint(format!(
        "VYRON and everybody else come in through port {port}. Nothing was changed."
    ))
}

/// A server may have both; then the one that runs counts.
fn tool(probe: &Probe, firewalld_runs: bool) -> Result<Tool> {
    if probe.has("ufw") && !firewalld_runs {
        Ok(Tool::Ufw)
    } else if probe.has("firewall-cmd") {
        Ok(Tool::Firewalld)
    } else {
        Err(Error::new(
            ErrorCode::NotSupported,
            "This server has neither ufw nor firewalld.",
        ))
    }
}

fn check_port(port: &str) -> Result<()> {
    let number = |text: &str| text.parse::<u16>().is_ok_and(|port| port > 0);
    let fine = port.split_once(':').map_or_else(
        || number(port),
        |(first, last)| {
            number(first) && number(last) && first.parse::<u16>().ok() < last.parse::<u16>().ok()
        },
    );
    // `+80` is a number for Rust.
    if fine
        && port
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b':')
    {
        Ok(())
    } else {
        Err(Error::invalid_input(
            "Enter a port from 1 to 65535, or a range like 6000:6007.",
        ))
    }
}

fn check_from(from: &str) -> Result<()> {
    let (address, length) = from.split_once('/').unwrap_or((from, "0"));
    let longest = match address.parse::<IpAddr>() {
        Ok(IpAddr::V4(_)) => 32,
        Ok(IpAddr::V6(_)) => 128,
        Err(_) => 0,
    };
    let fine = longest > 0 && length.parse::<u8>().is_ok_and(|bits| bits <= longest);
    if from.is_empty() || fine {
        Ok(())
    } else {
        Err(Error::invalid_input(
            "Enter an address like 203.0.113.7 or a network like 10.0.0.0/8.",
        ))
    }
}

const PATH: &str = "PATH=\"$PATH:/usr/sbin:/sbin\"; LC_ALL=C; export PATH LC_ALL\n";

/// Both what holds now and what holds after a restart.
fn firewalld_change(option: &str) -> Result<Script> {
    Ok(Script::new(PATH).set("rule", option)?.text(
        "if firewall-cmd -q --state 2>/dev/null; then
  firewall-cmd --permanent \"$rule\" && firewall-cmd \"$rule\"
else
  firewall-offline-cmd \"$rule\"
fi",
    ))
}

fn add(
    tool: Tool,
    verdict: Verdict,
    port: &str,
    protocol: &str,
    from: &str,
) -> Result<Vec<Script>> {
    check_port(port)?;
    check_from(from)?;
    if !matches!(protocol, "" | "tcp" | "udp") {
        return Err(Error::invalid_input("The protocol is tcp or udp."));
    }
    if protocol.is_empty() && port.contains(':') {
        return Err(Error::invalid_input(
            "Choose tcp or udp for a range of ports.",
        ));
    }
    let word = match verdict {
        Verdict::Allow => "allow",
        Verdict::Deny => "deny",
        Verdict::Reject => "reject",
        Verdict::Limit => "limit",
    };
    if tool == Tool::Ufw {
        let script = Script::new(PATH).text("ufw ").arg(word)?;
        let from = if from.is_empty() { "any" } else { from };
        let mut script = script.args(["from", from, "to", "any", "port", port])?;
        if !protocol.is_empty() {
            script = script.args(["proto", protocol])?;
        }
        return Ok(vec![script]);
    }
    if verdict == Verdict::Limit {
        return Err(Error::new(
            ErrorCode::NotSupported,
            "VYRON cannot limit logins with firewalld.",
        ));
    }
    let port = port.replace(':', "-");
    let protocols: &[&str] = if protocol.is_empty() {
        &["tcp", "udp"]
    } else {
        &[protocol]
    };
    protocols
        .iter()
        .map(|protocol| {
            if from.is_empty() && verdict == Verdict::Allow {
                return firewalld_change(&format!("--add-port={port}/{protocol}"));
            }
            let source = if from.is_empty() {
                String::new()
            } else {
                let family = if from.contains(':') { "ipv6" } else { "ipv4" };
                format!(" family=\"{family}\" source address=\"{from}\"")
            };
            let end = match verdict {
                Verdict::Deny => "drop",
                Verdict::Reject => "reject",
                _ => "accept",
            };
            firewalld_change(&format!(
                "--add-rich-rule=rule{source} port port=\"{port}\" protocol=\"{protocol}\" {end}"
            ))
        })
        .collect()
}

async fn status(session: &Session, raw: bool) -> Result<Status> {
    // Not known to root, because sudo starts with fresh variables.
    let connection = session
        .job(
            "Look at the firewall",
            Script::new(
                "printf '%s\\n' \"$SSH_CONNECTION\"\nsystemctl is-active firewalld 2>/dev/null\ntrue",
            ),
        )
        .limit(20)
        .text()
        .await?;
    let mut lines = connection.lines();
    let login = Login::parse(lines.next().unwrap_or_default(), session.server().port);
    let tool = tool(&session.probe().await?, lines.next() == Some("active"))?;
    let script = Script::default()
        .set(
            "tool",
            match tool {
                Tool::Ufw => "ufw",
                Tool::Firewalld => "firewalld",
            },
        )?
        .set("raw", if raw { "yes" } else { "no" })?
        .text(include_str!("read.sh"));
    let text = session
        .job("Look at the firewall", script)
        .root(true)
        .limit(60)
        .text()
        .await?;
    Ok(Status::parse(tool, &text, login))
}

async fn change(session: &Session, action: &str, script: Script) -> Result<()> {
    session
        .job(action, script)
        .root(true)
        .limit(60)
        .done()
        .await
}

impl crate::core::Request for Request {
    fn changes(&self) -> bool {
        !matches!(self, Self::Status { .. })
    }

    async fn handle(self, session: &Arc<Session>) -> Result<Value> {
        let raw = matches!(self, Self::Status { raw: true });
        let now = status(session, raw).await?;
        let (tool, port) = (now.tool, now.login.port);
        match self {
            Self::Status { .. } => return json(now),
            Self::Add {
                verdict,
                port: wanted,
                protocol,
                from,
            } => {
                let scripts = add(tool, verdict, &wanted, &protocol, &from)?;
                let rule = Rule {
                    id: String::new(),
                    verdict,
                    incoming: true,
                    port: wanted,
                    protocol,
                    from,
                    to: String::new(),
                    comment: String::new(),
                    opens: Vec::new(),
                };
                if matches!(verdict, Verdict::Deny | Verdict::Reject) && rule.matters(&now.login) {
                    return Err(shut_out("This rule could close the SSH port.", port));
                }
                for script in scripts {
                    change(session, "Add a firewall rule", script).await?;
                }
            }
            Self::Delete { id } => {
                let rule = now.rules.iter().find(|rule| rule.id == id).ok_or_else(|| {
                    Error::new(ErrorCode::NotFound, "This rule no longer exists.")
                })?;
                let opens = matches!(rule.verdict, Verdict::Allow | Verdict::Limit);
                if opens && rule.matters(&now.login) && !now.admits(Some(&id)) {
                    return Err(shut_out("This rule keeps the SSH port open.", port));
                }
                let script = match tool {
                    Tool::Ufw => Script::new(PATH)
                        .text("ufw --force")
                        .args(ufw_delete(&id))?,
                    Tool::Firewalld => firewalld_change(&format!("--remove-{id}"))?,
                };
                change(session, "Delete a firewall rule", script).await?;
            }
            Self::Enable { allow_ssh } => {
                if !now.admitted {
                    if !allow_ssh {
                        return Err(shut_out("No rule lets SSH in.", port));
                    }
                    for script in add(tool, Verdict::Allow, &port.to_string(), "tcp", "")? {
                        change(session, "Add a firewall rule", script).await?;
                    }
                }
                let script = Script::new(PATH).text(match tool {
                    Tool::Ufw => "ufw --force enable",
                    Tool::Firewalld => "systemctl enable --now firewalld",
                });
                change(session, "Switch the firewall on", script).await?;
            }
            Self::Disable => {
                let script = Script::new(PATH).text(match tool {
                    Tool::Ufw => "ufw disable",
                    Tool::Firewalld => "systemctl disable --now firewalld",
                });
                change(session, "Switch the firewall off", script).await?;
            }
        }
        json(())
    }
}

/// `route` stays in front of `delete`. The comment is no part of a rule.
fn ufw_delete(id: &str) -> Vec<String> {
    let mut words = rules::words(id);
    if let Some(comment) = words.iter().rposition(|word| word == "comment") {
        words.truncate(comment);
    }
    let place = usize::from(words.first().is_some_and(|word| word == "route"));
    words.insert(place, "delete".to_owned());
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rule_is_deleted_by_its_words() {
        assert_eq!(
            ufw_delete("allow 80/tcp comment 'a b'"),
            ["delete", "allow", "80/tcp"]
        );
        assert_eq!(
            ufw_delete("route allow 80"),
            ["route", "delete", "allow", "80"]
        );
    }

    #[test]
    fn only_ports_and_addresses() {
        for port in ["22", "6000:6007"] {
            assert!(check_port(port).is_ok(), "{port}");
        }
        for port in ["", "0", "65536", "+80", "80;id", "7:6", "1:2:3", "ssh"] {
            assert!(check_port(port).is_err(), "{port}");
        }
        for from in ["", "10.0.0.1", "10.0.0.0/8", "2001:db8::/32"] {
            assert!(check_from(from).is_ok(), "{from}");
        }
        for from in ["any", "10.0.0.0/33", "10.0.0", "10.0.0.1/x"] {
            assert!(check_from(from).is_err(), "{from}");
        }
    }
}
