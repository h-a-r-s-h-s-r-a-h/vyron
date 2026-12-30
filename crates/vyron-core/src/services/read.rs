//! Reads what the managers of services say.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::metrics::number;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum State {
    Running,
    /// Did its work and ended well.
    Done,
    Stopped,
    Failed,
    /// Starting or stopping.
    Changing,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub(super) struct Service {
    /// What commands use.
    pub id: String,
    pub name: String,
    pub description: String,
    pub state: State,
    /// The word of the manager itself.
    pub said: String,
    /// Starts with the server; unknown when the manager does not say.
    pub enabled: Option<bool>,
    /// Neither enabled nor disabled: something else starts it.
    pub fixed: bool,
    pub memory: Option<u64>,
    pub cpu: Option<f64>,
    pub restarts: u64,
    /// Seconds it has been running.
    pub age: Option<f64>,
    pub pid: Option<u32>,
    /// Files it writes to.
    pub logs: Vec<String>,
}

/// What follows `==> name <==`, with its empty lines.
pub(super) fn part<'a>(text: &'a str, name: &str) -> &'a str {
    let heading = format!("==> {name} <==\n");
    let Some(start) = text.find(&heading).map(|index| index + heading.len()) else {
        return "";
    };
    let rest = &text[start..];
    if rest.starts_with("==> ") {
        return "";
    }
    rest.find("\n==> ").map_or(rest, |end| &rest[..=end])
}

impl Service {
    fn new(name: &str, state: State, said: &str) -> Self {
        Self {
            id: name.to_owned(),
            name: name.to_owned(),
            description: String::new(),
            state,
            said: said.to_owned(),
            enabled: None,
            fixed: false,
            memory: None,
            cpu: None,
            restarts: 0,
            age: None,
            pid: None,
            logs: Vec::new(),
        }
    }
}

pub(super) const UNIT_FIELDS: &str = "Id,Description,LoadState,ActiveState,SubState,UnitFileState,MemoryCurrent,MainPID,NRestarts,ActiveEnterTimestampMonotonic";
pub(super) const TIMER_FIELDS: &str = "Id,Description,ActiveState,UnitFileState,Unit,NextElapseUSecRealtime,NextElapseUSecMonotonic,LastTriggerUSec,TimersCalendar,TimersMonotonic";

/// Blocks of `Name=value`, with an empty line between them.
fn blocks(text: &str) -> impl Iterator<Item = HashMap<&str, &str>> {
    text.split("\n\n")
        .map(|block| {
            block
                .lines()
                .filter_map(|line| line.split_once('='))
                .collect()
        })
        .filter(|block: &HashMap<_, _>| !block.is_empty())
}

fn enabled(state: &str) -> (Option<bool>, bool) {
    match state {
        "enabled" | "enabled-runtime" | "linked" | "alias" => (Some(true), false),
        "disabled" => (Some(false), false),
        _ => (None, true),
    }
}

