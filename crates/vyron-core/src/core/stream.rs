//! Things that keep running and talk both ways, first of all terminals.
//!
//! Output goes to the interface in batches, and the interface confirms what it has shown. When
//! it falls behind, reading stops until it catches up, so a flood of output cannot fill the
//! memory.

use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::{Semaphore, mpsc};
use tokio::time::sleep;
use tokio_util::sync::CancellationToken;

use super::session::Live;
use super::{Core, Session, json, local, read, take};
use crate::databases;
use crate::docker;
use crate::error::{Error, ErrorCode, Result};
use crate::files::RemotePath;
use crate::git::{NetworkRequest, run_network};
use crate::projects::{RunRequest, Runner};
use crate::ssh::{Chunk, Exit, Input, Script, Shell, TerminalRun};
use crate::vault::Status as VaultStatus;

/// Pause between two messages to the interface.
const PAUSE: Duration = Duration::from_millis(8);
const MAX_BATCH: usize = 256 * 1024;
/// Output the interface may have waiting before reading stops.
const MAX_WAITING: usize = 4 * 1024 * 1024;

/// What can be opened on this computer.
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Local {
    Terminal { columns: u16, rows: u16 },
}

/// How a stream ended.
#[derive(Debug, Clone, Default, Serialize)]
pub struct End {
    pub exit: Option<i32>,
    pub signal: Option<String>,
    pub error: Option<Error>,
}

#[derive(Debug, Clone)]
pub enum StreamMessage {
    Output(Vec<u8>),
    /// Always the last message.
    End(End),
}

type Run = Pin<Box<dyn Future<Output = Result<Exit>> + Send>>;
type Sink = Box<dyn Fn(StreamMessage) + Send + Sync>;

/// Counts what the interface has not shown yet.
struct Flow {
    room: Semaphore,
    waiting: AtomicUsize,
}

impl Flow {
    fn new() -> Self {
        Self {
            room: Semaphore::new(MAX_WAITING),
            waiting: AtomicUsize::new(0),
        }
    }

    async fn wait_for(&self, bytes: usize) {
        let permits = u32::try_from(bytes).unwrap_or(u32::MAX);
        if let Ok(permit) = self.room.acquire_many(permits).await {
            permit.forget();
            self.waiting.fetch_add(bytes, Ordering::Relaxed);
        }
    }

    fn shown(&self, bytes: usize) {
        // Never more than was sent, whatever the interface says.
        let before = self
            .waiting
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |waiting| {
                Some(waiting - bytes.min(waiting))
            })
            .unwrap_or_default();
        self.room.add_permits(bytes.min(before));
    }
}

pub(crate) struct Stream {
    server: String,
    input: mpsc::UnboundedSender<Input>,
    flow: Arc<Flow>,
    /// Asks a command to stop; a terminal is hung up instead.
    stop: Option<CancellationToken>,
    closed: CancellationToken,
}

/// A session of a terminal multiplexer on the server.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "tool", rename_all = "snake_case")]
enum Attach {
    Tmux { name: String },
    Screen { name: String },
}

/// What can be opened.
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Open {
    Terminal {
        #[serde(default)]
        folder: Option<RemotePath>,
        #[serde(default)]
        attach: Option<Attach>,
        /// A command the user saw and confirmed; the shell follows it.
        #[serde(default)]
        run: Option<String>,
        columns: u16,
        rows: u16,
    },
    /// Git talking to its host.
    Git(NetworkRequest),
    /// A command, deploy or rollback of a project.
    Project(RunRequest),
    /// A shell in a container.
    ContainerShell {
        id: String,
        #[serde(flatten)]
        place: docker::Place,
        columns: u16,
        rows: u16,
    },
    /// Logs, pulls and compose.
    Docker(docker::Open),
    /// A file, the journal, the kernel.
    Log(crate::logs::Open),
    /// Renewing certificates.
    Certificates(crate::web::Open),
    /// A job of cron, run now.
    CronJob(crate::cron::Open),
    Snippet(crate::snippets::Open),
    /// Ping and the like.
    Network(crate::network::Open),
    /// Copying files to another server.
    Sync(crate::sync::Open),
    /// A backup or restore.
    Database(databases::Open),
}

/// A command without a terminal that shows its output while it runs.
pub(crate) struct Command {
    pub action: &'static str,
    pub script: Script,
    pub root: bool,
}

