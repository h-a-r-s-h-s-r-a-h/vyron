//! Pending updates of the system, and switching the server off or on again.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::{Session, json};
use crate::error::{Error, ErrorCode, Result};
use crate::metrics::sections;
use crate::ssh::Script;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Power {
    Reboot,
    Shutdown,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum Request {
    List {
        #[serde(default)]
        root: bool,
    },
    /// Asks the sources for new versions. Installs nothing.
    Refresh,
    Power {
        action: Power,
    },
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Update {
    name: String,
    from: String,
    to: String,
    security: bool,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Updates {
    /// `apt`, `dnf`, `apk`, or empty when VYRON knows none.
    manager: String,
    /// When the sources were asked last, in seconds since 1970.
    read: Option<i64>,
    packages: Vec<Update>,
    /// Whether the packages say which updates are about security.
    knows_security: bool,
    /// Whether the server installs updates by itself. Nothing when that cannot be told.
    automatic: Option<bool>,
    reboot: bool,
    /// Services that still run old code.
    restarts: Vec<String>,
    /// What installs all updates; typed into a terminal.
    command: String,
}

/// `nginx-1.26.2-r3` or `nginx.x86_64` without what follows the name.
fn apk_name(text: &str) -> (&str, &str) {
    let mut places = text.rmatch_indices('-').map(|(place, _)| place);
    match (places.next(), places.next()) {
        (Some(_), Some(place)) => (&text[..place], &text[place + 1..]),
        _ => (text, ""),
    }
}

fn read(text: &str, is_root: bool) -> Updates {
    let found = sections(text);
    let lines = |name: &str| found.get(name).map(Vec::as_slice).unwrap_or_default();
    let manager = lines("manager").first().copied().unwrap_or_default();
    let word = |line: &str, index: usize| {
        line.split_whitespace()
            .nth(index)
            .unwrap_or_default()
            .to_owned()
    };
    let urgent: Vec<&str> = lines("security")
        .iter()
        .filter_map(|line| line.split_whitespace().nth(2))
        .collect();
    let packages = lines("updates").iter().copied();
    let mut packages: Vec<Update> = match manager {
        // `nginx/stable-security 1.26.3-3 amd64 [upgradable from: 1.26.3-2]`
        "apt" => packages
            .filter_map(|line| {
                let (name, rest) = line.split_once('/')?;
                Some(Update {
                    name: name.to_owned(),
                    from: line
                        .split_once("from: ")
                        .map(|(_, version)| version.trim_end_matches(']').to_owned())
                        .unwrap_or_default(),
                    to: word(rest, 1),
                    security: word(rest, 0).contains("-security"),
                })
            })
            .collect(),
        // `nginx.x86_64  1:1.26.3-1.el10  appstream`; replaced ones are listed again below.
        "dnf" => packages
            .take_while(|line| !line.starts_with("Obsoleting"))
            .filter(|line| line.split_whitespace().count() == 3)
            .map(|line| {
                let full = word(line, 0);
                let (name, _) = full.rsplit_once('.').unwrap_or((&full, ""));
                let version = word(line, 1);
                // The list of security updates has no epoch.
                let plain = version.split_once(':').map_or(&*version, |(_, rest)| rest);
                Update {
                    security: urgent
                        .iter()
                        .any(|entry| entry.starts_with(&format!("{name}-{plain}"))),
                    name: name.to_owned(),
                    from: String::new(),
                    to: version,
                }
            })
            .collect(),
        // `nginx-1.26.2-r3   < 1.26.3-r0`
        "apk" => packages
            .filter_map(|line| {
                let (old, new) = line.split_once(" < ")?;
                let (name, from) = apk_name(old.trim());
                Some(Update {
                    name: name.to_owned(),
                    from: from.to_owned(),
                    to: new.trim().to_owned(),
                    security: false,
                })
            })
            .collect(),
        _ => Vec::new(),
    };
    packages.sort_by(|a, b| (!a.security, &a.name).cmp(&(!b.security, &b.name)));
    let restarts = lines("restarts");
    // 1 means that the running kernel is the newest one.
    let new_kernel = restarts
        .iter()
        .any(|line| matches!(*line, "NEEDRESTART-KSTA: 2" | "NEEDRESTART-KSTA: 3"));
    let command = match manager {
        "apt" => "apt upgrade",
        "dnf" => "dnf upgrade",
        "apk" => "apk upgrade",
        _ => "",
    };
    Updates {
        manager: manager.to_owned(),
        read: lines("read").first().and_then(|time| time.parse().ok()),
        packages,
        knows_security: matches!(manager, "apt" | "dnf"),
        automatic: lines("automatic").first().map(|word| *word == "on"),
        reboot: lines("reboot").contains(&"yes") || new_kernel,
        restarts: restarts
            .iter()
            .filter_map(|line| {
                let name = line.strip_prefix("NEEDRESTART-SVC: ").unwrap_or(line);
                name.ends_with(".service").then(|| name.to_owned())
            })
            .collect(),
        command: if is_root || command.is_empty() {
            command.to_owned()
        } else {
            format!("sudo {command}")
        },
    }
}

impl crate::core::Request for Request {
    fn changes(&self) -> bool {
        !matches!(self, Self::List { .. })
    }

    async fn handle(self, session: &Arc<Session>) -> Result<Value> {
        match self {
            Self::List { root } => {
                let text = session
                    .job("List updates", Script::new(include_str!("list.sh")))
                    .root(root)
                    .limit(120)
                    .text()
                    .await?;
                json(read(&text, session.probe().await?.uid == 0))
            }
            Self::Refresh => {
                let script = Script::new(
                    "if command -v apt-get >/dev/null 2>&1; then apt-get -q update
elif command -v dnf >/dev/null 2>&1; then dnf -q makecache --refresh
elif command -v apk >/dev/null 2>&1; then apk -q update
else exit 1; fi",
                );
                session
                    .job("Look for new updates", script)
                    .root(true)
                    .limit(600)
                    .done()
                    .await?;
                json(())
            }
            Self::Power { action } => {
                if session.probe().await?.system != "Linux" {
                    return Err(Error::new(
                        ErrorCode::NotSupported,
                        "VYRON can only do this on Linux.",
                    ));
                }
                // After the answer has arrived; otherwise it would look like a failure.
                let (title, script) = match action {
                    Power::Reboot => (
                        "Restart the server",
                        "nohup sh -c 'sleep 1; systemctl reboot || /sbin/reboot || shutdown -r now' >/dev/null 2>&1 &",
                    ),
                    Power::Shutdown => (
                        "Shut the server down",
                        "nohup sh -c 'sleep 1; systemctl poweroff || /sbin/poweroff || shutdown -h now' >/dev/null 2>&1 &",
                    ),
                };
                session
                    .job(title, Script::new(script))
                    .root(true)
                    .limit(30)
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

    fn names(updates: &Updates) -> Vec<(&str, &str, &str, bool)> {
        updates
            .packages
            .iter()
            .map(|p| (&*p.name, &*p.from, &*p.to, p.security))
            .collect()
    }

    #[test]
    fn updates_of_apt() {
        let found = read(
            "==> manager <==\napt\n==> read <==\n1798600000\n==> updates <==\nListing...\nbash/stable 5.2-3 amd64 [upgradable from: 5.2-2]\nnginx/stable-security,now 1.26.3-3 amd64 [upgradable from: 1.26.3-2]\n==> automatic <==\non\n==> reboot <==\nyes\nlinux-image-amd64\n==> restarts <==\nNEEDRESTART-VER: 3.8\nNEEDRESTART-KSTA: 1\nNEEDRESTART-SVC: cron.service\n",
            false,
        );
        assert_eq!(
            names(&found),
            [
                ("nginx", "1.26.3-2", "1.26.3-3", true),
                ("bash", "5.2-2", "5.2-3", false)
            ]
        );
        assert_eq!((found.reboot, found.automatic), (true, Some(true)));
        assert_eq!(found.restarts, ["cron.service"]);
        assert_eq!(found.command, "sudo apt upgrade");
        assert_eq!(found.read, Some(1_798_600_000));
    }

    #[test]
    fn updates_of_dnf_and_apk() {
        let found = read(
            "==> manager <==\ndnf\n==> updates <==\n\nnginx.x86_64   2:1.26.3-1.el10   appstream\nvim-minimal.x86_64  9.1-1.el10  baseos\nObsoleting Packages\nold.x86_64 1 base\n==> security <==\nRHSA-1 Important/Sec. nginx-1.26.3-1.el10.x86_64\n==> reboot <==\n==> restarts <==\nsshd.service\n",
            true,
        );
        assert_eq!(
            names(&found),
            [
                ("nginx", "", "2:1.26.3-1.el10", true),
                ("vim-minimal", "", "9.1-1.el10", false)
            ]
        );
        assert_eq!((found.reboot, &*found.command), (false, "dnf upgrade"));
        assert_eq!(found.restarts, ["sshd.service"]);
        let found = read(
            "==> manager <==\napk\n==> updates <==\nInstalled:      Available:\nca-certificates-2025-r1 < 2026-r0\n",
            false,
        );
        assert_eq!(
            names(&found),
            [("ca-certificates", "2025-r1", "2026-r0", false)]
        );
        assert!(!found.knows_security);
    }
}
