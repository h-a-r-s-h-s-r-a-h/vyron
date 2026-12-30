//! One command on a server, with everything that belongs to it: rights, time limit, log entry.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tokio_util::sync::CancellationToken;

use super::Session;
use crate::error::{Error, ErrorCode, Result};
use crate::history::{Activity, now};
use crate::ssh::{Chunk, Data, Elevation, Exit, Output, Script};

const DEFAULT_LIMIT: Duration = Duration::from_secs(60);
/// Longer scripts are cut in the activity log.
const MAX_LOGGED: usize = 4000;

/// Built with [`Session::job`].
#[allow(
    missing_debug_implementations,
    reason = "holds a reader, and nobody prints a job"
)]
#[must_use = "a job does nothing until it is run"]
pub struct Job<'a> {
    session: &'a Session,
    action: &'a str,
    script: Script,
    root: bool,
    limit: Option<Duration>,
    once: bool,
    shown: Option<&'a str>,
    cancel: CancellationToken,
    data: Option<Data>,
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
            data: None,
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
    pub fn log_as(mut self, text: &'a str) -> Self {
        self.shown = Some(text);
        self
    }

    pub fn cancel(mut self, cancel: &CancellationToken) -> Self {
        self.cancel = cancel.clone();
        self
    }

    /// Content the script finds on its standard input.
    pub(crate) fn data(mut self, data: Data) -> Self {
        self.data = Some(data);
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
            .run_with(
                &self.script,
                self.data,
                &elevation,
                self.limit,
                &self.cancel,
                on_chunk,
            )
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

    /// Writes the output to a file on this computer. Returns how many bytes there were.
    pub async fn to_file(self, path: &Path) -> Result<u64> {
        self.to_file_with(path, |_| {}).await
    }

    /// Like [`Self::to_file`], and tells how many bytes there are so far. A file that is
    /// already there is replaced only when everything went well.
    pub async fn to_file_with(
        self,
        path: &Path,
        mut progress: impl FnMut(u64) + Send,
    ) -> Result<u64> {
        let action = self.action;
        let local = |error: std::io::Error| {
            Error::new(
                ErrorCode::LocalIo,
                "The file on this computer could not be written.",
            )
            .with_detail(error.to_string())
        };
        let mut part = path.as_os_str().to_owned();
        part.push(".part");
        let part = PathBuf::from(part);
        let mut file = std::io::BufWriter::new(std::fs::File::create(&part).map_err(local)?);
        let (mut size, mut err, mut broken) = (0, Vec::new(), None);
        let stop = self.cancel.child_token();
        let job = self.cancel(&stop);
        let exit = job
            .stream(|chunk| match chunk {
                Chunk::Out(data) if broken.is_none() => {
                    size += data.len() as u64;
                    progress(size);
                    if let Err(error) = file.write_all(data) {
                        broken = Some(error);
                        stop.cancel();
                    }
                }
                Chunk::Out(_) => {}
                Chunk::Err(data) if err.len() < 64 * 1024 => err.extend_from_slice(data),
                Chunk::Err(_) => {}
            })
            .await;
        let result = match (broken, exit) {
            (Some(error), _) => Err(local(error)),
            (None, Err(error)) => Err(error),
            (None, Ok(exit)) if exit.is_success() => file
                .flush()
                .and_then(|()| std::fs::rename(&part, path))
                .map(|()| size)
                .map_err(local),
            (None, Ok(exit)) => Err(failure(
                action,
                &Output {
                    exit,
                    out: Vec::new(),
                    err,
                },
            )),
        };
        if result.is_err() {
            let _ = std::fs::remove_file(&part);
        }
        result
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
