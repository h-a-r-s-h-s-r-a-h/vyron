//! Containers, images, volumes, networks and compose stacks of Docker or Podman.

mod read;
mod stream;

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::{Job, Session, failure, json};
use crate::error::{Error, ErrorCode, Result};
use crate::files::RemotePath;
use crate::ssh::{Output, Script};

pub(crate) use stream::Open;

/// Which engine, and whether through sudo.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
pub(crate) struct Place {
    #[serde(default)]
    pub(crate) podman: bool,
    #[serde(default)]
    pub(crate) root: bool,
}

impl Place {
    /// Defines `engine` for the rest of the script.
    pub(crate) fn script(self, text: &'static str) -> Script {
        Script::new(if self.podman {
            "engine() { podman \"$@\"; }\nengine_is_podman() { :; }\n"
        } else {
            "engine() { docker \"$@\"; }\n"
        })
        .text(text)
    }

    /// A shell inside a container; `sudo` asks for its password in the terminal.
    pub(crate) fn shell(self, id: &str) -> Result<Script> {
        check_name(id)?;
        let script = Script::new(match (self.root, self.podman) {
            (false, false) => "exec docker",
            (false, true) => "exec podman",
            (true, false) => "exec sudo docker",
            (true, true) => "exec sudo podman",
        });
        Ok(script
            .text(" exec -it ")
            .arg(id)?
            .text(" sh -c 'command -v bash >/dev/null 2>&1 && exec bash || exec sh'"))
    }

    fn job<'a>(self, session: &'a Session, action: &'a str, script: Script) -> Job<'a> {
        session.job(action, script).root(self.root).limit(120)
    }

    async fn text(self, session: &Session, action: &str, script: Script) -> Result<String> {
        let output = self.job(session, action, script).output().await?;
        if output.exit.is_success() {
            Ok(String::from_utf8_lossy(&output.out).into_owned())
        } else {
            Err(explain(action, &output))
        }
    }

    /// Reads something that the interface asks for again and again.
    async fn poll(self, session: &Session, action: &str, script: Script) -> Result<String> {
        let output = self
            .job(session, action, script)
            .repeated()
            .limit(40)
            .output()
            .await?;
        if output.exit.is_success() {
            Ok(String::from_utf8_lossy(&output.out).into_owned())
        } else {
            Err(explain(action, &output))
        }
    }

    async fn value(self, session: &Session, action: &str, script: Script) -> Result<Value> {
        let text = self.text(session, action, script).await?;
        serde_json::from_str(&text).map_err(|_| {
            Error::new(
                ErrorCode::Remote,
                format!("{action} gave no usable answer."),
            )
        })
    }
}

/// Adds what to do to the usual failures.
fn explain(action: &str, output: &Output) -> Error {
    let error = failure(action, output);
    let detail = error.detail.clone().unwrap_or_default().to_lowercase();
    if detail.contains("cannot connect to the docker daemon")
        || detail.contains("is the docker daemon running")
    {
        Error::new(
            ErrorCode::NotSupported,
            "Docker is not running on this server.",
        )
        .with_hint("Start the service `docker`.")
        .with_detail(detail)
    } else if detail.contains("permission denied") && detail.contains("docker") {
        Error::new(ErrorCode::PermissionDenied, "This user may not use Docker.")
            .with_hint("Use sudo, or add the user to the group `docker` on the server.")
            .with_detail(detail)
    } else if detail.contains("is in use")
        || detail.contains("being used")
        || detail.contains("is using")
    {
        error.with_hint("A container still uses it. Remove that container first.")
    } else if detail.contains("port is already allocated")
        || detail.contains("address already in use")
    {
        error.with_hint("Another program uses this port. See Processes → Open ports.")
    } else {
        error
    }
}

/// Names and ids. Nothing that could be read as an option.
fn check_name(name: &str) -> Result<()> {
    let mut chars = name.chars();
    let fine = chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        && name.len() <= 255;
    if fine {
        Ok(())
    } else {
        Err(Error::invalid_input(
            "A name starts with a letter or digit, followed by letters, digits, dots, dashes and underscores.",
        ))
    }
}

/// `host:5000/name/part:tag@sha256:…`
fn check_image(name: &str) -> Result<()> {
    let fine = name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name.len() <= 512
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-' | '/' | ':' | '@'));
    if fine {
        Ok(())
    } else {
        Err(Error::invalid_input("This is not the name of an image."))
    }
}

