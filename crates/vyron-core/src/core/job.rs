//! One command on a server, with everything that belongs to it: rights, time limit, log entry.

use std::time::{Duration, Instant};

use tokio_util::sync::CancellationToken;

use super::Session;
use crate::error::{Error, ErrorCode, Result};
use crate::history::{Activity, now};
use crate::ssh::{Chunk, Elevation, Exit, Output, Script};

const DEFAULT_LIMIT: Duration = Duration::from_secs(60);
/// Longer scripts are cut in the activity log.
const MAX_LOGGED: usize = 4000;

/// Built with [`Session::job`].
#[derive(Debug)]
#[must_use = "a job does nothing until it is run"]
pub struct Job<'a> {
    session: &'a Session,
    action: &'a str,
    script: Script,
    root: bool,
    limit: Option<Duration>,
    once: bool,
    shown: Option<&'static str>,
    cancel: CancellationToken,
}

/// What a failed command said, for the user.
pub(crate) fn failure(action: &str, output: &Output) -> Error {
    let text = String::from_utf8_lossy(&output.err);
    let text = if text.trim().is_empty() {
        String::from_utf8_lossy(&output.out)
    } else {
        text
    };
    let tail: Vec<&str> = text.trim().lines().rev().take(20).collect();
    let detail = tail.into_iter().rev().collect::<Vec<_>>().join("\n");
    let mut error = Error::new(ErrorCode::Remote, format!("{action} failed."));
    let lower = detail.to_lowercase();
    let error = if lower.contains("permission denied") || lower.contains("operation not permitted")
    {
        error.code = ErrorCode::PermissionDenied;
        error.with_hint("This user may not do that. Try again with sudo.")
    } else if lower.contains("no space left") {
        error.with_hint("The disk of the server is full.")
    } else {
        error
    };
    if detail.is_empty() {
        error.with_detail(format!("{:?}", output.exit))
    } else {
        error.with_detail(detail)
    }
}

impl<'a> Job<'a> {
    pub(super) fn new(session: &'a Session, action: &'a str, script: Script) -> Self {
        Self {
            session,
            action,
            script,
            root: false,
            limit: Some(DEFAULT_LIMIT),
            once: false,
            shown: None,
            cancel: CancellationToken::new(),
        }
    }

    /// Runs as root, in the way chosen for this server.
    pub fn root(mut self, root: bool) -> Self {
        self.root = root;
        self
    }

    pub fn limit(mut self, seconds: u64) -> Self {
        self.limit = Some(Duration::from_secs(seconds));
        self
    }

    pub fn no_limit(mut self) -> Self {
        self.limit = None;
        self
    }

    /// Repeated by itself (metrics): logged the first time per connection only.
    pub fn repeated(mut self) -> Self {
        self.once = true;
        self
    }

    /// Logs this instead of the script, when the script contains content of the user.
    pub fn log_as(mut self, text: &'static str) -> Self {
        self.shown = Some(text);
        self
    }

    pub fn cancel(mut self, cancel: &CancellationToken) -> Self {
        self.cancel = cancel.clone();
        self
    }

    /// Runs and passes output on as it arrives.
    pub async fn stream(self, on_chunk: impl FnMut(Chunk<'_>) + Send) -> Result<Exit> {
        let live = self.session.live()?;
        let elevation = if self.root {
            self.session.elevation().await?
        } else {
            Elevation::None
        };
        let started = Instant::now();
        let result = live
            .connection
            .run(&self.script, &elevation, self.limit, &self.cancel, on_chunk)
            .await;
        if matches!(&result, Err(error) if error.code == ErrorCode::SudoRefused) {
            self.session.forget_sudo_password();
        }
        if !self.once || live.first_time(self.action) {
            let exit = match &result {
                Ok(Exit::Code(code)) => Some(*code),
                _ => None,
            };
            let mut command = self.shown.map_or_else(
                || self.script.to_text().to_string(),
                |shown| format!("# {shown}"),
            );
            if self.root {
                command.insert_str(0, "# as root\n");
            }
            self.session.log(self.action, &command, exit, started);
        }
        result
    }

    /// Runs and returns everything, whatever the exit status.
    pub async fn output(self) -> Result<Output> {
        const MAX_OUTPUT: usize = 16 * 1024 * 1024;
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let stop = CancellationToken::new();
        let cancel = self.cancel.child_token();
        let job = Self {
            cancel: cancel.clone(),
            ..self
        };
        let run = job.stream(|chunk| {
            let (buffer, data) = match chunk {
                Chunk::Out(data) => (&mut out, data),
                Chunk::Err(data) => (&mut err, data),
            };
            if buffer.len() + data.len() > MAX_OUTPUT {
                stop.cancel();
                cancel.cancel();
            } else {
                buffer.extend_from_slice(data);
            }
        });
        let exit = run.await;
        if stop.is_cancelled() {
            return Err(Error::new(
                ErrorCode::Remote,
                "The command printed too much.",
            ));
        }
        Ok(Output {
            exit: exit?,
            out,
            err,
        })
    }

    /// Runs and returns the output of a command that succeeded.
    pub async fn bytes(self) -> Result<Vec<u8>> {
        let action = self.action;
        let output = self.output().await?;
        if output.exit.is_success() {
            Ok(output.out)
        } else {
            Err(failure(action, &output))
        }
    }

    pub async fn text(self) -> Result<String> {
        let bytes = self.bytes().await?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    pub async fn done(self) -> Result<()> {
        self.bytes().await.map(|_| ())
    }
}

impl Session {
    /// Writes to the activity log, without secrets. A log that cannot be written stops nothing.
    pub(crate) fn log(&self, action: &str, command: &str, exit: Option<i32>, started: Instant) {
        let mut command = self.core.redact(command);
        if let Some((end, _)) = command.char_indices().nth(MAX_LOGGED) {
            command.truncate(end);
            command.push_str("\n…");
        }
        let server = self.server();
        let _ = self.core.history().add_activity(&Activity {
            id: 0,
            time: now(),
            server: server.id,
            name: server.name,
            action: action.to_owned(),
            command,
            exit,
            millis: i64::try_from(started.elapsed().as_millis()).unwrap_or(i64::MAX),
        });
    }
}
