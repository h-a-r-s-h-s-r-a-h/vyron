//! Projects: a folder on a server with its own buttons.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// A button of a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Command {
    pub id: String,
    pub name: String,
    pub script: String,
    /// Names of an icon and a colour in the interface.
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub color: String,
    /// Ask before running.
    #[serde(default)]
    pub confirm: bool,
    /// Another folder than the one of the project; may start there.
    #[serde(default)]
    pub folder: String,
    /// 0 means no limit.
    #[serde(default)]
    pub timeout_seconds: u32,
    #[serde(default)]
    pub pull_first: bool,
    /// Shows output until it is stopped, such as a log. Never counts as a run.
    #[serde(default)]
    pub follow: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Work {
    Pull,
    Command { id: String },
    Health,
}

/// One step of a deploy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    #[serde(flatten)]
    pub work: Work,
    /// When it fails, the deploy goes on.
    #[serde(default)]
    pub may_fail: bool,
}

/// Asks a web address, from the server, whether the project works.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Health {
    pub url: String,
    #[serde(default = "ok_status")]
    pub status: u16,
    /// The answer has to contain this; empty for anything.
    #[serde(default)]
    pub text: String,
    /// Seconds before the first attempt.
    #[serde(default)]
    pub wait_seconds: u16,
    #[serde(default = "default_timeout")]
    pub timeout_seconds: u16,
    #[serde(default = "default_attempts")]
    pub attempts: u16,
}

fn ok_status() -> u16 {
    200
}
fn default_timeout() -> u16 {
    10
}
fn default_attempts() -> u16 {
    5
}
fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub server: String,
    pub path: String,
    /// Preselected when something is pulled.
    #[serde(default)]
    pub account: Option<String>,
    /// Off: pull with `account` (or the server's own login) without asking.
    #[serde(default = "yes")]
    pub ask_account: bool,
    /// Empty: whichever branch is checked out.
    #[serde(default)]
    pub branch: String,
    /// Relative to `path`, or full paths.
    #[serde(default)]
    pub env_files: Vec<String>,
    /// Log files, relative to `path`, or full paths. A folder stands for its newest file.
    #[serde(default)]
    pub logs: Vec<String>,
    #[serde(default)]
    pub health: Option<Health>,
    #[serde(default)]
    pub commands: Vec<Command>,
    /// Id of the command that restarts the project.
    #[serde(default)]
    pub restart: String,
    #[serde(default)]
    pub pipeline: Vec<Step>,
}

impl Project {
    pub(crate) fn command(&self, id: &str) -> Option<&Command> {
        self.commands.iter().find(|command| command.id == id)
    }

    /// A path of the project: relative ones start in its folder.
    pub(crate) fn place(&self, path: &str) -> String {
        if path.starts_with('/') {
            path.to_owned()
        } else if path.is_empty() {
            self.path.clone()
        } else {
            format!("{}/{path}", self.path.trim_end_matches('/'))
        }
    }

    /// Tidies the fields and refuses what cannot work.
    ///
    /// # Errors
    /// Names the first field that is not usable.
    pub fn validate(&mut self) -> Result<()> {
        let wrong = |text: String| Err(Error::invalid_input(text));
        self.name = self.name.trim().to_owned();
        self.branch = self.branch.trim().to_owned();
        self.env_files.retain(|file| !file.trim().is_empty());
        self.logs.retain(|file| !file.trim().is_empty());
        if self.name.is_empty() {
            return wrong("Give the project a name.".into());
        }
        if !self.path.starts_with('/') || self.path.contains('\0') {
            return wrong("The folder must be a full path, starting with a slash.".into());
        }
        let mut ids = HashSet::new();
        for command in &mut self.commands {
            command.name = command.name.trim().to_owned();
            if command.name.is_empty() {
                return wrong("Every command needs a name.".into());
            }
            if command.script.trim().is_empty() || command.script.contains('\0') {
                return wrong(format!("Enter what \"{}\" should run.", command.name));
            }
            if command.id.is_empty() || !ids.insert(command.id.clone()) {
                return wrong("Two commands have the same id.".into());
            }
        }
        match self.command(&self.restart) {
            Some(command) if !command.follow => {}
            _ => {
                return Err(
                    Error::invalid_input("Choose which command restarts the project.")
                        .with_hint("VYRON offers it after you change an env file."),
                );
            }
        }
        for step in &self.pipeline {
            match &step.work {
                Work::Command { id } => match self.command(id) {
                    None => return wrong("A step of the deploy has no command any more.".into()),
                    Some(command) if command.follow => {
                        return wrong(format!(
                            "\"{}\" runs until it is stopped, so it cannot be a step.",
                            command.name
                        ));
                    }
                    Some(_) => {}
                },
                Work::Health if self.health.is_none() => {
                    return wrong("Enter the address for the health check.".into());
                }
                Work::Health | Work::Pull => {}
            }
        }
        if let Some(health) = &mut self.health {
            health.url = health.url.trim().to_owned();
            let valid = reqwest::Url::parse(&health.url)
                .is_ok_and(|url| matches!(url.scheme(), "http" | "https") && url.has_host());
            if !valid {
                return Err(
                    Error::invalid_input("The health check needs a web address.")
                        .with_hint("For example http://localhost:3000/health."),
                );
            }
            if !(100..=599).contains(&health.status)
                || !(1..=120).contains(&health.timeout_seconds)
                || !(1..=100).contains(&health.attempts)
                || health.wait_seconds > 600
            {
                return wrong("A number of the health check is out of range.".into());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use serde_json::json;

    use super::*;

    pub(crate) fn sample() -> Project {
        serde_json::from_value(json!({
            "id": "p", "name": " shop ", "server": "s", "path": "/srv/shop",
            "commands": [
                { "id": "r", "name": "Restart", "script": "true" },
                { "id": "l", "name": "Logs", "script": "tail -f log", "follow": true },
            ],
            "restart": "r",
            "pipeline": [{ "kind": "pull" }, { "kind": "command", "id": "r", "may_fail": true }],
        }))
        .unwrap()
    }

    #[test]
    fn projects_are_checked() {
        let mut good = sample();
        good.validate().unwrap();
        assert_eq!(good.name, "shop");
        assert!(good.ask_account && good.pipeline[1].may_fail);
        let broken: [fn(&mut Project); 7] = [
            |p| p.path = "srv".into(),
            |p| p.restart.clear(),
            |p| p.restart = "l".into(),
            |p| p.commands[0].script = " ".into(),
            |p| p.commands[1].id = "r".into(),
            |p| p.pipeline[1].work = Work::Command { id: "l".into() },
            |p| p.pipeline[0].work = Work::Health,
        ];
        for (index, change) in broken.iter().enumerate() {
            let mut project = sample();
            change(&mut project);
            assert!(project.validate().is_err(), "change {index} was accepted");
        }
        for (url, fine) in [
            ("http://localhost:3000/", true),
            ("file:///etc/passwd", false),
            ("-x", false),
        ] {
            let mut project = sample();
            project.health = Some(serde_json::from_value(json!({ "url": url })).unwrap());
            assert_eq!(project.validate().is_ok(), fine, "{url}");
        }
    }

    #[test]
    fn places_start_in_the_folder() {
        let project = sample();
        assert_eq!(project.place(".env"), "/srv/shop/.env");
        assert_eq!(project.place("/etc/x"), "/etc/x");
        assert_eq!(project.place(""), "/srv/shop");
    }
}
