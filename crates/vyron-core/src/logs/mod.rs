//! Logs: files, the journal, messages of the kernel, and older versions of a file.

use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::{Command, Session, json};
use crate::error::{Error, Result};
use crate::files::RemotePath;
use crate::services::check_name;
use crate::ssh::Script;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Level {
    Error,
    Warning,
    Notice,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "what", rename_all = "snake_case")]
enum What {
    /// One or several files. A folder stands for its newest file.
    File {
        paths: Vec<RemotePath>,
    },
    Journal {
        #[serde(default)]
        unit: Option<String>,
        /// This level and worse ones.
        #[serde(default)]
        level: Option<Level>,
        /// Since the server was started.
        #[serde(default)]
        boot: bool,
    },
    Kernel,
    /// A program of Supervisor.
    Supervisor {
        name: String,
    },
    /// Lines of a file and its older, also compressed versions.
    Search {
        path: RemotePath,
        words: String,
    },
}

/// A log, and which part of it.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Open {
    #[serde(default)]
    root: bool,
    #[serde(flatten)]
    what: What,
    #[serde(default)]
    tail: Option<u32>,
    #[serde(default)]
    since: Option<String>,
    #[serde(default)]
    until: Option<String>,
    #[serde(default)]
    follow: bool,
}

/// `2h` becomes `-2h`, `2026-12-30T10:00:00Z` becomes `2026-12-30 10:00:00 UTC`.
fn journal_time(text: &str) -> Result<String> {
    let text = text.trim();
    let digits = text.trim_end_matches(['s', 'm', 'h', 'd']);
    if text.len() == digits.len() + 1
        && !digits.is_empty()
        && digits.bytes().all(|byte| byte.is_ascii_digit())
    {
        // For the journal `m` would be a month in some versions.
        let unit = match &text[digits.len()..] {
            "m" => "min",
            other => other,
        };
        return Ok(format!("-{digits}{unit}"));
    }
    let plain = text.replace('T', " ").replace('Z', " UTC");
    let fine = plain.starts_with(|c: char| c.is_ascii_digit())
        && plain.len() <= 40
        && plain
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | ':' | '.' | '+' | ' '));
    if fine {
        Ok(plain)
    } else {
        Err(Error::invalid_input(
            "Write a time like 2h, 30m or 2026-12-30T10:00:00.",
        ))
    }
}

impl Open {
    fn journal(&self, mut script: Script) -> Result<Script> {
        match self.tail {
            Some(lines) => script = script.text(" -n ").number(lines),
            None if self.follow => script = script.text(" -n 1000"),
            None => {}
        }
        for (option, time) in [(" --since ", &self.since), (" --until ", &self.until)] {
            if let Some(time) = time {
                script = script.text(option).arg(journal_time(time)?)?;
            }
        }
        Ok(if self.follow {
            script.text(" -f")
        } else {
            script
        })
    }

    fn script(&self) -> Result<(&'static str, Script)> {
        const JOURNAL: &str = "exec 2>&1\nexec journalctl --no-pager -o short-iso";
        Ok(match &self.what {
            What::File { paths } => {
                if paths.is_empty() {
                    return Err(Error::invalid_input("Which file?"));
                }
                let script = Script::new(if self.follow {
                    "follow=yes\n"
                } else {
                    "follow=no\n"
                });
                let script = match self.tail {
                    Some(lines) => script.text("lines=").number(lines).text("\n"),
                    None if self.follow => script.text("lines=1000\n"),
                    None => script.text("lines=all\n"),
                };
                let mut script = script.text("set --");
                for path in paths {
                    script = script.text(" ").arg(path)?;
                }
                (
                    "Read a log",
                    script.text("\n").text(include_str!("follow.sh")),
                )
            }
            What::Journal { unit, level, boot } => {
                let mut script = Script::new(JOURNAL);
                if let Some(unit) = unit {
                    check_name(unit)?;
                    script = script.text(" -u ").arg(unit)?;
                }
                script = match level {
                    Some(Level::Error) => script.text(" -p err"),
                    Some(Level::Warning) => script.text(" -p warning"),
                    Some(Level::Notice) => script.text(" -p notice"),
                    None => script,
                };
                if *boot {
                    script = script.text(" -b");
                }
                ("Read the journal", self.journal(script)?)
            }
            What::Kernel => {
                let script =
                    Script::new("command -v journalctl >/dev/null 2>&1 || { dmesg 2>&1; exit; }\n")
                        .text(JOURNAL)
                        .text(" -k");
                ("Read messages of the kernel", self.journal(script)?)
            }
            What::Supervisor { name } => {
                check_name(name)?;
                let script = Script::new("exec 2>&1\nexec supervisorctl tail ")
                    .text(if self.follow { "-f " } else { "-1000000 " })
                    .arg(name)?;
                ("Log of a program", script)
            }
            What::Search { path, words } => {
                if words.is_empty() {
                    return Err(Error::invalid_input("Which words?"));
                }
                let script = Script::new("")
                    .set("file", path)?
                    .set("words", words)?
                    .text("lines=")
                    .number(self.tail.unwrap_or(5000))
                    .text("\n")
                    .text(include_str!("search.sh"));
                ("Search older logs", script)
            }
        })
    }

