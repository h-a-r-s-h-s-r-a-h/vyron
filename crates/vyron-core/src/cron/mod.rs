//! Cron: jobs of the user and of root, their schedules in words, and the files of the system.

mod schedule;

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::{Command, Session, json};
use crate::error::{Error, ErrorCode, Result};
use crate::ssh::Script;

use schedule::{Moment, Schedule};

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum Request {
    List {
        #[serde(default)]
        root: bool,
    },
    /// Says a schedule in words. `now` is the clock of the server.
    Explain { schedule: String, now: String },
    /// Replaces the crontab, if it is still `before`.
    Save {
        #[serde(default)]
        root: bool,
        text: String,
        before: String,
    },
}

/// Runs one job now, with the few variables cron gives it.
#[derive(Debug, Deserialize)]
pub(crate) struct Open {
    #[serde(default)]
    root: bool,
    /// The whole crontab, because it may set variables, and the line of the job.
    text: String,
    line: usize,
}

#[derive(Debug, Serialize)]
struct Explained {
    words: String,
    next: Vec<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Job {
    /// Place in the text, from 0.
    line: usize,
    schedule: String,
    /// Only in files of the system.
    user: String,
    command: String,
    /// A job that is commented out.
    enabled: bool,
    words: String,
    next: Vec<String>,
}

#[derive(Debug, Serialize)]
struct SystemFile {
    path: String,
    jobs: Vec<Job>,
}

#[derive(Debug, Serialize)]
struct Crontab {
    text: String,
    jobs: Vec<Job>,
    /// The clock of the server.
    now: String,
    zone: String,
    files: Vec<SystemFile>,
}

/// Takes `count` words off the front.
fn split_words(text: &str, count: usize) -> Option<(&str, &str)> {
    let mut end = 0;
    for _ in 0..count {
        let start = end + text[end..].find(|c: char| !c.is_whitespace())?;
        end = start + text[start..].find(char::is_whitespace)?;
    }
    Some((text[..end].trim(), text[end..].trim()))
}

/// `NAME=value`, with or without quotes.
fn variable(line: &str) -> Option<(&str, &str)> {
    let (name, value) = line.split_once('=')?;
    let name = name.trim();
    let fine = !name.is_empty()
        && !name.starts_with(|c: char| c.is_ascii_digit())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let value = value.trim();
    let bare = ['"', '\'']
        .iter()
        .find_map(|quote| value.strip_prefix(*quote)?.strip_suffix(*quote));
    fine.then_some((name, bare.unwrap_or(value)))
}

/// One line. `None`: not a job. An error: meant as one, but wrong.
fn job(
    line: &str,
    number: usize,
    with_user: bool,
    now: Moment,
) -> std::result::Result<Option<Job>, String> {
    let line = line.trim();
    if line.is_empty() || variable(line).is_some() {
        return Ok(None);
    }
    let (enabled, body) = match line.strip_prefix('#') {
        Some(rest) => (false, rest.trim_start_matches('#').trim()),
        None => (true, line),
    };
    let fields = if body.starts_with('@') { 1 } else { 5 };
    let parsed = split_words(body, fields)
        .ok_or_else(|| "The command is missing.".to_owned())
        .and_then(|(schedule, rest)| Ok((schedule, rest, Schedule::parse(schedule)?)));
    let (schedule, rest, parsed) = match parsed {
        Ok(parsed) => parsed,
        // A comment is a comment.
        Err(_) if !enabled => return Ok(None),
        Err(error) => return Err(error),
    };
    let (user, command) = if with_user {
        split_words(rest, 1).unwrap_or((rest, ""))
    } else {
        ("", rest)
    };
    // Explanations of the fields look like a job that is switched off.
    let explains = !enabled && (with_user || command.starts_with("command to "));
    if explains {
        return Ok(None);
    }
    if command.is_empty() {
        return if enabled {
            Err("The command is missing.".to_owned())
        } else {
            Ok(None)
        };
    }
    Ok(Some(Job {
        line: number,
        schedule: schedule.to_owned(),
        user: user.to_owned(),
        command: command.to_owned(),
        enabled,
        words: parsed.words(),
        next: parsed.next(now, 3),
    }))
}

fn jobs(text: &str, with_user: bool, now: Moment) -> Vec<Job> {
    text.lines()
        .enumerate()
        .filter_map(|(number, line)| job(line, number, with_user, now).ok().flatten())
        .collect()
}

fn check(text: &str) -> Result<()> {
    let start = Moment { days: 0, minute: 0 };
    for (number, line) in text.lines().enumerate() {
        if let Err(error) = job(line, number, false, start) {
            return Err(
                Error::invalid_input(format!("Line {}: {error}", number + 1))
                    .with_hint("Nothing was saved."),
            );
        }
    }
    Ok(())
}

fn read(output: &str) -> Crontab {
    let mut parts: Vec<(&str, Vec<&str>)> = Vec::new();
    for line in output.lines() {
        // After its own heading everything belongs to the crontab.
        let own = parts.last().is_some_and(|(name, _)| *name == "crontab");
        let heading = line
            .strip_prefix("==> ")
            .and_then(|rest| rest.strip_suffix(" <=="))
            .filter(|_| !own);
        match (heading, parts.last_mut()) {
            (Some(name), _) => parts.push((name, Vec::new())),
            (None, Some((_, lines))) => lines.push(line),
            (None, None) => {}
        }
    }
    let part = |name: &str| {
        parts
            .iter()
            .find(|(found, _)| *found == name)
            .map(|(_, lines)| lines.as_slice())
            .unwrap_or_default()
    };
    let clock = part("now");
    let now = clock.first().copied().unwrap_or_default();
    let moment = Moment::parse(now).unwrap_or(Moment { days: 0, minute: 0 });
    let text = part("crontab").join("\n");
    Crontab {
        jobs: jobs(&text, false, moment),
        text,
        now: now.to_owned(),
        zone: clock.get(1).copied().unwrap_or_default().to_owned(),
        files: parts
            .iter()
            .filter_map(|(name, lines)| {
                let path = name.strip_prefix("file ")?;
                let jobs = jobs(&lines.join("\n"), true, moment);
                (!jobs.is_empty()).then(|| SystemFile {
                    path: path.to_owned(),
                    jobs,
                })
            })
            .collect(),
    }
}

/// Cron ends the command at the first `%`; what follows is its input, `%` again for each line.
fn split_input(command: &str) -> (String, String) {
    let mut parts = [String::new(), String::new()];
    let mut place = 0;
    let mut chars = command.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'%') => {
                parts[place].push('%');
                chars.next();
            }
            '%' if place == 0 => place = 1,
            '%' => parts[1].push('\n'),
            _ => parts[place].push(c),
        }
    }
    let [command, input] = parts;
    (command, input)
}

