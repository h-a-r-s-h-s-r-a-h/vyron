//! What runs for a while and shows its output: logs, events, pulls and compose.

use serde::Deserialize;

use super::{Place, check_image, check_name};
use crate::core::Command;
use crate::error::{Error, Result};
use crate::files::RemotePath;
use crate::ssh::Script;

/// Which stack.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Stack {
    /// Empty for a stack that never ran: compose then decides.
    #[serde(default)]
    name: String,
    /// The first one decides about the folder unless there is one.
    files: Vec<RemotePath>,
    #[serde(default)]
    folder: Option<RemotePath>,
    #[serde(default)]
    env_files: Vec<RemotePath>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Task {
    Up,
    Down,
    /// Also deletes the volumes of the stack.
    DownWithVolumes,
    Stop,
    Restart,
    Pull,
    Build,
    /// Builds everything again from the start.
    Rebuild,
    Recreate,
    /// Pull, create again what changed, remove the old images.
    Update,
    Logs,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "what", rename_all = "snake_case")]
enum What {
    Logs {
        id: String,
        #[serde(flatten)]
        range: Range,
    },
    Events,
    Pull {
        image: String,
    },
    Stack {
        stack: Stack,
        task: Task,
        #[serde(default)]
        services: Vec<String>,
        #[serde(flatten)]
        range: Range,
    },
}

/// Which part of a log.
#[derive(Debug, Clone, Default, Deserialize)]
struct Range {
    /// The last lines; all without it.
    #[serde(default)]
    tail: Option<u32>,
    #[serde(default)]
    since: Option<String>,
    #[serde(default)]
    until: Option<String>,
    #[serde(default)]
    timestamps: bool,
    #[serde(default)]
    follow: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Open {
    #[serde(flatten)]
    place: Place,
    #[serde(flatten)]
    what: What,
}

/// `90m`, `2h`, `2026-12-30T10:00:00`, `2026-12-30T10:00:00Z`
fn check_time(text: &str) -> Result<()> {
    let fine = text.starts_with(|c: char| c.is_ascii_digit())
        && text.len() <= 40
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | ':' | '.' | '+'));
    if fine {
        Ok(())
    } else {
        Err(Error::invalid_input(
            "Write a time like 2h, 30m or 2026-12-30T10:00:00.",
        ))
    }
}

impl Range {
    fn add(&self, mut script: Script) -> Result<Script> {
        if let Some(tail) = self.tail {
            script = script.text(" --tail ").number(tail);
        }
        for (option, time) in [(" --since ", &self.since), (" --until ", &self.until)] {
            if let Some(time) = time {
                check_time(time)?;
                script = script.text(option).arg(time)?;
            }
        }
        if self.timestamps {
            script = script.text(" --timestamps");
        }
        if self.follow {
            script = script.text(" --follow");
        }
        Ok(script)
    }
}

impl Stack {
    /// Adds a call of compose for this stack.
    fn compose(&self, script: Script) -> Result<Script> {
        let mut script = script.text("engine compose");
        if !self.name.is_empty() {
            check_name(&self.name)?;
            script = script.text(" -p ").arg(&self.name)?;
        }
        if let Some(folder) = &self.folder {
            script = script.text(" --project-directory ").arg(folder)?;
        }
        for file in &self.files {
            file.check()?;
            script = script.text(" -f ").arg(file)?;
        }
        for file in &self.env_files {
            script = script.text(" --env-file ").arg(file)?;
        }
        Ok(script)
    }
}

impl Task {
    /// For the activity log, the steps, and whether the services are named in each.
    fn plan(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Self::Up => ("Start a stack", &[" up -d"]),
            Self::Down => ("Take a stack down", &[" down"]),
            Self::DownWithVolumes => ("Take a stack down with its volumes", &[" down --volumes"]),
            Self::Stop => ("Stop a stack", &[" stop"]),
            Self::Restart => ("Restart a stack", &[" restart"]),
            Self::Pull => ("Pull the images of a stack", &[" pull"]),
            Self::Build => ("Build a stack", &[" build"]),
            Self::Rebuild => (
                "Build a stack without the cache",
                &[" build --no-cache --pull"],
            ),
            Self::Recreate => ("Create a stack again", &[" up -d --force-recreate"]),
            Self::Update => ("Update a stack", &[" pull", " up -d"]),
            Self::Logs => ("Logs of a stack", &[" logs --no-color"]),
        }
    }
}

fn stack_script(
    place: Place,
    stack: &Stack,
    task: Task,
    services: &[String],
    range: &Range,
) -> Result<Script> {
    if stack.name.is_empty() && stack.files.is_empty() {
        return Err(Error::invalid_input("Which stack?"));
    }
    services.iter().try_for_each(|name| check_name(name))?;
    if !services.is_empty() && matches!(task, Task::Down | Task::DownWithVolumes) {
        return Err(Error::invalid_input(
            "Only a whole stack can be taken down.",
        ));
    }
    let mut script = place.script("exec 2>&1\nexport COMPOSE_PROGRESS=plain\n");
    let (_, steps) = task.plan();
    for (index, step) in steps.iter().enumerate() {
        if index > 0 {
            script = script.text(" && ");
        }
        script = stack.compose(script)?.text(step);
        if task == Task::Logs {
            script = range.add(script)?;
        }
        // Other services are left alone, also when this one depends on them.
        if !services.is_empty() && step.starts_with(" up") {
            script = script.text(" --no-deps");
        }
        script = script.args(services)?;
    }
    if task == Task::Update {
        script = script.text(" && engine image prune -f");
    }
    Ok(script)
}

impl Open {
    /// Following a log changes nothing.
    pub(crate) fn changes(&self) -> bool {
        match &self.what {
            What::Logs { .. } | What::Events => false,
            What::Pull { .. } => true,
            What::Stack { task, .. } => *task != Task::Logs,
        }
    }

    pub(crate) fn command(&self) -> Result<Command> {
        let place = self.place;
        let (action, script) = match &self.what {
            What::Logs { id, range } => {
                check_name(id)?;
                let script = place.script("exec 2>&1\nengine logs");
                ("Logs of a container", range.add(script)?.args([id])?)
            }
            What::Events => (
                "Container events",
                place.script("exec 2>&1\nengine events --since 1h"),
            ),
            What::Pull { image } => {
                check_image(image)?;
                let script = place.script("exec 2>&1\nengine pull --").args([image])?;
                ("Pull an image", script)
            }
            What::Stack {
                stack,
                task,
                services,
                range,
            } => (
                task.plan().0,
                stack_script(place, stack, *task, services, range)?,
            ),
        };
        Ok(Command {
            action,
            script,
            root: place.root,
        })
    }
}
