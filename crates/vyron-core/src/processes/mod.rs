//! Programs and ports of a server.

mod ports;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::{Session, failure, json, take};
use crate::error::{Error, ErrorCode, Result};
use crate::metrics::{number, sections};
use crate::ssh::{Exit, Script};

/// Between the two readings the first list needs.
const FIRST: Duration = Duration::from_millis(500);
/// Seconds after which the last reading says nothing about now.
const COLD: f64 = 60.0;

const GONE: i32 = 81;
const OWN: i32 = 82;
const MISSING_TOOL: i32 = 83;

/// Processor time of each program at the last reading.
#[derive(Debug, Default)]
pub(crate) struct Times {
    uptime: f64,
    used: HashMap<(u32, u64), f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Process {
    pub pid: u32,
    pub parent: u32,
    pub name: String,
    pub command: String,
    pub user: String,
    /// `R`, `S`, `D`, `Z`, `T` …
    pub state: String,
    /// Percent of one processor, as `top` counts it.
    pub cpu: f64,
    /// Bytes, and percent of all memory.
    pub memory: f64,
    pub memory_percent: f64,
    /// Seconds since it was started.
    pub age: f64,
    /// Tells two programs with the same number apart.
    pub start: u64,
    pub nice: i32,
    pub threads: u32,
    /// Belongs to the connection of VYRON; ending it would end that.
    pub own: bool,
}

/// One line of `/proc/<pid>/stat`.
struct Stat<'a> {
    pid: u32,
    name: &'a str,
    fields: Vec<&'a str>,
}

impl<'a> Stat<'a> {
    fn parse(line: &'a str) -> Option<Self> {
        // The name may contain spaces and brackets, so the last bracket counts.
        let (pid, rest) = line.split_once(" (")?;
        let (name, fields) = rest.rsplit_once(") ")?;
        let fields: Vec<&str> = fields.split_whitespace().collect();
        (fields.len() > 21).then_some(Self {
            pid: pid.parse().ok()?,
            name,
            fields,
        })
    }

    /// A field by its number in `man proc`.
    fn field<T: std::str::FromStr + Default>(&self, index: usize) -> T {
        number(self.fields.get(index - 3).copied())
    }

    fn used(&self) -> f64 {
        self.field::<f64>(14) + self.field::<f64>(15)
    }

    fn key(&self) -> (u32, u64) {
        (self.pid, self.field(22))
    }
}

fn stats<'a>(lines: &[&'a str]) -> Vec<Stat<'a>> {
    let mut seen = HashSet::new();
    lines
        .iter()
        .filter_map(|line| Stat::parse(line))
        .filter(|stat| seen.insert(stat.pid))
        .collect()
}