    pub(crate) fn command(&self) -> Result<Command> {
        let (action, script) = self.script()?;
        Ok(Command {
            action,
            script,
            root: self.root,
        })
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum Request {
    /// Files that are often looked for and exist here.
    Common,
    /// Writes a whole log to a file on this computer.
    Save { log: Open, to: PathBuf },
    /// Empties a file; the program that writes to it goes on.
    Empty {
        path: RemotePath,
        #[serde(default)]
        root: bool,
    },
    /// Counts the lines of an access log.
    Summary {
        path: RemotePath,
        #[serde(default)]
        root: bool,
    },
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
struct Count {
    name: String,
    count: u64,
}

/// What an access log is about; each list has the most frequent first.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
struct Summary {
    total: u64,
    /// Lines that are not from an access log.
    other: u64,
    first: String,
    last: String,
    statuses: Vec<Count>,
    addresses: Vec<Count>,
    paths: Vec<Count>,
    /// Answered with 500 or more.
    broken: Vec<Count>,
    /// Answered with 404.
    missing: Vec<Count>,
}

fn summary(text: &str) -> Summary {
    let mut summary = Summary::default();
    for line in text.lines() {
        let mut words = line.splitn(3, '\t');
        let (Some(kind), Some(count), Some(name)) = (words.next(), words.next(), words.next())
        else {
            continue;
        };
        let count = count.parse().unwrap_or(0);
        let list = match kind {
            "total" => {
                summary.total = count;
                continue;
            }
            "other" => {
                summary.other = count;
                continue;
            }
            "first" => {
                name.clone_into(&mut summary.first);
                continue;
            }
            "last" => {
                name.clone_into(&mut summary.last);
                continue;
            }
            "status" => &mut summary.statuses,
            "address" => &mut summary.addresses,
            "path" => &mut summary.paths,
            "broken" => &mut summary.broken,
            "missing" => &mut summary.missing,
            _ => continue,
        };
        list.push(Count {
            name: name.to_owned(),
            count,
        });
    }
    summary
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct File {
    path: String,
    size: u64,
    /// Seconds since 1970.
    changed: i64,
    readable: bool,
}

fn common(text: &str) -> Vec<File> {
    text.lines()
        .filter_map(|line| {
            let mut words = line.splitn(4, ' ');
            Some(File {
                readable: words.next()? == "1",
                size: words.next()?.parse().ok()?,
                changed: words.next()?.parse().ok()?,
                path: words.next()?.to_owned(),
            })
        })
        .collect()
}

impl crate::core::Request for Request {
    fn changes(&self) -> bool {
        matches!(self, Self::Empty { .. })
    }

    async fn handle(self, session: &Arc<Session>) -> Result<Value> {
        match self {
            Self::Common => {
                let script = Script::new(include_str!("common.sh"));
                let text = session.job("Look for logs", script).text().await?;
                json(common(&text))
            }
            Self::Save { mut log, to } => {
                log.follow = false;
                log.tail = None;
                let (_, script) = log.script()?;
                let size = session
                    .job("Save a log", script)
                    .root(log.root)
                    .no_limit()
                    .to_file(&to)
                    .await?;
                json(size)
            }
            Self::Empty { path, root } => {
                path.check()?;
                let script = Script::new("").set("file", &path)?.text(
                    "[ -f \"$file\" ] || { echo 'This is not a file.' >&2; exit 1; }\n: >\"$file\"",
                );
                session.job("Empty a log", script).root(root).done().await?;
                json(())
            }
            Self::Summary { path, root } => {
                path.check()?;
                let script = Script::new("")
                    .set("file", &path)?
                    .text(include_str!("summary.sh"));
                let text = session
                    .job("Count an access log", script)
                    .root(root)
                    .limit(120)
                    .text()
                    .await?;
                let summary = summary(&text);
                if summary.total == 0 {
                    return Err(Error::invalid_input(
                        "There are no lines of an access log in this file.",
                    )
                    .with_hint(
                        "VYRON knows the usual format of nginx and Apache, and that of Caddy.",
                    ));
                }
                json(summary)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_for_the_journal() {
        assert_eq!(journal_time("2h").unwrap(), "-2h");
        assert_eq!(journal_time("30m").unwrap(), "-30min");
        assert_eq!(
            journal_time("2026-12-30T10:00:00Z").unwrap(),
            "2026-12-30 10:00:00 UTC"
        );
        for bad in ["", "h", "yesterday; id", "--x", "$(id)"] {
            assert!(journal_time(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn common_files_keep_names_with_spaces() {
        let found = common("1 120 1798600000 /var/log/nginx/my site.log\n0 0 1 /var/log/secure\n");
        assert_eq!(found[0].path, "/var/log/nginx/my site.log");
        assert!(!found[1].readable);
    }
}
