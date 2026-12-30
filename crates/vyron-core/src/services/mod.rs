//! Services: systemd, OpenRC, classic init scripts, Supervisor and PM2.

mod read;

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::{Session, json};
use crate::error::{Error, ErrorCode, Result};
use crate::history::now;
use crate::ssh::{Probe, Script};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Manager {
    Systemd,
    Openrc,
    Sysv,
    Supervisor,
    Pm2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Action {
    Start,
    Stop,
    Restart,
    Reload,
    Enable,
    Disable,
    /// PM2 only: takes it off the list.
    Delete,
    /// Forgets failures (systemd).
    Reset,
    /// Reads changed configuration again. Without names.
    Refresh,
    /// PM2 only: what runs now comes back after a restart. Without names.
    Save,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum Request {
    /// Which managers this server has.
    Managers,
    List {
        manager: Manager,
        #[serde(default)]
        root: bool,
    },
    /// Timers of systemd.
    Timers,
    /// Status and files.
    Detail {
        manager: Manager,
        name: String,
        #[serde(default)]
        root: bool,
    },
    Act {
        manager: Manager,
        action: Action,
        #[serde(default)]
        names: Vec<String>,
        #[serde(default)]
        root: bool,
    },
}

#[derive(Debug, Serialize)]
struct Detail {
    status: String,
    files: Vec<File>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct File {
    path: String,
    text: String,
}

impl Manager {
    fn all(probe: &Probe) -> Vec<Self> {
        let mut found = Vec::new();
        if probe.has("systemd") {
            found.push(Self::Systemd);
        } else if probe.has("rc-service") {
            found.push(Self::Openrc);
        } else if probe.has("service") {
            found.push(Self::Sysv);
        }
        if probe.has("supervisorctl") {
            found.push(Self::Supervisor);
        }
        if probe.has("pm2") {
            found.push(Self::Pm2);
        }
        found
    }

    const fn word(self) -> &'static str {
        match self {
            Self::Systemd => "systemd",
            Self::Openrc => "openrc",
            Self::Sysv => "sysv",
            Self::Supervisor => "supervisor",
            Self::Pm2 => "pm2",
        }
    }

    /// The beginning of every script.
    fn script(self) -> Result<Script> {
        let script = Script::new("PATH=\"$PATH:/usr/local/sbin:/usr/sbin:/sbin\"\n")
            .set("manager", self.word())?;
        Ok(match self {
            Self::Pm2 => script.text(include_str!("pm2.sh")),
            _ => script,
        })
    }

    /// Services of the system belong to root; the others to whoever runs them.
    const fn acts_as_root(self, chosen: bool) -> bool {
        chosen || matches!(self, Self::Systemd | Self::Openrc | Self::Sysv)
    }

    /// The command before the names, or one that takes none.
    fn command(self, action: Action) -> Option<&'static str> {
        use Action::{Delete, Disable, Enable, Refresh, Reload, Reset, Restart, Save, Start, Stop};
        Some(match (self, action) {
            (Self::Systemd, Start) => "systemctl start --",
            (Self::Systemd, Stop) => "systemctl stop --",
            (Self::Systemd, Restart) => "systemctl restart --",
            (Self::Systemd, Reload) => "systemctl reload --",
            (Self::Systemd, Enable) => "systemctl enable --",
            (Self::Systemd, Disable) => "systemctl disable --",
            (Self::Systemd, Reset) => "systemctl reset-failed --",
            (Self::Systemd, Refresh) => "systemctl daemon-reload",
            (Self::Supervisor, Start) => "supervisorctl start",
            (Self::Supervisor, Stop) => "supervisorctl stop",
            (Self::Supervisor, Restart) => "supervisorctl restart",
            (Self::Supervisor, Refresh) => "supervisorctl reread && supervisorctl update",
            (Self::Pm2, Start) => "pm2 start --no-color",
            (Self::Pm2, Stop) => "pm2 stop --no-color",
            (Self::Pm2, Restart) => "pm2 restart --no-color",
            (Self::Pm2, Reload) => "pm2 reload --no-color",
            (Self::Pm2, Delete) => "pm2 delete --no-color",
            (Self::Pm2, Save) => "pm2 save --no-color",
            _ => return None,
        })
    }

    /// OpenRC and init scripts take one name at a time, before the action.
    fn for_one(self, action: Action) -> Option<(&'static str, &'static str)> {
        use Action::{Disable, Enable, Reload, Restart, Start, Stop};
        let after = match action {
            Start => " start",
            Stop => " stop",
            Restart => " restart",
            Reload => " reload",
            Enable | Disable => "",
            _ => return None,
        };
        match (self, action) {
            (Self::Openrc, Enable) => Some(("rc-update add ", " default")),
            (Self::Openrc, Disable) => Some(("rc-update delete ", "")),
            (Self::Openrc, _) => Some(("rc-service ", after)),
            (Self::Sysv, Enable) => Some(("update-rc.d ", " enable")),
            (Self::Sysv, Disable) => Some(("update-rc.d ", " disable")),
            (Self::Sysv, _) => Some(("service ", after)),
            _ => None,
        }
    }
}

impl Action {
    const fn title(self) -> &'static str {
        match self {
            Self::Start => "Start a service",
            Self::Stop => "Stop a service",
            Self::Restart => "Restart a service",
            Self::Reload => "Reload a service",
            Self::Enable => "Start a service with the server",
            Self::Disable => "Do not start a service with the server",
            Self::Delete => "Remove a program from PM2",
            Self::Reset => "Forget failures of a service",
            Self::Refresh => "Read the configuration of services",
            Self::Save => "Save the programs of PM2",
        }
    }
}

