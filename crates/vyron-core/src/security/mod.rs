//! A check-up that only reads, and the addresses fail2ban shut out.

use std::net::IpAddr;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::{Session, json};
use crate::error::{Error, ErrorCode, Result};
use crate::metrics::sections;
use crate::ssh::Script;

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum Request {
    Check {
        #[serde(default)]
        root: bool,
    },
    /// What fail2ban watches, and whom it shut out.
    Jails,
    Ban {
        jail: String,
        address: IpAddr,
    },
    Unban {
        jail: String,
        address: IpAddr,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
enum Level {
    Bad,
    Notice,
    /// Only root could tell.
    Unknown,
    Good,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Finding {
    id: &'static str,
    level: Level,
    title: String,
    /// Why it matters and what to do.
    detail: &'static str,
    lines: Vec<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Jail {
    name: String,
    failed: u32,
    /// Since fail2ban was started.
    total: u32,
    banned: Vec<String>,
}

/// Services that should not be open to everybody.
const PRIVATE: [(u16, &str); 9] = [
    (2375, "Docker"),
    (3306, "MySQL"),
    (5432, "PostgreSQL"),
    (5672, "RabbitMQ"),
    (6379, "Redis"),
    (9200, "Elasticsearch"),
    (11211, "Memcached"),
    (27017, "MongoDB"),
    (5984, "CouchDB"),
];

#[allow(clippy::too_many_lines, reason = "one part per finding")]
fn findings(text: &str) -> Vec<Finding> {
    let found = sections(text);
    let lines = |name: &str| found.get(name).map(Vec::as_slice).unwrap_or_default();
    let own = |name: &str| {
        lines(name)
            .iter()
            .map(|line| (*line).to_owned())
            .collect::<Vec<_>>()
    };
    let mut list = Vec::new();
    let mut add = |id, level, title: String, detail, lines| {
        list.push(Finding {
            id,
            level,
            title,
            detail,
            lines,
        });
    };
    let is_root = lines("root").first() == Some(&"yes");

    // The first value counts, as for the SSH server.
    let setting = |name: &str| {
        lines("sshd").iter().find_map(|line| {
            let mut words = line.split_whitespace();
            words
                .next()
                .is_some_and(|word| word.eq_ignore_ascii_case(name))
                .then(|| words.next().unwrap_or_default().to_ascii_lowercase())
        })
    };
    let knows_sshd = lines("sshd").len() > 1 || lines("sshd").first() == Some(&"effective");
    let passwords = setting("passwordauthentication").is_none_or(|value| value == "yes");
    let root = setting("permitrootlogin").unwrap_or_else(|| "prohibit-password".to_owned());
    if knows_sshd {
        if root == "no" {
            add(
                "root_login",
                Level::Good,
                "root cannot log in through SSH".to_owned(),
                "",
                vec![],
            );
        } else if root == "yes" && passwords {
            add(
                "root_login",
                Level::Bad,
                "root can log in with a password".to_owned(),
                "Every attacker tries this name first. Set PermitRootLogin to no, or to prohibit-password when root needs a key.",
                vec![],
            );
        } else {
            add(
                "root_login",
                Level::Notice,
                "root can log in with a key".to_owned(),
                "A user of your own with sudo leaves better traces of who did what.",
                vec![],
            );
        }
        if passwords {
            add(
                "passwords",
                Level::Notice,
                "SSH accepts passwords".to_owned(),
                "Passwords can be guessed, keys cannot. First switch every login to a key, then set PasswordAuthentication to no.",
                vec![],
            );
        } else {
            add(
                "passwords",
                Level::Good,
                "SSH accepts keys only".to_owned(),
                "",
                vec![],
            );
        }
        if setting("permitemptypasswords").as_deref() == Some("yes") {
            add(
                "empty_allowed",
                Level::Bad,
                "SSH accepts empty passwords".to_owned(),
                "Set PermitEmptyPasswords to no.",
                vec![],
            );
        }
    } else {
        add(
            "root_login",
            Level::Unknown,
            "The settings of the SSH server could not be read".to_owned(),
            "Check again with sudo.",
            vec![],
        );
    }

    match lines("firewall").first().copied() {
        Some("off") => add(
            "firewall",
            Level::Notice,
            "The firewall is off".to_owned(),
            "Every service that listens can be reached, unless your provider has a firewall of its own.",
            vec![],
        ),
        Some("none") => add(
            "firewall",
            Level::Notice,
            "No firewall was found".to_owned(),
            "Install ufw or firewalld, unless your provider has a firewall of its own.",
            vec![],
        ),
        Some(name) => {
            let name = if name == "rules" {
                "kernel rules"
            } else {
                name
            };
            add(
                "firewall",
                Level::Good,
                format!("The firewall is on ({name})"),
                "",
                vec![],
            );
        }
        None => add(
            "firewall",
            Level::Unknown,
            "Only root can tell whether there is a firewall".to_owned(),
            "Check again with sudo.",
            vec![],
        ),
    }

    let mut open: Vec<String> = lines("ports")
        .iter()
        .filter_map(|address| {
            let (host, port) = address.rsplit_once(':')?;
            let everybody = matches!(host, "0.0.0.0" | "*" | "[::]" | "::" | "");
            let port: u16 = port.parse().ok()?;
            let (_, name) = PRIVATE.iter().find(|(number, _)| *number == port)?;
            everybody.then(|| format!("{name} on port {port}"))
        })
        .collect();
    open.sort();
    open.dedup();
    if open.is_empty() {
        add(
            "ports",
            Level::Good,
            "No database listens to everybody".to_owned(),
            "",
            open,
        );
    } else {
        add(
            "ports",
            Level::Bad,
            "Databases listen to everybody".to_owned(),
            "Let them listen on 127.0.0.1 only and use a tunnel. A port that Docker publishes goes past ufw: publish it as 127.0.0.1:3306:3306.",
            open,
        );
    }

    let secrets = own("secrets");
    if secrets.is_empty() {
        add(
            "secrets",
            if is_root { Level::Good } else { Level::Unknown },
            if is_root {
                "Files with secrets are private".to_owned()
            } else {
                "No open files with secrets where this user may look".to_owned()
            },
            if is_root {
                ""
            } else {
                "Check again with sudo to look everywhere."
            },
            secrets,
        );
    } else {
        add(
            "secrets",
            Level::Bad,
            "Every user of the server can read these secrets".to_owned(),
            "Take the rights of others away: chmod o-r. Check that the web server still can read what it needs.",
            secrets,
        );
    }

    match lines("updates")
        .first()
        .and_then(|count| count.parse::<u32>().ok())
    {
        Some(0) => add(
            "updates",
            Level::Good,
            "No security updates are waiting".to_owned(),
            "",
            vec![],
        ),
        Some(count) => add(
            "updates",
            Level::Notice,
            format!(
                "{count} security {} waiting",
                if count == 1 {
                    "update is"
                } else {
                    "updates are"
                }
            ),
            "Install them under Updates.",
            vec![],
        ),
        None => {}
    }

    match lines("fail2ban").first().copied() {
        Some("on") => add(
            "fail2ban",
            Level::Good,
            "fail2ban is running".to_owned(),
            "",
            vec![],
        ),
        Some("off") => add(
            "fail2ban",
            Level::Notice,
            "fail2ban is installed but not running".to_owned(),
            "Start it under Services.",
            vec![],
        ),
        _ if passwords => add(
            "fail2ban",
            Level::Notice,
            "Nothing shuts out who guesses passwords".to_owned(),
            "Install fail2ban, or accept keys only.",
            vec![],
        ),
        _ => {}
    }

    let admins = own("admins");
    if !admins.is_empty() {
        add(
            "admins",
            Level::Bad,
            "Other accounts have all rights of root".to_owned(),
            "Their user id is 0. That is rarely wanted and a usual trace of an intruder.",
            admins,
        );
    }
    let empty = own("empty");
    if !empty.is_empty() {
        add(
            "empty",
            Level::Bad,
            "Accounts without a password".to_owned(),
            "Give them one with passwd, or lock them with passwd -l.",
            empty,
        );
    }
    if let Some(sudoers) = found.get("sudoers") {
        if sudoers.contains(&"WRONG") {
            add(
                "sudoers",
                Level::Bad,
                "The configuration of sudo has a mistake".to_owned(),
                "Correct it with visudo while you still have a session with root.",
                own("sudoers")
                    .into_iter()
                    .filter(|line| line != "WRONG")
                    .collect(),
            );
        } else {
            add(
                "sudoers",
                Level::Good,
                "The configuration of sudo is right".to_owned(),
                "",
                vec![],
            );
        }
    }

    if let Some(state) = lines("mac").first() {
        let denials = own("denials");
        add(
            "mac",
            if denials.is_empty() {
                Level::Good
            } else {
                Level::Notice
            },
            if denials.is_empty() {
                (*state).to_owned()
            } else {
                format!("{state}, and it refused something")
            },
            if denials.is_empty() {
                ""
            } else {
                "When a program cannot reach a file although the rights are fine, this is why."
            },
            denials,
        );
    }
    list.sort_by_key(|finding| finding.level);
    list
}

fn jails(text: &str) -> Vec<Jail> {
    let mut jails: Vec<Jail> = Vec::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("jail ") {
            jails.push(Jail {
                name: name.to_owned(),
                failed: 0,
                total: 0,
                banned: Vec::new(),
            });
        }
        let (Some(jail), Some((label, value))) = (jails.last_mut(), line.split_once(':')) else {
            continue;
        };
        let value = value.trim();
        if label.ends_with("Currently failed") {
            jail.failed = value.parse().unwrap_or(0);
        } else if label.ends_with("Total banned") {
            jail.total = value.parse().unwrap_or(0);
        } else if label.ends_with("Banned IP list") {
            jail.banned = value.split_whitespace().map(str::to_owned).collect();
        }
    }
    jails
}

fn check_jail(jail: &str) -> Result<()> {
    let fine = !jail.is_empty()
        && !jail.starts_with('-')
        && jail
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'));
    if fine {
        Ok(())
    } else {
        Err(Error::invalid_input("This is not the name of a jail."))
    }
}

async fn set(session: &Session, jail: &str, action: &'static str, address: IpAddr) -> Result<()> {
    check_jail(jail)?;
    let script = Script::new("fail2ban-client set ")
        .args([jail, action, &address.to_string()])?
        .text(" >/dev/null");
    session
        .job("Change who is shut out", script)
        .root(true)
        .done()
        .await
}

impl crate::core::Request for Request {
    fn changes(&self) -> bool {
        matches!(self, Self::Ban { .. } | Self::Unban { .. })
    }

    async fn handle(self, session: &Arc<Session>) -> Result<Value> {
        match self {
            Self::Check { root } => {
                let text = session
                    .job("Check the security", Script::new(include_str!("check.sh")))
                    .root(root)
                    .limit(180)
                    .text()
                    .await?;
                json(findings(&text))
            }
            Self::Jails => {
                let script = Script::new(
                    "command -v fail2ban-client >/dev/null 2>&1 || exit 0
list=$(fail2ban-client status) || exit 1
printf '%s\\n' \"$list\" | sed -n 's/.*Jail list:[[:space:]]*//p' | tr ', ' '\\n\\n' | grep . | while read -r jail; do
  printf 'jail %s\\n' \"$jail\"; fail2ban-client status \"$jail\"
done",
                );
                let text = session
                    .job("Look at fail2ban", script)
                    .root(true)
                    .text()
                    .await?;
                json(jails(&text))
            }
            Self::Ban { jail, address } => {
                // Not known to root, because sudo starts with fresh variables.
                let own = session
                    .job(
                        "See where VYRON comes from",
                        Script::new("printf '%s\\n' \"${SSH_CONNECTION%% *}\""),
                    )
                    .text()
                    .await?;
                if own.trim().parse::<IpAddr>().map(|own| own.to_canonical())
                    == Ok(address.to_canonical())
                {
                    return Err(
                        Error::new(ErrorCode::InvalidInput, "This is your own address.")
                            .with_hint("You would shut yourself out. Nothing was changed."),
                    );
                }
                json(set(session, &jail, "banip", address).await?)
            }
            Self::Unban { jail, address } => json(set(session, &jail, "unbanip", address).await?),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(list: &[Finding], id: &str) -> Option<Level> {
        list.iter().find(|f| f.id == id).map(|f| f.level)
    }

    #[test]
    fn a_careless_server() {
        let list = findings(
            "==> root <==\nyes\n==> sshd <==\neffective\npermitrootlogin yes\npasswordauthentication yes\n==> firewall <==\noff\n==> fail2ban <==\nnone\n==> updates <==\n3\n==> ports <==\n0.0.0.0:22\n127.0.0.1:5432\n*:6379\n==> secrets <==\n/srv/shop/.env\n==> admins <==\nghost\n==> empty <==\n==> sudoers <==\n/etc/sudoers: parsed OK\n",
        );
        for id in ["root_login", "ports", "secrets", "admins"] {
            assert_eq!(level(&list, id), Some(Level::Bad), "{id}");
        }
        for id in ["passwords", "firewall", "fail2ban", "updates"] {
            assert_eq!(level(&list, id), Some(Level::Notice), "{id}");
        }
        assert_eq!(level(&list, "sudoers"), Some(Level::Good));
        assert_eq!(level(&list, "empty"), None);
        let ports = list.iter().find(|f| f.id == "ports").unwrap();
        assert_eq!(ports.lines, ["Redis on port 6379"]);
        assert_eq!(list[0].level, Level::Bad);
    }

    #[test]
    fn a_careful_server_seen_without_root() {
        let list = findings(
            "==> root <==\nno\n==> sshd <==\nfiles\nPasswordAuthentication no\nPasswordAuthentication yes\n==> fail2ban <==\nnone\n==> ports <==\n127.0.0.1:3306\n==> secrets <==\n==> mac <==\nAppArmor on\n==> denials <==\n",
        );
        assert_eq!(level(&list, "passwords"), Some(Level::Good));
        assert_eq!(level(&list, "root_login"), Some(Level::Notice));
        assert_eq!(level(&list, "firewall"), Some(Level::Unknown));
        assert_eq!(level(&list, "secrets"), Some(Level::Unknown));
        assert_eq!(level(&list, "fail2ban"), None);
        assert_eq!(level(&list, "mac"), Some(Level::Good));
    }

    #[test]
    fn reads_jails() {
        let found = jails(
            "jail sshd\nStatus for the jail: sshd\n|- Filter\n|  |- Currently failed:\t2\n|  `- File list:\t/var/log/auth.log\n`- Actions\n   |- Currently banned:\t1\n   |- Total banned:\t5\n   `- Banned IP list:\t203.0.113.9 2001:db8::7\n",
        );
        assert_eq!((found[0].failed, found[0].total), (2, 5));
        assert_eq!(found[0].banned, ["203.0.113.9", "2001:db8::7"]);
        assert!(check_jail("sshd; id").is_err());
    }
}
