//! Accounts of the server, the keys that open them, and who is logged in.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::{Session, json};
use crate::error::{Error, Result};
use crate::metrics::sections;
use crate::ssh::{Exit, Script};

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum Request {
    /// Root also learns which accounts are locked or have ended.
    List {
        #[serde(default)]
        root: bool,
    },
    Sessions,
    /// Ends one of them.
    End {
        pid: u32,
    },
    /// The last logins, good and failed.
    Logins {
        #[serde(default)]
        root: bool,
    },
    Keys {
        user: String,
        #[serde(default)]
        root: bool,
    },
    AddKey {
        user: String,
        key: String,
        #[serde(default)]
        root: bool,
    },
    /// `key` is the whole line, as `keys` returned it.
    RemoveKey {
        user: String,
        key: String,
        #[serde(default)]
        root: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum State {
    Open,
    /// No password works; a key still may.
    Locked,
    NoPassword,
    /// The account has ended.
    Expired,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Account {
    name: String,
    uid: u32,
    home: String,
    shell: String,
    groups: Vec<String>,
    /// Has a shell to log in to.
    may_login: bool,
    /// Nothing when only root could tell.
    state: Option<State>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Login {
    pid: u32,
    user: String,
    /// Empty for connections without a terminal.
    terminal: String,
    from: String,
    /// Seconds since 1970.
    since: i64,
    /// The one VYRON works through.
    own: bool,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Key {
    line: String,
    kind: String,
    comment: String,
    /// What the key may do only, for example `command="…"`.
    options: String,
}

fn accounts(text: &str) -> Vec<Account> {
    let found = sections(text);
    let lines = |name: &str| found.get(name).map(Vec::as_slice).unwrap_or_default();
    let fields = |line: &str| line.split(':').map(str::to_owned).collect::<Vec<_>>();
    let groups: Vec<Vec<String>> = lines("groups").iter().map(|line| fields(line)).collect();
    let shadow: Vec<Vec<String>> = lines("shadow").iter().map(|line| fields(line)).collect();
    let today: i64 = lines("today")
        .first()
        .and_then(|day| day.parse().ok())
        .unwrap_or(0);
    let mut accounts: Vec<Account> = lines("users")
        .iter()
        .filter_map(|line| {
            let line = fields(line);
            let [name, _, uid, gid, _, home, shell] = &line[..] else {
                return None;
            };
            let state = shadow.iter().find(|entry| entry[0] == *name).map(|entry| {
                let ends = entry.get(2).and_then(|day| day.parse::<i64>().ok());
                if ends.is_some_and(|day| day <= today) {
                    State::Expired
                } else {
                    match entry.get(1).map(String::as_str) {
                        Some("!" | "*") => State::Locked,
                        Some("") => State::NoPassword,
                        _ => State::Open,
                    }
                }
            });
            Some(Account {
                uid: uid.parse().ok()?,
                groups: groups
                    .iter()
                    .filter(|group| {
                        group.get(2) == Some(gid)
                            || group
                                .get(3)
                                .is_some_and(|users| users.split(',').any(|user| user == name))
                    })
                    .map(|group| group[0].clone())
                    .collect(),
                may_login: !["nologin", "false", "sync", "halt", "shutdown"]
                    .contains(&shell.rsplit('/').next().unwrap_or_default()),
                name: name.clone(),
                home: home.clone(),
                shell: shell.clone(),
                state,
            })
        })
        .collect();
    accounts.sort_by_key(|account| (!account.may_login, account.uid));
    accounts
}

const KINDS: [&str; 7] = [
    "ssh-ed25519",
    "ssh-rsa",
    "ssh-dss",
    "ecdsa-sha2-nistp256",
    "ecdsa-sha2-nistp384",
    "ecdsa-sha2-nistp521",
    "sk-",
];

fn key(line: &str) -> Option<Key> {
    let line = line.trim();
    if line.starts_with('#') {
        return None;
    }
    let is_kind = |word: &str| KINDS.iter().any(|kind| word.starts_with(kind));
    // Options come first and may contain spaces in quotes.
    let mut start = 0;
    let mut quoted = false;
    let mut place = None;
    for (index, c) in line.char_indices().chain([(line.len(), ' ')]) {
        match c {
            '"' => quoted = !quoted,
            ' ' | '\t' if !quoted => {
                if is_kind(&line[start..index]) {
                    place = Some(start);
                    break;
                }
                start = index + 1;
            }
            _ => {}
        }
    }
    let place = place?;
    let mut words = line[place..].split_whitespace();
    Some(Key {
        line: line.to_owned(),
        kind: words.next()?.to_owned(),
        comment: words.skip(1).collect::<Vec<_>>().join(" "),
        options: line[..place].trim().to_owned(),
    })
}

fn check_user(user: &str) -> Result<()> {
    let fine = !user.is_empty()
        && !user.starts_with('-')
        && user
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '$' | '@'));
    if fine {
        Ok(())
    } else {
        Err(Error::invalid_input("This is not the name of a user."))
    }
}

const REFUSED: i32 = 95;

/// Defines `file`, the list of keys of a user.
fn keys_of(user: &str) -> Result<Script> {
    check_user(user)?;
    Ok(Script::default().set("user", user)?.text(
        "home=$(getent passwd \"$user\" 2>/dev/null || grep \"^$user:\" /etc/passwd) || { echo 'No such user' >&2; exit 1; }
home=$(printf '%s\\n' \"$home\" | cut -d: -f6)
file=\"$home/.ssh/authorized_keys\"\n",
    ))
}

impl crate::core::Request for Request {
    fn changes(&self) -> bool {
        matches!(
            self,
            Self::End { .. } | Self::AddKey { .. } | Self::RemoveKey { .. }
        )
    }

    async fn handle(self, session: &Arc<Session>) -> Result<Value> {
        match self {
            Self::List { root } => {
                let text = session
                    .job("List users", Script::new(include_str!("list.sh")))
                    .root(root)
                    .text()
                    .await?;
                json(accounts(&text))
            }
            Self::Sessions => {
                let text = session
                    .job(
                        "See who is logged in",
                        Script::new(include_str!("sessions.sh")),
                    )
                    .text()
                    .await?;
                json(logins(&text))
            }
            Self::End { pid } => {
                let script = Script::new("pid=")
                    .number(pid)
                    .text("\n")
                    .text(include_str!("end.sh"));
                let output = session
                    .job("End a login", script)
                    .root(true)
                    .output()
                    .await?;
                match output.exit {
                    Exit::Code(0) => json(()),
                    Exit::Code(REFUSED) => Err(Error::invalid_input(
                        "This is the connection of VYRON itself, or no login any more.",
                    )),
                    _ => Err(crate::core::failure("End a login", &output)),
                }
            }
            Self::Logins { root } => {
                let text = session
                    .job("List logins", Script::new(include_str!("logins.sh")))
                    .root(root)
                    .text()
                    .await?;
                let found = sections(&text);
                let part = |name: &str| found.get(name).map(|lines| lines.join("\n"));
                json(serde_json::json!({ "good": part("good"), "failed": part("failed") }))
            }
            Self::Keys { user, root } => {
                let script = keys_of(&user)?
                    .text("[ -d \"$home/.ssh\" ] && [ ! -x \"$home/.ssh\" ] && { echo 'Permission denied' >&2; exit 1; }\n[ -e \"$file\" ] || exit 0\ncat -- \"$file\"");
                let text = session
                    .job("Read login keys", script)
                    .root(root)
                    .text()
                    .await?;
                json(text.lines().filter_map(key).collect::<Vec<_>>())
            }
            Self::AddKey { user, key, root } => {
                let line = key.trim();
                if line.contains('\n') || self::key(line).is_none() {
                    return Err(Error::invalid_input("This is not a public key.").with_hint(
                        "It is one line that begins with ssh-ed25519, ssh-rsa or the like.",
                    ));
                }
                let script = keys_of(&user)?
                    .set("line", line)?
                    .text(include_str!("add.sh"));
                session
                    .job("Add a login key", script)
                    .root(root)
                    .done()
                    .await?;
                json(())
            }
            Self::RemoveKey { user, key, root } => {
                let script = keys_of(&user)?
                    .set("line", key.trim())?
                    .text(include_str!("remove.sh"));
                session
                    .job("Remove a login key", script)
                    .root(root)
                    .done()
                    .await?;
                json(())
            }
        }
    }
}

fn logins(text: &str) -> Vec<Login> {
    let found = sections(text);
    let lines = |name: &str| found.get(name).map(Vec::as_slice).unwrap_or_default();
    // `vyron pts/0 2026-12-30 10:00 (203.0.113.7)`
    let places: Vec<(&str, &str)> = lines("who")
        .iter()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let terminal = words.nth(1)?;
            let from = words.last()?;
            Some((terminal, from.strip_prefix('(')?.strip_suffix(')')?))
        })
        .collect();
    lines("sessions")
        .iter()
        .filter_map(|line| {
            let mut words = line.splitn(4, '|');
            let pid = words.next()?.parse().ok()?;
            let own = words.next()? == "own";
            let since = words.next()?.parse().ok()?;
            let (user, terminal) = words.next()?.trim().rsplit_once('@')?;
            let terminal = if terminal == "notty" { "" } else { terminal };
            Some(Login {
                pid,
                user: user.to_owned(),
                from: places
                    .iter()
                    .find(|(name, _)| *name == terminal)
                    .map(|(_, from)| (*from).to_owned())
                    .unwrap_or_default(),
                terminal: terminal.to_owned(),
                since,
                own,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_accounts() {
        let found = accounts(
            "==> users <==\nroot:x:0:0:root:/root:/bin/bash\nwww-data:x:33:33::/var/www:/usr/sbin/nologin\nanna:x:1000:1000:Anna:/home/anna:/bin/zsh\nold:x:1001:1001::/home/old:/bin/sh\n==> groups <==\nroot:x:0:\nanna:x:1000:\nsudo:x:27:anna,bob\n==> shadow <==\nroot:!:\nanna:$:\nold:$:100\n==> today <==\n20000\n",
        );
        let names: Vec<_> = found.iter().map(|a| (&*a.name, a.state)).collect();
        assert_eq!(
            names,
            [
                ("root", Some(State::Locked)),
                ("anna", Some(State::Open)),
                ("old", Some(State::Expired)),
                ("www-data", None)
            ]
        );
        assert_eq!(found[1].groups, ["anna", "sudo"]);
    }

    #[test]
    fn reads_keys() {
        let found = key("command=\"echo ssh-rsa x\",no-pty ssh-ed25519 AAAA anna at home").unwrap();
        assert_eq!(
            (&*found.kind, &*found.comment),
            ("ssh-ed25519", "anna at home")
        );
        assert_eq!(found.options, "command=\"echo ssh-rsa x\",no-pty");
        assert!(key("# ssh-rsa AAAA").is_none());
        assert!(key("hello").is_none());
        assert_eq!(key("ssh-rsa AAAA").unwrap().comment, "");
    }

    #[test]
    fn reads_sessions() {
        let found = logins(
            "==> who <==\nanna     pts/3        2026-12-30 10:00 (203.0.113.7)\n==> sessions <==\n12|own|100|vyron@notty\n13|other|200|anna@pts/3\n",
        );
        assert!(found[0].own && found[0].terminal.is_empty());
        assert_eq!((&*found[1].from, found[1].own), ("203.0.113.7", false));
    }
}