impl Open {
    pub(crate) fn command(&self) -> Result<Command> {
        let start = Moment { days: 0, minute: 0 };
        let found = self
            .text
            .lines()
            .nth(self.line)
            .and_then(|line| job(line, self.line, false, start).ok().flatten())
            .ok_or_else(|| Error::invalid_input("This line is not a job."))?;
        let (command, input) = split_input(&found.command);
        let mut shell = "/bin/sh";
        let mut script = Script::new("cd || exit\n")
            .set("input", &input)?
            .text(
                "printf '%s\\n' \"$input\" | env -i HOME=\"$HOME\" LOGNAME=\"$(id -un)\" USER=\"$(id -un)\" PATH=/usr/bin:/bin SHELL=/bin/sh",
            );
        for (name, value) in self.text.lines().take(self.line).filter_map(variable) {
            if name == "SHELL" {
                shell = value;
            }
            script = script.text(" ").arg(format!("{name}={value}"))?;
        }
        Ok(Command {
            action: "Run a cron job now",
            script: script.text(" ").arg(shell)?.text(" -c ").arg(command)?,
            root: self.root,
        })
    }
}

impl crate::core::Request for Request {
    fn changes(&self) -> bool {
        matches!(self, Self::Save { .. })
    }

    async fn handle(self, session: &Arc<Session>) -> Result<Value> {
        match self {
            Self::List { root } => {
                let script = Script::new(if root { "files=no\n" } else { "files=yes\n" })
                    .text(include_str!("list.sh"));
                let output = session
                    .job("List cron jobs", script)
                    .root(root)
                    .limit(30)
                    .text()
                    .await?;
                json(read(&output))
            }
            Self::Explain { schedule, now } => {
                let parsed = Schedule::parse(&schedule).map_err(Error::invalid_input)?;
                let now = Moment::parse(&now).unwrap_or(Moment { days: 0, minute: 0 });
                json(Explained {
                    words: parsed.words(),
                    next: parsed.next(now, 3),
                })
            }
            Self::Save { root, text, before } => {
                check(&text)?;
                let script = Script::default()
                    .set("before", before.trim_end_matches('\n'))?
                    .set("text", text.trim_end_matches('\n'))?
                    .text(include_str!("save.sh"));
                let output = session
                    .job("Save cron jobs", script)
                    // Commands of jobs may contain passwords.
                    .log_as("crontab - with the new list")
                    .root(root)
                    .limit(30)
                    .output()
                    .await?;
                if output.exit == crate::ssh::Exit::Code(94) {
                    return Err(Error::new(
                        ErrorCode::FileChanged,
                        "The jobs were changed on the server after you opened them.",
                    )
                    .with_hint("Nothing was saved. Read them again."));
                }
                crate::files::check("Save cron jobs", output)?;
                json(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listing_is_read() {
        let output = "==> now <==\n2026-12-30 10:05\nCET\n==> file /etc/crontab <==\nSHELL=/bin/sh\n# *  *  *  *  * user-name command to be executed\n17 *\t* * *\troot\tcd / && run-parts /etc/cron.hourly\n\n==> file /etc/cron.d/empty <==\n# nothing\n\n==> crontab <==\n# m h  dom mon dow   command\nMAILTO=\"\"\n0 3 * * * /srv/backup.sh  --all\n#@daily echo off\n==> file x <==\n";
        let found = read(output);
        assert_eq!(found.zone, "CET");
        assert_eq!(found.files.len(), 1);
        assert_eq!(found.files[0].jobs[0].user, "root");
        assert_eq!(
            found.files[0].jobs[0].command,
            "cd / && run-parts /etc/cron.hourly"
        );
        let [backup, off] = &found.jobs[..] else {
            panic!("{:?}", found.jobs)
        };
        assert_eq!((backup.line, backup.enabled), (2, true));
        assert_eq!(backup.command, "/srv/backup.sh  --all");
        assert_eq!(backup.next[0], "Thu 2026-12-31 03:00");
        assert_eq!(
            (off.line, off.enabled, &*off.command),
            (3, false, "echo off")
        );
        assert!(found.text.ends_with("==> file x <=="));
    }

    #[test]
    fn a_wrong_line_is_named() {
        assert!(check("# hello\n\nA=1\n* * * * * x\n@reboot y").is_ok());
        for (text, line) in [
            ("\n61 * * * * x", "Line 2"),
            ("* * * * *", "Line 1"),
            ("hello", "Line 1"),
        ] {
            assert!(check(text).unwrap_err().message.starts_with(line), "{text}");
        }
    }

    #[test]
    fn percent_signs_like_cron() {
        let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(split_input(r"date +\%F"), pair("date +%F", ""));
        assert_eq!(
            split_input("mail me%hello%you"),
            pair("mail me", "hello\nyou")
        );
    }
}