impl Command {
    /// Runs it. Output that nobody takes in time is left out, and the text says so.
    fn start(
        self,
        session: Arc<Session>,
        cancel: CancellationToken,
    ) -> (Run, mpsc::Receiver<Vec<u8>>) {
        let (output, from_server) = mpsc::channel(256);
        let run = async move {
            let mut lost = false;
            session
                .job(self.action, self.script)
                .root(self.root)
                .no_limit()
                .cancel(&cancel)
                .stream(|chunk| {
                    let (Chunk::Out(data) | Chunk::Err(data)) = chunk;
                    if lost && output.try_send(LEFT_OUT.to_vec()).is_ok() {
                        lost = false;
                    }
                    lost = lost || output.try_send(data.to_vec()).is_err();
                })
                .await
        };
        (Box::pin(run), from_server)
    }
}

const LEFT_OUT: &[u8] = b"\n[VYRON left out some output: it came faster than it could be shown]\n";

/// The login shell of the user, in a folder.
fn terminal_script(
    folder: Option<&RemotePath>,
    attach: Option<&Attach>,
    start: &str,
) -> Result<Script> {
    // bash reports its folder before each prompt, so that a terminal can open there again.
    let mut script = Script::new(
        "export PROMPT_COMMAND='printf \"\\033]633;P;Cwd=%s\\007\" \"$PWD\"'\nunset CDPATH\n",
    );
    if let Some(folder) = folder {
        script = script
            .text("cd -- ")
            .arg(folder.bytes())?
            .text(" || echo 'VYRON could not open this folder.'\n");
    }
    script = match attach {
        Some(Attach::Tmux { name }) => script
            .text("exec tmux attach-session -t ")
            .arg(format!("={name}"))?,
        Some(Attach::Screen { name }) => script.text("exec screen -x -- ").arg(name)?,
        None if start.trim().is_empty() => script,
        None => script.then(&Script::written_by_user(start)),
    };
    Ok(script.text("\nexec \"${SHELL:-/bin/sh}\" -l"))
}

fn in_terminal(
    live: Arc<Live>,
    script: Script,
    size: (u16, u16),
    input: mpsc::UnboundedReceiver<Input>,
) -> (Run, mpsc::Receiver<Vec<u8>>) {
    let (output, from_server) = mpsc::channel(64);
    let run = async move {
        let never = CancellationToken::new();
        live.connection
            .run_in_terminal(TerminalRun {
                script: &script,
                shell: Shell::Plain,
                size,
                limit: None,
                cancel: &never,
                input,
                output,
            })
            .await
    };
    (Box::pin(run), from_server)
}

/// Passes output on: the first bytes at once, then at most one message per [`PAUSE`].
async fn pass_on(mut output: mpsc::Receiver<Vec<u8>>, flow: &Flow, sink: &Sink) {
    while let Some(mut batch) = output.recv().await {
        while batch.len() < MAX_BATCH
            && let Ok(more) = output.try_recv()
        {
            batch.extend_from_slice(&more);
        }
        flow.wait_for(batch.len()).await;
        sink(StreamMessage::Output(batch));
        sleep(PAUSE).await;
    }
}