/// Names of units, also with the escapes of systemd.
pub(crate) fn check_name(name: &str) -> Result<()> {
    let fine = !name.is_empty()
        && !name.starts_with('-')
        && name.len() < 256
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '@' | ':' | '\\'));
    if fine {
        Ok(())
    } else {
        Err(Error::invalid_input("This is not the name of a service."))
    }
}

/// Splits `# /path` followed by the content, once for each file.
fn files(text: &str) -> Vec<File> {
    let mut found: Vec<File> = Vec::new();
    for line in text.lines() {
        if let Some(path) = line.strip_prefix("# ").filter(|path| {
            path.starts_with('/') && !path.contains(' ') && !path.ends_with(['/', ':'])
        }) {
            found.push(File {
                path: path.to_owned(),
                text: String::new(),
            });
        } else if let Some(file) = found.last_mut() {
            file.text.push_str(line);
            file.text.push('\n');
        }
    }
    for file in &mut found {
        file.text.truncate(file.text.trim_end().len());
    }
    found
}

fn act_script(manager: Manager, action: Action, names: &[String]) -> Result<Script> {
    names.iter().try_for_each(|name| check_name(name))?;
    if names.is_empty() != matches!(action, Action::Refresh | Action::Save) {
        return Err(Error::invalid_input("Which service?"));
    }
    let script = manager.script()?;
    if let Some((before, after)) = manager.for_one(action) {
        let mut script = script;
        for (index, name) in names.iter().enumerate() {
            script = script
                .text(if index == 0 { "" } else { " && " })
                .text(before)
                .arg(name)?
                .text(after);
        }
        return Ok(script);
    }
    let command = manager.command(action).ok_or_else(|| {
        Error::new(
            ErrorCode::NotSupported,
            "These services do not know this action.",
        )
    })?;
    script.text(command).args(names)
}

impl crate::core::Request for Request {
    fn changes(&self) -> bool {
        matches!(self, Self::Act { .. })
    }

    async fn handle(self, session: &Arc<Session>) -> Result<Value> {
        match self {
            Self::Managers => json(Manager::all(&session.probe().await?)),
            Self::List { manager, root } => {
                let script = manager
                    .script()?
                    .set("fields", read::UNIT_FIELDS)?
                    .text(include_str!("list.sh"));
                let text = session
                    .job("List services", script)
                    .root(root)
                    .limit(30)
                    .repeated()
                    .text()
                    .await?;
                #[allow(clippy::cast_precision_loss, reason = "seconds")]
                let time = now() as f64;
                json(match manager {
                    Manager::Systemd => read::systemd(&text),
                    Manager::Openrc => read::openrc(&text),
                    Manager::Sysv => read::sysv(&text),
                    Manager::Supervisor => read::supervisor(&text),
                    Manager::Pm2 => read::pm2(&text, time).map_err(|error| {
                        Error::new(ErrorCode::Remote, "The list of PM2 could not be read.")
                            .with_detail(error.to_string())
                    })?,
                })
            }
            Self::Timers => {
                let script = Script::new("manager=timers\n")
                    .set("fields", read::TIMER_FIELDS)?
                    .text(include_str!("list.sh"));
                let text = session.job("List timers", script).limit(30).text().await?;
                json(read::timers(&text))
            }
            Self::Detail {
                manager,
                name,
                root,
            } => {
                check_name(&name)?;
                let script = manager
                    .script()?
                    .set("name", &name)?
                    .text(include_str!("detail.sh"));
                let text = session
                    .job("Look at a service", script)
                    .root(root)
                    .limit(30)
                    .text()
                    .await?;
                let part = |name| read::part(&text, name);
                json(Detail {
                    status: part("status").trim_end().to_owned(),
                    files: files(part("files")),
                })
            }
            Self::Act {
                manager,
                action,
                names,
                root,
            } => {
                let script = act_script(manager, action, &names)?;
                session
                    .job(action.title(), script)
                    .root(manager.acts_as_root(root))
                    .limit(180)
                    .done()
                    .await?;
                json(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_checked_and_quoted() {
        for good in [
            "nginx.service",
            "getty@tty1.service",
            "dev-disk\\x2d1.swap",
            "group:queue_00",
        ] {
            assert!(check_name(good).is_ok(), "{good}");
        }
        for bad in ["", "-x", "a b", "a;b", "$(id)", "a\nb", "a/b"] {
            assert!(check_name(bad).is_err(), "{bad}");
        }
        let script = act_script(Manager::Openrc, Action::Restart, &["a".into(), "b".into()])
            .unwrap()
            .to_text()
            .to_string();
        assert!(
            script.ends_with("rc-service 'a' restart && rc-service 'b' restart"),
            "{script}"
        );
        assert!(act_script(Manager::Systemd, Action::Restart, &[]).is_err());
        assert!(act_script(Manager::Systemd, Action::Save, &[]).is_err());
        assert!(act_script(Manager::Sysv, Action::Delete, &["a".into()]).is_err());
    }

    #[test]
    fn files_of_a_unit_are_told_apart() {
        let found = files(
            "# /lib/systemd/system/a.service\n[Unit]\n# A comment\nDescription=A\n\n# /etc/systemd/system/a.service.d/limit.conf\n[Service]\nLimitNOFILE=1\n",
        );
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].text, "[Unit]\n# A comment\nDescription=A");
        assert_eq!(found[1].path, "/etc/systemd/system/a.service.d/limit.conf");
    }
}
