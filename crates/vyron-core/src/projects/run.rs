//! Running commands and deploys: step after step, one run per project at a time.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Deserialize;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::{Project, find, health, rollback_target};
use crate::core::{Core, Event, Session, take};
use crate::error::{Error, ErrorCode, Result};
use crate::files::RemotePath;
use crate::git::{self, Network, NetworkRequest, PullKind};
use crate::history::{BlobKey, Run, RunKind, RunState, RunStep, now};
use crate::ssh::{Exit, Input, Script, Shell, TerminalRun};
use crate::store::{Command, PullMode, Work};

/// Output of one step that is stored: this much of its beginning and of its end.
const KEEP_START: usize = 1024 * 1024;
const KEEP_END: usize = 3 * 1024 * 1024;

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
enum What {
    Deploy,
    Command {
        id: String,
    },
    /// Without a run: to before the deploy that brought the current version.
    Rollback {
        #[serde(default)]
        run: Option<i64>,
    },
}

#[derive(Debug, Deserialize)]
pub(crate) struct RunRequest {
    project: String,
    /// The git account for pulls; without one the server uses its own login.
    #[serde(default)]
    account: Option<String>,
    columns: u16,
    rows: u16,
    #[serde(flatten)]
    what: What,
}

#[derive(Debug, Clone)]
enum Task {
    Pull,
    Command(Command),
    Health,
    GoBack(String),
}

/// Takes what is typed to the step that runs now.
#[derive(Debug)]
struct Keyboard {
    size: Mutex<(u16, u16)>,
    to: Mutex<Option<mpsc::UnboundedSender<Input>>>,
}

impl Keyboard {
    async fn pass_on(&self, mut input: mpsc::UnboundedReceiver<Input>) {
        while let Some(action) = input.recv().await {
            match action {
                // The run is cancelled in an orderly way instead.
                Input::HangUp => continue,
                Input::Resize { columns, rows } => *take(&self.size) = (columns, rows),
                Input::Bytes(_) => {}
            }
            if let Some(to) = take(&self.to).as_ref() {
                let _ = to.send(action);
            }
        }
    }
}

/// Keeps the beginning and the end of long output.
#[derive(Debug, Default)]
struct Kept(Vec<u8>, bool);

impl Kept {
    fn add(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
        if self.0.len() > KEEP_START + 2 * KEEP_END {
            self.0.drain(KEEP_START..self.0.len() - KEEP_END);
            self.1 = true;
        }
    }

    fn text(&self) -> String {
        if !self.1 {
            return String::from_utf8_lossy(&self.0).into_owned();
        }
        let (start, end) = self.0.split_at(KEEP_START);
        format!(
            "{}\r\n[VYRON left out a part of this long output]\r\n{}",
            String::from_utf8_lossy(start),
            String::from_utf8_lossy(end)
        )
    }
}

/// Makes the project free again, whatever happens to the run.
struct Reserved(Core, String);

impl Drop for Reserved {
    fn drop(&mut self) {
        take(&self.0.0.runs).remove(&self.1);
    }
}

pub(crate) struct Runner {
    session: Arc<Session>,
    project: Project,
    tasks: Vec<(Task, bool)>,
    run: Run,
    account: Option<String>,
    pull: PullKind,
    keep: u32,
    key: BlobKey,
    /// Nothing for commands that only follow a log.
    reserved: Option<Reserved>,
    keyboard: Arc<Keyboard>,
    kept: Mutex<Vec<Kept>>,
}

fn title(task: &Task) -> String {
    match task {
        Task::Pull => "Pull".to_owned(),
        Task::Command(command) => command.name.clone(),
        Task::Health => "Health check".to_owned(),
        Task::GoBack(commit) => format!("Go back to {}", commit.get(..7).unwrap_or(commit)),
    }
}

/// Kind, title, and the steps, each with whether it may fail.
type Plan = (RunKind, String, Vec<(Task, bool)>);