impl Core {
    /// Opens a stream. `sink` receives its output and, once, its end.
    ///
    /// # Errors
    /// `VaultLocked`, `ServerReadOnly`, `Disconnected` or `InvalidInput`.
    pub fn open_stream(
        &self,
        server: &str,
        request: Value,
        sink: impl Fn(StreamMessage) + Send + Sync + 'static,
    ) -> Result<u64> {
        self.input();
        if server == local::HERE {
            return self.open_local(request, sink);
        }
        let session = self.session(server)?;
        let live = session.live()?;
        let request: Open = read(request)?;
        // Also for terminals: nobody can tell what will be typed into one.
        let changes = match &request {
            Open::Docker(request) => request.changes(),
            Open::Database(request) => request.changes(),
            Open::Log(_) | Open::Network(_) | Open::Sync(_) => false,
            Open::Certificates(request) => request.changes(),
            _ => true,
        };
        if changes {
            session.check_writable()?;
        }
        let (send_input, input) = mpsc::unbounded_channel();
        let (run, from_server, stop): (Run, _, _) = match request {
            Open::Terminal {
                folder,
                attach,
                run,
                columns,
                rows,
            } => {
                let mut start = session.server().terminal_command;
                if let Some(run) = run {
                    start = format!("{start}\n{run}");
                }
                let script = terminal_script(folder.as_ref(), attach.as_ref(), &start)?;
                session.log("Open a terminal", &script.to_text(), None, Instant::now());
                let (run, from_server) = in_terminal(live, script, (columns, rows), input);
                (run, from_server, None)
            }
            Open::ContainerShell {
                id,
                place,
                columns,
                rows,
            } => {
                let script = place.shell(&id)?;
                session.log(
                    "Open a shell in a container",
                    &script.to_text(),
                    None,
                    Instant::now(),
                );
                let (run, from_server) = in_terminal(live, script, (columns, rows), input);
                (run, from_server, None)
            }
            Open::Docker(request) => {
                let stop = CancellationToken::new();
                let command = request.command()?;
                let (run, from_server) = command.start(session, stop.clone());
                (run, from_server, Some(stop))
            }
            Open::Log(request) => {
                let stop = CancellationToken::new();
                let (run, from_server) = request.command()?.start(session, stop.clone());
                (run, from_server, Some(stop))
            }
            Open::Network(request) => {
                let stop = CancellationToken::new();
                let (run, from_server) = request.command()?.start(session, stop.clone());
                (run, from_server, Some(stop))
            }
            Open::Sync(request) => {
                let stop = CancellationToken::new();
                let (output, from_server) = mpsc::channel(64);
                let run = request.run(session, stop.clone(), output)?;
                (Box::pin(run), from_server, Some(stop))
            }
            Open::Certificates(request) => {
                let stop = CancellationToken::new();
                let (run, from_server) = request.command().start(session, stop.clone());
                (run, from_server, Some(stop))
            }
            Open::CronJob(request) => {
                let stop = CancellationToken::new();
                let (run, from_server) = request.command()?.start(session, stop.clone());
                (run, from_server, Some(stop))
            }
            Open::Snippet(request) => {
                let stop = CancellationToken::new();
                let (run, from_server) = request.run(session, stop.clone(), input)?;
                (run, from_server, Some(stop))
            }
            Open::Database(request) => {
                let stop = CancellationToken::new();
                let (output, from_server) = mpsc::channel(64);
                let worker = databases::Worker::new(session, request)?;
                (
                    Box::pin(worker.run(stop.clone(), output)),
                    from_server,
                    Some(stop),
                )
            }
            Open::Git(request) => {
                let stop = CancellationToken::new();
                let cancel = stop.clone();
                let (output, from_server) = mpsc::channel(4096);
                let run = async move {
                    run_network(&session, &request, &cancel, |bytes| {
                        // Only progress; the end of the text is kept for the explanation.
                        let _ = output.try_send(bytes.to_vec());
                    })
                    .await
                };
                (Box::pin(run), from_server, Some(stop))
            }
            Open::Project(request) => {
                let stop = CancellationToken::new();
                let (output, from_server) = mpsc::channel(4096);
                let runner = Runner::new(session, request, input)?;
                (
                    Box::pin(runner.run(stop.clone(), output)),
                    from_server,
                    Some(stop),
                )
            }
        };
        Ok(self.follow(server, send_input, run, from_server, stop, Box::new(sink)))
    }

    /// A shell on this computer.
    fn open_local(
        &self,
        request: Value,
        sink: impl Fn(StreamMessage) + Send + Sync + 'static,
    ) -> Result<u64> {
        self.check_open()?;
        let Local::Terminal { columns, rows } = read(request)?;
        let (send_input, input) = mpsc::unbounded_channel();
        let (run, output) = local::start((columns, rows), input)?;
        Ok(self.follow(
            local::HERE,
            send_input,
            Box::pin(run),
            output,
            None,
            Box::new(sink),
        ))
    }

    /// Lets a stream run and passes on what it says.
    fn follow(
        &self,
        server: &str,
        input: mpsc::UnboundedSender<Input>,
        run: Run,
        output: mpsc::Receiver<Vec<u8>>,
        stop: Option<CancellationToken>,
        sink: Sink,
    ) -> u64 {
        let flow = Arc::new(Flow::new());
        let closed = CancellationToken::new();
        let id = self.next_id();
        take(&self.0.streams).insert(
            id,
            Stream {
                server: server.to_owned(),
                input,
                flow: flow.clone(),
                stop,
                closed: closed.clone(),
            },
        );
        let core = self.clone();
        tokio::spawn(async move {
            let result = tokio::select! {
                (result, ()) = async { tokio::join!(run, pass_on(output, &flow, &sink)) } => Some(result),
                () = closed.cancelled() => None,
            };
            take(&core.0.streams).remove(&id);
            sink(StreamMessage::End(match result {
                Some(Ok(Exit::Code(code))) => End {
                    exit: Some(code),
                    ..End::default()
                },
                Some(Ok(Exit::Signal(signal))) => End {
                    signal: Some(signal),
                    ..End::default()
                },
                Some(Err(error)) => End {
                    error: Some(error),
                    ..End::default()
                },
                None => End::default(),
            }));
        });
        id
    }

    /// Whether the user may use what is running now.
    fn check_open(&self) -> Result<()> {
        match self.vault().status()? {
            VaultStatus::Open => Ok(()),
            _ => Err(Error::new(ErrorCode::VaultLocked, "VYRON is locked.")),
        }
    }