fn check_names(names: &[String]) -> Result<()> {
    if names.is_empty() {
        return Err(Error::invalid_input("Nothing is selected."));
    }
    names.iter().try_for_each(|name| check_name(name))
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Action {
    Start,
    Stop,
    Restart,
    Pause,
    Unpause,
    Kill,
}

impl Action {
    fn command(self) -> (&'static str, &'static str) {
        match self {
            Self::Start => ("Start containers", "engine start --"),
            Self::Stop => ("Stop containers", "engine stop --"),
            Self::Restart => ("Restart containers", "engine restart --"),
            Self::Pause => ("Pause containers", "engine pause --"),
            Self::Unpause => ("Resume containers", "engine unpause --"),
            Self::Kill => ("Kill containers", "engine kill --"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    Container,
    Image,
    Volume,
    Network,
}

impl Kind {
    fn inspect(self) -> &'static str {
        match self {
            Self::Container => "engine container inspect --",
            Self::Image => "engine image inspect --",
            Self::Volume => "engine volume inspect --",
            Self::Network => "engine network inspect --",
        }
    }

    fn remove(self) -> &'static str {
        match self {
            Self::Container => "engine container rm",
            Self::Image => "engine image rm",
            Self::Volume => "engine volume rm",
            Self::Network => "engine network rm",
        }
    }

    fn check(self, names: &[String]) -> Result<()> {
        if self == Self::Image {
            names.iter().try_for_each(|name| check_image(name))
        } else {
            check_names(names)
        }
    }
}

/// What a clean-up removes.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Prune {
    /// Images without a name.
    Dangling,
    /// Images no container uses.
    Images,
    Containers,
    Networks,
    /// Volumes no container uses, with their data.
    Volumes,
    BuildCache,
    /// Stopped containers, unused networks, images without a name, build cache.
    System,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Policy {
    No,
    Always,
    OnFailure,
    UnlessStopped,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum What {
    /// Containers and the stacks they belong to.
    List,
    Stats,
    Images,
    Volumes,
    Networks,
    Usage,
    /// Sizes of volumes, which takes long.
    VolumeSizes,
    /// Compose files that belong to no container.
    FindStacks,
    Inspect {
        kind: Kind,
        id: String,
    },
    Top {
        id: String,
    },
    Act {
        action: Action,
        ids: Vec<String>,
    },
    Remove {
        kind: Kind,
        ids: Vec<String>,
        #[serde(default)]
        force: bool,
        /// Also the nameless volumes of a container.
        #[serde(default)]
        volumes: bool,
    },
    Rename {
        id: String,
        name: String,
    },
    /// Changes a container that exists; lost when compose creates it again.
    Update {
        id: String,
        policy: Option<Policy>,
        /// Megabytes.
        memory: Option<u32>,
        /// Hundredths of a processor.
        cpus: Option<u32>,
    },
    Create {
        kind: Kind,
        name: String,
    },
    Connect {
        network: String,
        id: String,
        on: bool,
    },
    Prune {
        what: Prune,
        /// Only what is older.
        hours: Option<u32>,
    },
    /// Copies between a container and a folder of the server.
    Copy {
        id: String,
        inside: RemotePath,
        outside: RemotePath,
        out: bool,
    },
    /// Checks a compose file before it is saved.
    Validate {
        path: RemotePath,
        text: String,
    },
    /// Writes the whole log to a file on this computer.
    SaveLogs {
        id: String,
        to: std::path::PathBuf,
    },
}

/// A request with the engine it is for.
#[derive(Debug, Deserialize)]
pub(crate) struct Request {
    #[serde(flatten)]
    place: Place,
    #[serde(flatten)]
    what: What,
}

#[derive(Debug, Serialize)]
struct Listed {
    containers: Vec<read::Container>,
    stacks: Vec<read::Stack>,
}

/// `inspect` of everything of one kind.
const VOLUMES: &str = "n=$(engine volume ls -q) || exit
[ -n \"$n\" ] || { echo '[]'; exit; }
engine volume inspect $n";
const NETWORKS: &str = "n=$(engine network ls -q) || exit
[ -n \"$n\" ] || { echo '[]'; exit; }
engine network inspect $n";

async fn find_stacks(session: &Session) -> Result<Vec<String>> {
    let id = session.id();
    let folders: Vec<String> = session.core.data(|data| {
        data.projects
            .iter()
            .filter(|project| project.server == id)
            .map(|project| project.path.clone())
            .collect()
    })?;
    let script = Script::default()
        .list(&folders)?
        .text(include_str!("find.sh"));
    let text = session.job("Look for compose files", script).text().await?;
    Ok(text.lines().map(str::to_owned).collect())
}

/// Whether the engine accepts a compose file. The answer is its complaint.
async fn validate(
    place: Place,
    session: &Session,
    path: &RemotePath,
    text: &str,
) -> Result<Option<String>> {
    let script = Script::default()
        .set("text", text)?
        .then(&place.script("printf '%s\\n' \"$text\" | engine compose --project-directory "))
        .arg(path.parent())?
        .text(" -f - config -q");
    let output = place
        .job(session, "Check a compose file", script)
        .log_as("docker compose config -q")
        .limit(20)
        .output()
        .await?;
    if output.exit.is_success() {
        return Ok(None);
    }
    let text = String::from_utf8_lossy(&output.err).trim().to_owned();
    if text.contains("is not a docker command") || text.contains("unknown command") {
        // Without compose nothing can be said about it.
        return Ok(None);
    }
    Ok(Some(text.replace("validating -: ", "")))
}

fn update(
    place: Place,
    (id, policy, memory, cpus): (&str, Option<Policy>, Option<u32>, Option<u32>),
) -> Result<Script> {
    check_name(id)?;
    let mut script = place.script("engine update");
    if let Some(policy) = policy {
        script = script.text(match policy {
            Policy::No => " --restart no",
            Policy::Always => " --restart always",
            Policy::OnFailure => " --restart on-failure",
            Policy::UnlessStopped => " --restart unless-stopped",
        });
    }
    if let Some(memory) = memory {
        if memory < 6 {
            return Err(Error::invalid_input("A container needs at least 6 MB."));
        }
        // With as much swap again, which is what Docker itself does for a new container.
        script = script
            .text(" --memory ")
            .number(memory)
            .text("m --memory-swap ")
            .number(i64::from(memory) * 2)
            .text("m");
    }
    if let Some(cpus) = cpus {
        if cpus == 0 {
            return Err(Error::invalid_input("The limit must be more than 0."));
        }
        script = script
            .text(" --cpus ")
            .arg(format!("{}.{:02}", cpus / 100, cpus % 100))?;
    }
    script.text(" -- ").arg(id)
}

fn prune(place: Place, what: Prune, hours: Option<u32>) -> Script {
    let script = place.script(match what {
        Prune::Dangling => "engine image prune -f",
        Prune::Images => "engine image prune -a -f",
        Prune::Containers => "engine container prune -f",
        Prune::Networks => "engine network prune -f",
        // Older versions remove all of them without `-a`, and do not know it.
        Prune::Volumes => "if engine volume prune --help | grep -q -- --all; then engine volume prune -a -f; else engine volume prune -f; fi",
        Prune::BuildCache if place.podman => "engine image prune --build-cache -f",
        Prune::BuildCache => "engine builder prune -a -f",
        Prune::System => "engine system prune -f",
    });
    match (what, hours) {
        (Prune::Volumes, _) | (_, None) => script,
        (_, Some(hours)) => script.text(" --filter until=").number(hours).text("h"),
    }
}

/// `C:/path`, or a path of the server, which must not look like that.
fn copy(
    place: Place,
    id: &str,
    inside: &RemotePath,
    outside: &RemotePath,
    out: bool,
) -> Result<Script> {
    check_name(id)?;
    inside.check()?;
    outside.check()?;
    let mut there = format!("{id}:").into_bytes();
    there.extend_from_slice(inside.bytes());
    let (from, to) = if out {
        (there, outside.bytes().to_vec())
    } else {
        (outside.bytes().to_vec(), there)
    };
    place.script("engine cp --").args([from, to])
}

impl crate::core::Request for Request {
    fn changes(&self) -> bool {
        !matches!(
            self.what,
            What::List
                | What::Stats
                | What::Images
                | What::Volumes
                | What::Networks
                | What::Usage
                | What::VolumeSizes
                | What::FindStacks
                | What::Inspect { .. }
                | What::Top { .. }
                | What::Validate { .. }
                | What::SaveLogs { .. }
        )
    }

    #[allow(clippy::too_many_lines, reason = "one arm per request")]
    async fn handle(self, session: &Arc<Session>) -> Result<Value> {
        let place = self.place;
        match self.what {
            What::List => {
                let script = place.script(include_str!("list.sh"));
                let text = place.poll(session, "List containers", script).await?;
                let (containers, stacks) = read::containers(&text);
                json(Listed { containers, stacks })
            }
            What::Stats => {
                let script = place
                    .script("engine stats --no-stream --no-trunc --format ")
                    .arg(read::STATS)?;
                let text = place.poll(session, "Read container load", script).await?;
                json(read::stats(&text))
            }
            What::Images => {
                let script = place
                    .script("engine image ls --no-trunc --format ")
                    .arg(read::IMAGES)?;
                json(read::images(
                    &place.text(session, "List images", script).await?,
                ))
            }
            What::Volumes => {
                let value = place.value(session, "List volumes", place.script(VOLUMES));
                json(read::volumes(&value.await?))
            }
            What::Networks => {
                let value = place.value(session, "List networks", place.script(NETWORKS));
                json(read::networks(&value.await?))
            }
            What::Usage => {
                let script = place.script("engine system df --format '{{json .}}'");
                json(read::usage(
                    &place
                        .text(session, "Disk use of containers", script)
                        .await?,
                ))
            }
            What::VolumeSizes => {
                if place.podman {
                    return json(Vec::<()>::new());
                }
                let script = place.script("engine system df -v --format '{{json .Volumes}}'");
                let value = place.value(session, "Sizes of volumes", script).await?;
                let sizes: Vec<_> = value
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|volume| {
                        let text = |name: &str| volume[name].as_str().unwrap_or_default();
                        (text("Name").to_owned(), read::bytes(text("Size")))
                    })
                    .collect();
                json(sizes)
            }
            What::FindStacks => json(find_stacks(session).await?),
            What::Inspect { kind, id } => {
                kind.check(std::slice::from_ref(&id))?;
                let script = place.script(kind.inspect()).args([id])?;
                let value = place.value(session, "Inspect", script).await?;
                json(value.get(0))
            }
            What::Top { id } => {
                check_name(&id)?;
                let script = place.script("engine top").args([id])?;
                json(read::table(
                    &place
                        .text(session, "Programs of a container", script)
                        .await?,
                ))
            }
            What::Act { action, ids } => {
                check_names(&ids)?;
                let (name, command) = action.command();
                json(
                    place
                        .text(session, name, place.script(command).args(ids)?)
                        .await
                        .map(|_| ())?,
                )
            }
            What::Remove {
                kind,
                ids,
                force,
                volumes,
            } => {
                kind.check(&ids)?;
                let mut script = place.script(kind.remove());
                if force && kind != Kind::Network {
                    script = script.text(" -f");
                }
                if volumes && kind == Kind::Container {
                    script = script.text(" -v");
                }
                let script = script.text(" --").args(ids)?;
                json(place.text(session, "Remove", script).await.map(|_| ())?)
            }
            What::Rename { id, name } => {
                check_name(&id)?;
                check_name(&name)?;
                let script = place.script("engine rename --").args([id, name])?;
                json(
                    place
                        .text(session, "Rename a container", script)
                        .await
                        .map(|_| ())?,
                )
            }
            What::Update {
                id,
                policy,
                memory,
                cpus,
            } => {
                let script = update(place, (&id, policy, memory, cpus))?;
                json(
                    place
                        .text(session, "Change limits", script)
                        .await
                        .map(|_| ())?,
                )
            }
            What::Create { kind, name } => {
                check_name(&name)?;
                let script = place.script(match kind {
                    Kind::Volume => "engine volume create --",
                    Kind::Network => "engine network create --",
                    _ => {
                        return Err(Error::invalid_input(
                            "Only volumes and networks can be created.",
                        ));
                    }
                });
                json(
                    place
                        .text(session, "Create", script.args([name])?)
                        .await
                        .map(|_| ())?,
                )
            }
            What::Connect { network, id, on } => {
                check_name(&network)?;
                check_name(&id)?;
                let script = place.script(if on {
                    "engine network connect --"
                } else {
                    "engine network disconnect --"
                });
                let script = script.args([network, id])?;
                json(
                    place
                        .text(session, "Change a network", script)
                        .await
                        .map(|_| ())?,
                )
            }
            What::Prune { what, hours } => {
                let job = place
                    .job(session, "Clean up", prune(place, what, hours))
                    .limit(1800);
                let output = job.output().await?;
                if !output.exit.is_success() {
                    return Err(explain("Clean up", &output));
                }
                let text = String::from_utf8_lossy(&output.out).into_owned();
                // `Total reclaimed space: 1.2MB`
                let freed = text.lines().rev().find_map(|line| {
                    line.strip_prefix("Total reclaimed space:")
                        .or_else(|| line.strip_prefix("Total:"))
                });
                json(freed.map(read::bytes))
            }
            What::Copy {
                id,
                inside,
                outside,
                out,
            } => {
                let script = copy(place, &id, &inside, &outside, out)?;
                let job = place
                    .job(session, "Copy files of a container", script)
                    .limit(1800);
                let output = job.output().await?;
                if output.exit.is_success() {
                    json(())
                } else {
                    Err(explain("Copying", &output))
                }
            }
            What::Validate { path, text } => json(validate(place, session, &path, &text).await?),
            What::SaveLogs { id, to } => {
                check_name(&id)?;
                let script = place
                    .script("exec 2>&1\nengine logs --timestamps")
                    .args([id])?;
                let job = place
                    .job(session, "Save the log of a container", script)
                    .no_limit();
                json(job.to_file(&to).await?)
            }
        }
    }
}

#[cfg(test)]
mod tests;