impl Times {
    fn new(uptime: f64, stats: &[Stat<'_>]) -> Self {
        Self {
            uptime,
            used: stats.iter().map(|stat| (stat.key(), stat.used())).collect(),
        }
    }
}

/// Reads the answer of `list.sh`. Users are still numbers.
fn parse(text: &str, before: &Times) -> Option<(Vec<Process>, Times)> {
    let found = sections(text);
    let lines = |name: &str| found.get(name).map(Vec::as_slice).unwrap_or_default();
    let clock = lines("clock");
    let shell: u32 = number(clock.first().copied());
    let ticks = number::<f64>(clock.get(1).copied()).max(1.0);
    let page: f64 = number(clock.get(2).copied());
    let uptime: f64 = number(clock.get(3)?.split_whitespace().next());
    let total = number::<f64>(clock.get(4)?.split_whitespace().nth(1)) * 1024.0;
    let owners: HashMap<u32, &str> = lines("owners")
        .iter()
        .filter_map(|line| line.split_once(' '))
        .filter_map(|(user, pid)| Some((pid.parse().ok()?, user)))
        .collect();
    let stats = stats(lines("stats"));
    let parents: HashMap<u32, u32> = stats.iter().map(|stat| (stat.pid, stat.field(4))).collect();
    let mut own = HashSet::new();
    let mut pid = shell;
    while pid > 1 && own.insert(pid) {
        pid = parents.get(&pid).copied().unwrap_or(0);
    }
    let elapsed = uptime - before.uptime;
    let processes = stats
        .iter()
        .map(|stat| {
            let start: u64 = stat.field(22);
            #[allow(clippy::cast_precision_loss, reason = "ticks since the start fit")]
            let age = (uptime - start as f64 / ticks).max(0.0);
            // A program that started since the last reading used all its time in between.
            let earlier = before.used.get(&stat.key()).copied().unwrap_or(0.0);
            let command = found
                .get(format!("{}/cmdline", stat.pid).as_str())
                .map(|lines| lines.join(" ").replace('\0', " ").trim().to_owned())
                .filter(|command| !command.is_empty());
            let memory = stat.field::<f64>(24) * page;
            Process {
                pid: stat.pid,
                parent: stat.field(4),
                name: stat.name.to_owned(),
                // Programs of the kernel have no command line.
                command: command.unwrap_or_else(|| format!("[{}]", stat.name)),
                user: owners
                    .get(&stat.pid)
                    .copied()
                    .unwrap_or_default()
                    .to_owned(),
                state: stat.field(3),
                cpu: (stat.used() - earlier).max(0.0) / ticks / elapsed.max(0.01) * 100.0,
                memory,
                memory_percent: if total > 0.0 {
                    memory / total * 100.0
                } else {
                    0.0
                },
                age,
                start,
                nice: stat.field(19),
                threads: stat.field(20),
                own: own.contains(&stat.pid),
            }
        })
        .collect();
    Some((processes, Times::new(uptime, &stats)))
}

/// All programs, with the processor time they use now.
pub(crate) async fn list(session: &Session) -> Result<Vec<Process>> {
    let read = |script: &'static str| {
        session
            .job("Read the list of programs", Script::new(script))
            .repeated()
            .limit(20)
            .text()
    };
    let cold = {
        let text = read("cat /proc/uptime").await?;
        let uptime: f64 = number(text.split_whitespace().next());
        let last = take(&session.processes).uptime;
        last == 0.0 || !(0.0..COLD).contains(&(uptime - last))
    };
    if cold {
        let text = read(include_str!("times.sh")).await?;
        let uptime = number(text.split_whitespace().next());
        let found = sections(&text);
        let lines = found.get("stats").map(Vec::as_slice).unwrap_or_default();
        *take(&session.processes) = Times::new(uptime, &stats(lines));
        tokio::time::sleep(FIRST).await;
    }
    let text = read(include_str!("list.sh")).await?;
    let names = session.names().await?;
    let mut last = take(&session.processes);
    let (mut processes, times) = parse(&text, &last).ok_or_else(|| {
        Error::new(
            ErrorCode::NotSupported,
            "This server does not show its programs.",
        )
        .with_hint("They come from /proc, which only Linux has.")
    })?;
    *last = times;
    drop(last);
    for process in &mut processes {
        if let Ok(user) = process.user.parse() {
            process.user = names.user(user);
        }
    }
    Ok(processes)
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Detail {
    pub folder: Option<String>,
    pub program: Option<String>,
    /// Open files, and how many are allowed.
    pub open_files: Option<u64>,
    pub max_open_files: Option<String>,
    pub limits: Vec<String>,
    /// The systemd unit or container it belongs to.
    pub service: Option<String>,
    /// Names only: the values are often secret, so they never leave the server.
    pub environment: Vec<String>,
}

/// `0::/system.slice/nginx.service` belongs to `nginx.service`.
fn service(groups: &[&str]) -> Option<String> {
    let last = groups.iter().find_map(|line| {
        line.rsplit('/')
            .find(|part| part.ends_with(".service") || part.ends_with(".scope"))
    });
    last.map(str::to_owned)
}

impl Detail {
    fn parse(text: &str) -> Self {
        let found = sections(text);
        let lines = |name: &str| found.get(name).map(Vec::as_slice).unwrap_or_default();
        let first = |name: &str| lines(name).first().map(|line| (*line).to_owned());
        let limits: Vec<String> = lines("limits")
            .iter()
            .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect();
        let mut environment: Vec<String> = lines("environment")
            .iter()
            .map(|line| (*line).to_owned())
            .collect();
        environment.sort_unstable();
        Self {
            folder: first("folder"),
            program: first("program"),
            open_files: first("files").and_then(|count| count.trim().parse().ok()),
            max_open_files: limits
                .iter()
                .find_map(|line| line.strip_prefix("Max open files "))
                .and_then(|rest| rest.split(' ').next())
                .map(str::to_owned),
            limits,
            service: service(lines("groups")),
            environment,
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Signal {
    Term,
    Kill,
    Hup,
    Int,
    Quit,
    Usr1,
    Usr2,
    Stop,
    Cont,
}

impl Signal {
    fn command(self) -> &'static str {
        match self {
            Self::Term => "kill -s TERM",
            Self::Kill => "kill -s KILL",
            Self::Hup => "kill -s HUP",
            Self::Int => "kill -s INT",
            Self::Quit => "kill -s QUIT",
            Self::Usr1 => "kill -s USR1",
            Self::Usr2 => "kill -s USR2",
            Self::Stop => "kill -s STOP",
            Self::Cont => "kill -s CONT",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum Request {
    List,
    Detail {
        pid: u32,
        root: bool,
    },
    Signal {
        pid: u32,
        /// From the list; the number may belong to another program by now.
        start: u64,
        signal: Signal,
        root: bool,
    },
    Renice {
        pid: u32,
        start: u64,
        nice: i32,
        root: bool,
    },
    Ports {
        root: bool,
    },
}

/// Runs a command on one program, if it is still the same one and not needed by VYRON itself.
async fn act(
    session: &Session,
    action: &str,
    (pid, start, root): (u32, u64, bool),
    command: Script,
) -> Result<()> {
    if pid <= 1 {
        return Err(Error::invalid_input(
            "The first program of a server cannot be changed.",
        ));
    }
    let start =
        i64::try_from(start).map_err(|_| Error::invalid_input("There is no such program."))?;
    let script = Script::new("pid=")
        .number(pid)
        .text("\nstart=")
        .number(start)
        .text("\n")
        .text(include_str!("check.sh"))
        .then(&command)
        .text(" \"$pid\"");
    let output = session.job(action, script).root(root).output().await?;
    match output.exit {
        exit if exit.is_success() => Ok(()),
        Exit::Code(GONE) => Err(Error::new(
            ErrorCode::NotFound,
            "This program has already ended.",
        )),
        Exit::Code(OWN) => Err(Error::invalid_input(
            "This program carries the connection of VYRON, so it was left alone.",
        )
        .with_hint("Disconnect from the server instead.")),
        _ => Err(failure(action, &output)),
    }
}

impl crate::core::Request for Request {
    fn changes(&self) -> bool {
        matches!(self, Self::Signal { .. } | Self::Renice { .. })
    }

    async fn handle(self, session: &Arc<Session>) -> Result<Value> {
        match self {
            Self::List => json(list(session).await?),
            Self::Detail { pid, root } => {
                let script = Script::new("pid=")
                    .number(pid)
                    .text("\n")
                    .text(include_str!("detail.sh"));
                let output = session
                    .job("Look at a program", script)
                    .root(root)
                    .output()
                    .await?;
                match output.exit {
                    Exit::Code(GONE) => Err(Error::new(
                        ErrorCode::NotFound,
                        "This program has already ended.",
                    )),
                    _ => json(Detail::parse(&String::from_utf8_lossy(&output.out))),
                }
            }
            Self::Signal {
                pid,
                start,
                signal,
                root,
            } => {
                let command = Script::new(signal.command());
                json(act(session, "Send a signal", (pid, start, root), command).await?)
            }
            Self::Renice {
                pid,
                start,
                nice,
                root,
            } => {
                if !(-20..=19).contains(&nice) {
                    return Err(Error::invalid_input(
                        "The priority must be between -20 and 19.",
                    ));
                }
                let command = Script::new("renice ").number(nice).text(" -p");
                json(act(session, "Change the priority", (pid, start, root), command).await?)
            }
            Self::Ports { root } => json(ports::list(session, root).await?),
        }
    }
}

#[cfg(test)]
mod tests;