    fn send_to_stream(&self, id: u64, input: Input) {
        // A stream that has just ended is not a mistake of the caller.
        if let Some(stream) = take(&self.0.streams).get(&id) {
            let _ = stream.input.send(input);
        }
    }

    /// Types into a stream.
    ///
    /// # Errors
    /// `VaultLocked`.
    pub fn stream_input(&self, id: u64, bytes: Vec<u8>) -> Result<()> {
        self.check_open()?;
        self.input();
        self.send_to_stream(id, Input::Bytes(bytes));
        Ok(())
    }

    pub fn stream_resize(&self, id: u64, columns: u16, rows: u16) {
        self.send_to_stream(id, Input::Resize { columns, rows });
    }

    /// The interface has shown this many bytes.
    pub fn stream_shown(&self, id: u64, bytes: usize) {
        if let Some(stream) = take(&self.0.streams).get(&id) {
            stream.flow.shown(bytes);
        }
    }

    /// Ends a stream and what runs in it, like closing the window of a terminal.
    pub fn stream_close(&self, id: u64) {
        self.send_to_stream(id, Input::HangUp);
        let Some((stop, closed)) = take(&self.0.streams)
            .get(&id)
            .map(|stream| (stream.stop.clone(), stream.closed.clone()))
        else {
            return;
        };
        // It gets a moment to end by itself, also when nobody reads the output any more.
        let patience = if let Some(stop) = stop {
            stop.cancel();
            Duration::from_secs(10)
        } else {
            Duration::from_secs(1)
        };
        tokio::spawn(async move {
            sleep(patience).await;
            closed.cancel();
        });
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Multiplexed {
    tool: &'static str,
    name: String,
    /// What the tool says about it, for example whether somebody looks at it.
    note: String,
}

const LIST_SESSIONS: &str = r"if command -v tmux >/dev/null 2>&1; then
  tmux list-sessions -F 'tmux:#{?session_attached,in use,free}:#{session_name}' 2>/dev/null
fi
if command -v screen >/dev/null 2>&1; then
  screen -ls 2>/dev/null | sed -n 's/^[[:space:]]\{1,\}\([0-9]\{1,\}\.[^[:space:]]*\).*(\([^)]*\))[[:space:]]*$/screen:\2:\1/p'
fi
true";

fn parse_sessions(text: &str) -> Vec<Multiplexed> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, ':');
            let tool = match parts.next()? {
                "tmux" => "tmux",
                "screen" => "screen",
                _ => return None,
            };
            let note = parts.next()?.to_lowercase();
            Some(Multiplexed {
                tool,
                name: parts.next()?.to_owned(),
                note,
            })
        })
        .collect()
}

/// Requests about terminals.
#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(super) enum Request {
    /// Sessions of tmux and screen that can be joined.
    Sessions,
    /// Types the command that goes to a folder into a terminal.
    Cd { id: u64, path: RemotePath },
}

impl super::Request for Request {
    fn changes(&self) -> bool {
        false
    }

    async fn handle(self, session: &Arc<Session>) -> Result<Value> {
        match self {
            Self::Sessions => {
                let script = Script::new(LIST_SESSIONS);
                let text = session.job("List terminal sessions", script).text().await?;
                json(parse_sessions(&text))
            }
            Self::Cd { id, path } => {
                if path.bytes().iter().any(u8::is_ascii_control) {
                    return Err(Error::invalid_input(
                        "The name of this folder cannot be typed into a terminal.",
                    ));
                }
                let known = take(&session.core.0.streams)
                    .get(&id)
                    .is_some_and(|stream| stream.server == session.id());
                if !known {
                    return Err(Error::new(ErrorCode::NotFound, "This terminal has ended."));
                }
                let line = Script::new("cd -- ").arg(path.bytes())?.text("\r");
                session
                    .core
                    .stream_input(id, line.to_text().as_bytes().to_vec())?;
                json(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sessions_of_both_tools_are_read() {
        let found = parse_sessions("tmux:free:my work\nscreen:Attached:123.pts-0.host\nnoise\n");
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].tool, found[0].name.as_str()), ("tmux", "my work"));
        assert_eq!(found[1].note, "attached");
    }

    #[tokio::test]
    async fn output_waits_for_an_interface_that_falls_behind() {
        let flow = Flow::new();
        flow.wait_for(MAX_WAITING).await;
        let more = flow.wait_for(10);
        tokio::pin!(more);
        assert!(
            tokio::time::timeout(Duration::from_millis(20), &mut more)
                .await
                .is_err()
        );
        flow.shown(100);
        more.await;
        // Confirming more than was sent makes no extra room.
        flow.shown(usize::MAX);
        assert_eq!(flow.room.available_permits(), MAX_WAITING);
    }
}