fn plan(core: &Core, project: &Project, what: &What) -> Result<Plan> {
    let deploy = || {
        project
            .pipeline
            .iter()
            .map(|step| {
                let task = match &step.work {
                    Work::Pull => Task::Pull,
                    Work::Health => Task::Health,
                    Work::Command { id } => Task::Command(
                        project
                            .command(id)
                            .cloned()
                            .ok_or_else(|| Error::internal("A step has no command."))?,
                    ),
                };
                Ok((task, step.may_fail))
            })
            .collect::<Result<Vec<_>>>()
    };
    Ok(match what {
        What::Deploy => {
            let tasks = deploy()?;
            if tasks.is_empty() {
                return Err(
                    Error::invalid_input("This project has no deploy steps yet.")
                        .with_hint("Add them in the settings of the project."),
                );
            }
            (RunKind::Deploy, "Deploy".to_owned(), tasks)
        }
        What::Command { id } => {
            let command = project
                .command(id)
                .cloned()
                .ok_or_else(|| Error::new(ErrorCode::NotFound, "This command no longer exists."))?;
            let mut tasks = Vec::new();
            if command.pull_first {
                tasks.push((Task::Pull, false));
            }
            let name = command.name.clone();
            tasks.push((Task::Command(command), false));
            (RunKind::Command, name, tasks)
        }
        What::Rollback { run } => {
            let runs = core.history().runs(&project.id, 500)?;
            let commit = match run {
                Some(id) => runs
                    .iter()
                    .find(|run| run.id == *id && run.state == RunState::Done)
                    .and_then(|run| run.after.clone()),
                None => rollback_target(&runs).map(|(commit, _)| commit),
            };
            let commit = commit.ok_or_else(|| {
                Error::new(
                    ErrorCode::NotFound,
                    "There is no earlier version to go back to.",
                )
                .with_hint("VYRON knows the versions it deployed itself.")
            })?;
            // What comes after the pull; without a pull everything.
            let steps = deploy()?;
            let after = steps
                .iter()
                .position(|(task, _)| matches!(task, Task::Pull))
                .map_or(0, |position| position + 1);
            let mut tasks = vec![(Task::GoBack(commit), false)];
            tasks.extend(steps.into_iter().skip(after));
            (RunKind::Rollback, "Roll back".to_owned(), tasks)
        }
    })
}

impl Runner {
    /// Checks the request and reserves the project.
    pub(crate) fn new(
        session: Arc<Session>,
        request: RunRequest,
        input: mpsc::UnboundedReceiver<Input>,
    ) -> Result<Self> {
        let core = session.core.clone();
        let project = find(&session, &request.project)?;
        let (kind, title_of_run, tasks) = plan(&core, &project, &request.what)?;
        let (pull, keep) = core.data(|data| {
            let pull = match data.settings.pull_mode {
                PullMode::FastForward => PullKind::FastForward,
                PullMode::Rebase => PullKind::Rebase,
            };
            (pull, u32::from(data.settings.keep_run_output))
        })?;
        let run = Run {
            id: 0,
            project: project.id.clone(),
            server: session.id(),
            kind,
            title: title_of_run,
            user: String::new(),
            time: now(),
            millis: 0,
            state: RunState::Running,
            before: None,
            after: None,
            steps: tasks
                .iter()
                .map(|(task, _)| RunStep {
                    name: title(task),
                    state: RunState::Waiting,
                    millis: 0,
                    exit: None,
                    message: None,
                })
                .collect(),
            has_output: true,
        };
        let key = core.blob_key()?;
        let follows = matches!(tasks.last(), Some((Task::Command(command), _)) if command.follow);
        let reserved = if follows {
            None
        } else {
            let mut runs = take(&core.0.runs);
            if let Some(other) = runs.get(&project.id) {
                return Err(Error::new(
                    ErrorCode::Busy,
                    format!("\"{}\" is still running for {}.", other.title, project.name),
                )
                .with_hint("Wait for it or cancel it in the Output panel."));
            }
            runs.insert(project.id.clone(), run.clone());
            Some(Reserved(core.clone(), project.id.clone()))
        };
        let keyboard = Arc::new(Keyboard {
            size: Mutex::new((request.columns, request.rows)),
            to: Mutex::default(),
        });
        let typed = keyboard.clone();
        tokio::spawn(async move { typed.pass_on(input).await });
        Ok(Self {
            session,
            project,
            tasks,
            run,
            account: request.account,
            pull,
            keep,
            key,
            reserved,
            keyboard,
            kept: Mutex::default(),
        })
    }