pub(super) fn systemd(text: &str) -> Vec<Service> {
    let part = |name| part(text, name);
    let uptime: f64 = number(part("uptime").split_whitespace().next());
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    for unit in blocks(part("units")) {
        let field = |name: &str| unit.get(name).copied().unwrap_or_default();
        // A unit that others mention but that is not installed.
        if field("LoadState") == "not-found" || field("Id").is_empty() {
            continue;
        }
        let (active, sub) = (field("ActiveState"), field("SubState"));
        let state = match (active, sub) {
            ("active", "exited") => State::Done,
            ("active" | "reloading", _) => State::Running,
            ("failed", _) => State::Failed,
            ("activating" | "deactivating", _) => State::Changing,
            ("inactive", _) => State::Stopped,
            _ => State::Unknown,
        };
        let id = field("Id");
        let mut service = Service::new(id, state, sub);
        service.name = id.trim_end_matches(".service").to_owned();
        field("Description").clone_into(&mut service.description);
        (service.enabled, service.fixed) = enabled(field("UnitFileState"));
        service.restarts = number(Some(field("NRestarts")));
        if state == State::Running {
            // The highest number means that nobody counts.
            service.memory = field("MemoryCurrent")
                .parse()
                .ok()
                .filter(|m| *m != u64::MAX);
            service.pid = field("MainPID").parse().ok().filter(|pid| *pid != 0);
            let started: f64 = number(Some(field("ActiveEnterTimestampMonotonic")));
            service.age = (started > 0.0).then_some((uptime - started / 1e6).max(0.0));
        }
        seen.insert(id.to_owned());
        found.push(service);
    }
    for line in part("files").lines() {
        let mut words = line.split_whitespace();
        let (Some(id), Some(state)) = (words.next(), words.next()) else {
            continue;
        };
        // `name@.service` is only a pattern for others.
        if seen.contains(id) || id.contains("@.") || state == "alias" {
            continue;
        }
        let mut service = Service::new(id, State::Stopped, "not loaded");
        service.name = id.trim_end_matches(".service").to_owned();
        (service.enabled, service.fixed) = enabled(state);
        found.push(service);
    }
    found
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub(super) struct Timer {
    pub id: String,
    pub description: String,
    pub active: bool,
    pub enabled: Option<bool>,
    /// What it starts.
    pub unit: String,
    /// As the server writes it: `*-*-* 06:00:00` or `15min after boot`.
    pub when: String,
    pub next: String,
    pub last: String,
}

pub(super) fn timers(text: &str) -> Vec<Timer> {
    // `{ OnCalendar=*-*-* 06:00:00 ; next_elapse=… }`, once for each rule.
    let rules = |text: &str| {
        text.split('{')
            .filter_map(|rule| {
                let (kind, rest) = rule.split_once('=')?;
                let value = rest.split(" ;").next()?.trim();
                Some(match kind.trim() {
                    "OnCalendar" => value.to_owned(),
                    "OnUnitActiveUSec" => format!("every {value}"),
                    "OnUnitInactiveUSec" => format!("{value} after the last run"),
                    "OnActiveUSec" => format!("{value} after it was started"),
                    _ => format!("{value} after boot"),
                })
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let known = |text: &str| {
        if matches!(text, "n/a" | "infinity") {
            ""
        } else {
            text
        }
        .to_owned()
    };
    let mut found = Vec::new();
    for block in text.split("\n\n") {
        let all: Vec<(&str, &str)> = block.lines().filter_map(|l| l.split_once('=')).collect();
        // A timer with several rules names them in several lines.
        let field = |name: &str| {
            all.iter()
                .filter(|(key, value)| *key == name && !value.is_empty())
                .map(|(_, value)| *value)
                .collect::<Vec<_>>()
                .join(" ")
        };
        let id = field("Id");
        if id.is_empty() {
            continue;
        }
        let calendar = rules(&field("TimersCalendar"));
        let after = rules(&field("TimersMonotonic"));
        found.push(Timer {
            description: field("Description"),
            active: field("ActiveState") == "active",
            enabled: enabled(&field("UnitFileState")).0,
            unit: field("Unit"),
            when: [calendar, after]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(", "),
            next: known(&field("NextElapseUSecRealtime")),
            last: known(&field("LastTriggerUSec")),
            id,
        });
    }
    found.sort_by(|a, b| a.id.cmp(&b.id));
    found
}

pub(super) fn openrc(text: &str) -> Vec<Service> {
    let part = |name| part(text, name);
    let on: HashSet<&str> = part("enabled")
        .lines()
        .filter_map(|line| line.split_once('|'))
        .filter(|(_, levels)| !levels.trim().is_empty())
        .map(|(name, _)| name.trim())
        .collect();
    part("units")
        .lines()
        .filter_map(|line| {
            // ` sshd        [  started 00:12:03 (0)  ]`
            let (name, rest) = line.trim().split_once('[')?;
            let said = rest.trim_end_matches(']').trim();
            let state = match said.split_whitespace().next()? {
                "started" => State::Running,
                "stopped" => State::Stopped,
                "crashed" => State::Failed,
                "starting" | "stopping" | "scheduled" => State::Changing,
                _ => State::Unknown,
            };
            let mut service = Service::new(name.trim(), state, said);
            service.enabled = Some(on.contains(name.trim()));
            Some(service)
        })
        .collect()
}

pub(super) fn sysv(text: &str) -> Vec<Service> {
    let part = |name| part(text, name);
    let on: HashSet<&str> = part("enabled").lines().collect();
    part("units")
        .lines()
        .filter_map(|line| {
            let (sign, name) = line.trim().strip_prefix('[')?.split_once(']')?;
            let state = match sign.trim() {
                "+" => State::Running,
                "-" => State::Stopped,
                _ => State::Unknown,
            };
            let mut service = Service::new(name.trim(), state, "");
            service.enabled = Some(on.contains(name.trim()));
            Some(service)
        })
        .collect()
}

pub(super) fn supervisor(text: &str) -> Vec<Service> {
    text.lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let (name, said) = (words.next()?, words.next()?);
            let state = match said {
                "RUNNING" => State::Running,
                "STOPPED" => State::Stopped,
                "EXITED" => State::Done,
                "FATAL" | "BACKOFF" => State::Failed,
                "STARTING" | "STOPPING" => State::Changing,
                "UNKNOWN" => State::Unknown,
                _ => return None,
            };
            let mut service = Service::new(name, state, &said.to_lowercase());
            let rest: Vec<&str> = words.collect();
            if state == State::Running {
                // `pid 12, uptime 1 day, 0:01:02`
                service.pid = rest
                    .get(1)
                    .and_then(|pid| pid.trim_end_matches(',').parse().ok());
                let days: f64 = rest
                    .iter()
                    .position(|word| word.starts_with("day"))
                    .map_or(0.0, |index| number(rest.get(index - 1).copied()));
                service.age = rest.last().map(|time| {
                    time.split(':')
                        .fold(0.0, |sum, part| sum * 60.0 + number::<f64>(Some(part)))
                        + days * 86_400.0
                });
            } else {
                service.description = rest.join(" ");
            }
            Some(service)
        })
        .collect()
}

#[derive(Debug, Deserialize)]
struct Pm2 {
    name: String,
    pm_id: u32,
    #[serde(default)]
    pid: Option<u32>,
    #[serde(default)]
    monit: Monit,
    pm2_env: Pm2Env,
}

#[derive(Debug, Default, Deserialize)]
struct Monit {
    #[serde(default)]
    memory: f64,
    #[serde(default)]
    cpu: f64,
}

/// Only these; the rest contains the whole environment with its secrets.
#[derive(Debug, Deserialize)]
struct Pm2Env {
    #[serde(default)]
    status: String,
    #[serde(default)]
    restart_time: u64,
    #[serde(default)]
    pm_uptime: Option<f64>,
    #[serde(default)]
    pm_exec_path: String,
    #[serde(default)]
    pm_out_log_path: String,
    #[serde(default)]
    pm_err_log_path: String,
}

/// `now` is in seconds.
pub(super) fn pm2(text: &str, now: f64) -> Result<Vec<Service>, serde_json::Error> {
    // Messages of PM2 may come before the list.
    let start = text
        .match_indices('[')
        .map(|(index, _)| index)
        .find(|index| text[index + 1..].starts_with(['{', ']']))
        .unwrap_or(0);
    let list: Vec<Pm2> = serde_json::Deserializer::from_str(&text[start..])
        .into_iter()
        .next()
        .unwrap_or_else(|| Ok(Vec::new()))?;
    Ok(list
        .into_iter()
        .map(|entry| {
            let env = entry.pm2_env;
            let state = match env.status.as_str() {
                "online" => State::Running,
                "stopped" => State::Stopped,
                "errored" => State::Failed,
                "launching" | "stopping" | "waiting restart" => State::Changing,
                _ => State::Unknown,
            };
            let mut service = Service::new(&entry.name, state, &env.status);
            service.id = entry.pm_id.to_string();
            service.description = env.pm_exec_path;
            service.restarts = env.restart_time;
            service.logs = [env.pm_out_log_path, env.pm_err_log_path]
                .into_iter()
                .filter(|path| path.starts_with('/'))
                .collect();
            service.logs.dedup();
            if state == State::Running {
                service.pid = entry.pid.filter(|pid| *pid != 0);
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "bytes of memory"
                )]
                let memory = entry.monit.memory as u64;
                service.memory = Some(memory);
                service.cpu = Some(entry.monit.cpu);
                service.age = env.pm_uptime.map(|since| (now - since / 1000.0).max(0.0));
            }
            service
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brief(list: &[Service]) -> Vec<(&str, State, Option<bool>)> {
        list.iter()
            .map(|s| (s.name.as_str(), s.state, s.enabled))
            .collect()
    }

    #[test]
    fn systemd_units_and_files() {
        let list = systemd(
            "==> uptime <==\n1000.5 1\n==> units <==\nId=nginx.service\nDescription=A web server\nLoadState=loaded\nActiveState=active\nSubState=running\nUnitFileState=enabled\nMemoryCurrent=4096\nMainPID=12\nNRestarts=2\nActiveEnterTimestampMonotonic=500000\n\nId=setup.service\nLoadState=loaded\nActiveState=active\nSubState=exited\nUnitFileState=static\nMemoryCurrent=[not set]\n\nId=gone.service\nLoadState=not-found\nActiveState=inactive\n\nId=app.service\nLoadState=loaded\nActiveState=failed\nSubState=failed\nUnitFileState=disabled\n\n==> files <==\nnginx.service enabled enabled\nspare.service disabled enabled\nuser@.service static -\n",
        );
        assert_eq!(
            brief(&list),
            [
                ("nginx", State::Running, Some(true)),
                ("setup", State::Done, None),
                ("app", State::Failed, Some(false)),
                ("spare", State::Stopped, Some(false)),
            ]
        );
        assert_eq!((list[0].memory, list[0].pid), (Some(4096), Some(12)));
        assert_eq!((list[0].age, list[0].restarts), (Some(1000.0), 2));
        assert!(list[1].fixed);
    }

    #[test]
    fn timers_with_one_and_several_rules() {
        let list = timers(
            "Id=b.timer\nDescription=B\nActiveState=active\nUnitFileState=enabled\nUnit=b.service\nNextElapseUSecRealtime=Thu 2026-12-31 06:00:00 UTC\nNextElapseUSecMonotonic=infinity\nLastTriggerUSec=n/a\nTimersCalendar={ OnCalendar=*-*-* 06:00:00 ; next_elapse=Thu 2026-12-31 06:00:00 UTC }\nTimersCalendar={ OnCalendar=Mon *-*-* 00:00:00 ; next_elapse=x }\n\nId=a.timer\nActiveState=inactive\nUnitFileState=static\nUnit=a.service\nTimersMonotonic={ OnBootUSec=15min ; next_elapse=15min }\n",
        );
        assert_eq!(list[0].id, "a.timer");
        assert_eq!(list[0].when, "15min after boot");
        assert_eq!(list[1].when, "*-*-* 06:00:00, Mon *-*-* 00:00:00");
        assert_eq!(list[1].next, "Thu 2026-12-31 06:00:00 UTC");
        assert_eq!(list[1].last, "");
    }

    #[test]
    fn openrc_and_init_scripts() {
        let list = openrc(
            "==> units <==\n sshd            [  started 00:01:02 (0)  ]\n crond           [  stopped  ]\n app             [  crashed  ]\n==> enabled <==\n                 sshd |      default\n                crond |\n",
        );
        assert_eq!(
            brief(&list),
            [
                ("sshd", State::Running, Some(true)),
                ("crond", State::Stopped, Some(false)),
                ("app", State::Failed, Some(false)),
            ]
        );
        let list = sysv(
            "==> units <==\n [ + ]  cron\n [ - ]  sudo\n [ ? ]  hwclock.sh\n==> enabled <==\ncron\n",
        );
        assert_eq!(
            brief(&list),
            [
                ("cron", State::Running, Some(true)),
                ("sudo", State::Stopped, Some(false)),
                ("hwclock.sh", State::Unknown, Some(false)),
            ]
        );
    }

    #[test]
    fn supervisor_programs() {
        let list = supervisor(
            "queue:queue_00   RUNNING   pid 12, uptime 1 day, 0:01:02\nmail   FATAL     Exited too quickly (process log may have details)\nunix:///run/supervisor.sock no such file\n",
        );
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].age, Some(86_462.0));
        assert_eq!(list[0].pid, Some(12));
        assert_eq!(list[1].state, State::Failed);
        assert!(list[1].description.starts_with("Exited too quickly"));
    }

    #[test]
    fn pm2_programs_without_their_environment() {
        let text = r#">>>> In-memory PM2 is out-of-date
[{"pid":7,"name":"api","pm_id":0,"monit":{"memory":1048576,"cpu":1.5},"pm2_env":{"status":"online","restart_time":3,"pm_uptime":10000,"pm_exec_path":"/srv/api.js","pm_out_log_path":"/l/out.log","pm_err_log_path":"/l/err.log","SECRET":"hunter22"}},{"pid":0,"name":"job","pm_id":1,"pm2_env":{"status":"errored"}}]
"#;
        let list = pm2(text, 70.0).unwrap();
        assert_eq!(list[0].id, "0");
        assert_eq!((list[0].memory, list[0].age), (Some(1_048_576), Some(60.0)));
        assert_eq!(list[0].logs, ["/l/out.log", "/l/err.log"]);
        assert_eq!(list[1].state, State::Failed);
        assert!(!format!("{list:?}").contains("hunter22"));
        assert!(pm2("[]\n", 0.0).unwrap().is_empty());
        assert!(pm2("oops", 0.0).is_err());
    }
}