    fn tell(&self) {
        if self.reserved.is_none() {
            return;
        }
        take(&self.session.core.0.runs).insert(self.project.id.clone(), self.run.clone());
        self.session.core.emit(Event::Run {
            run: self.run.clone(),
        });
    }

    fn record(&self, bytes: &[u8]) {
        if let Some(kept) = take(&self.kept).last_mut() {
            kept.add(bytes);
        }
    }

    fn folder(&self) -> RemotePath {
        RemotePath::from_text(&self.project.path)
    }

    /// The commit that is checked out; nothing outside a repository.
    async fn commit(&self) -> Option<String> {
        let status = git::status(&self.session, &self.folder()).await.ok()?;
        status.head.map(|head| head.hash)
    }

    pub(crate) async fn run(
        mut self,
        cancel: CancellationToken,
        output: mpsc::Sender<Vec<u8>>,
    ) -> Result<Exit> {
        let started = Instant::now();
        if self.reserved.is_some() {
            self.run.user = self
                .session
                .probe()
                .await
                .map_or_else(|_| String::new(), |p| p.user);
            self.run.before = self.commit().await;
        }
        let mut result = Ok(Exit::Code(0));
        for index in 0..self.tasks.len() {
            let (task, may_fail) = self.tasks[index].clone();
            self.run.steps[index].state = RunState::Running;
            self.tell();
            take(&self.kept).push(Kept::default());
            if self.tasks.len() > 1 {
                let heading = format!(
                    "\x1b[0m{}\x1b[1;35m{}\x1b[0m\r\n",
                    if index > 0 { "\r\n" } else { "" },
                    self.run.steps[index].name
                );
                let _ = output.send(heading.into_bytes()).await;
            }
            let step_started = Instant::now();
            let ended = self.perform(&task, &cancel, &output).await;
            let step = &mut self.run.steps[index];
            step.millis = millis(step_started);
            if let Ok(Exit::Code(code)) = &ended {
                step.exit = Some(*code);
            }
            if let Err(error) = &ended {
                step.message = Some(
                    [Some(error.message.as_str()), error.hint.as_deref()]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(" "),
                );
            }
            step.state = match &ended {
                Ok(exit) if exit.is_success() => RunState::Done,
                Err(error) if error.code == ErrorCode::Cancelled => RunState::Cancelled,
                Err(error) if error.code == ErrorCode::Disconnected => RunState::Failed,
                _ if may_fail => RunState::Warned,
                _ => RunState::Failed,
            };
            if step.state == RunState::Warned {
                let text = format!(
                    "\x1b[33m{} failed, which is allowed. Going on.\x1b[0m\r\n",
                    step.name
                );
                let _ = output.send(text.into_bytes()).await;
            } else if step.state != RunState::Done {
                result = ended;
                break;
            }
        }
        self.run.state = self
            .run
            .steps
            .iter()
            .map(|step| step.state)
            .find(|state| matches!(state, RunState::Failed | RunState::Cancelled))
            .unwrap_or(RunState::Done);
        self.run.millis = millis(started);
        self.finish().await;
        result
    }

    /// Stores the run.
    async fn finish(&mut self) {
        if self.reserved.is_none() {
            return;
        }
        self.run.after = self.commit().await;
        let core = &self.session.core;
        let output: Vec<String> = take(&self.kept)
            .iter()
            .map(|kept| core.redact(&kept.text()))
            .collect();
        // A history that cannot be written does not undo the deploy.
        if let Ok(id) = core
            .history()
            .add_run(&self.key, &self.run, &output, self.keep)
        {
            self.run.id = id;
        }
        self.reserved = None;
        core.emit(Event::Run {
            run: self.run.clone(),
        });
    }

    async fn perform(
        &self,
        task: &Task,
        cancel: &CancellationToken,
        output: &mpsc::Sender<Vec<u8>>,
    ) -> Result<Exit> {
        // Lines of git and of VYRON itself end like those of a terminal.
        let say = |bytes: &[u8]| {
            self.record(bytes);
            let _ = output.try_send(bytes.to_vec());
        };
        match task {
            Task::Command(command) => self.command(command, cancel, output).await,
            Task::Health => {
                let Some(health) = &self.project.health else {
                    return Err(Error::internal("There is no health check."));
                };
                health::check(&self.session, health, cancel, |line| {
                    say(format!("{line}\r\n").as_bytes());
                })
                .await?;
                Ok(Exit::Code(0))
            }
            Task::Pull => {
                self.check_branch().await?;
                let request = NetworkRequest {
                    path: self.folder(),
                    account: self.account.clone(),
                    action: Network::Pull {
                        mode: self.pull,
                        stash: false,
                    },
                };
                git::run_network(&self.session, &request, cancel, say).await
            }
            Task::GoBack(commit) => {
                let said = git::reset(&self.session, &self.folder(), commit).await?;
                say(format!("{}\r\n", said.trim_end()).as_bytes());
                Ok(Exit::Code(0))
            }
        }
    }

    /// Pulling another branch than the one that is meant would deploy the wrong thing.
    async fn check_branch(&self) -> Result<()> {
        let wanted = &self.project.branch;
        if wanted.is_empty() {
            return Ok(());
        }
        let status = git::status(&self.session, &self.folder()).await?;
        if status.branch.as_ref() == Some(wanted) {
            return Ok(());
        }
        let found = status.branch.unwrap_or(status.described);
        Err(Error::invalid_input(format!(
            "The project deploys the branch {wanted}, but {found} is checked out."
        ))
        .with_hint("Switch the branch in Files, or change the project."))
    }

    async fn command(
        &self,
        command: &Command,
        cancel: &CancellationToken,
        output: &mpsc::Sender<Vec<u8>>,
    ) -> Result<Exit> {
        let folder = RemotePath::from_text(&self.project.place(&command.folder));
        let script = Script::written_by_user(&command.script).in_folder(folder.bytes())?;
        let live = self.session.live()?;
        let shell = self.session.server().shell;
        let (typed, input) = mpsc::unbounded_channel();
        *take(&self.keyboard.to) = Some(typed);
        let size = *take(&self.keyboard.size);
        let (send, mut from_server) = mpsc::channel::<Vec<u8>>(64);
        let limit = (command.timeout_seconds > 0)
            .then(|| Duration::from_secs(command.timeout_seconds.into()));
        let started = Instant::now();
        let run = live.connection.run_in_terminal(TerminalRun {
            script: &script,
            shell: Shell::Login(&shell),
            size,
            limit,
            cancel,
            input,
            output: send,
        });
        let copy = async {
            while let Some(bytes) = from_server.recv().await {
                self.record(&bytes);
                let _ = output.send(bytes).await;
            }
        };
        let (exit, ()) = tokio::join!(run, copy);
        *take(&self.keyboard.to) = None;
        let code = match &exit {
            Ok(Exit::Code(code)) => Some(*code),
            _ => None,
        };
        let name = format!("{}: {}", self.project.name, command.name);
        self.session.log(&name, &script.to_text(), code, started);
        exit
    }
}

fn millis(since: Instant) -> i64 {
    i64::try_from(since.elapsed().as_millis()).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_output_keeps_its_beginning_and_its_end() {
        let mut kept = Kept::default();
        kept.add(b"first");
        for _ in 0..10 {
            kept.add(&vec![b'x'; KEEP_START]);
        }
        kept.add(b"last");
        let text = kept.text();
        assert!(text.starts_with("first") && text.ends_with("last"));
        assert!(text.contains("left out a part"));
        assert!(text.len() < KEEP_START + 2 * KEEP_END + 100);
    }
}
