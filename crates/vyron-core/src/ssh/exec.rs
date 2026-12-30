//! Running scripts on a server: the one mechanism every feature uses.

use std::time::Duration;

use russh::ChannelMsg;
use tokio::io::{AsyncRead, AsyncReadExt as _};
use tokio::sync::mpsc;
use tokio::time::{Instant, sleep_until};
use tokio_util::sync::CancellationToken;

use super::connect::Connection;
use super::script::{DATA_MARK, SUDO_REFUSED, Script};
use crate::error::{Error, ErrorCode, Result};
use crate::secret::Secret;

/// How long a program gets to stop after Ctrl-C.
const INTERRUPT_GRACE: Duration = Duration::from_secs(5);
/// Most output kept by [`Connection::output`]; more is an error, not a slow computer.
const MAX_OUTPUT: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chunk<'a> {
    Out(&'a [u8]),
    Err(&'a [u8]),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Exit {
    Code(i32),
    /// Ended by a signal, for example `KILL`.
    Signal(String),
}

impl Exit {
    #[must_use]
    pub fn is_success(&self) -> bool {
        *self == Self::Code(0)
    }
}

/// With which rights a script runs.
#[derive(Debug, Clone, Default)]
pub enum Elevation {
    #[default]
    None,
    /// `sudo` that needs no password.
    Sudo,
    SudoPassword(Secret),
}

#[derive(Debug, Clone)]
pub struct Output {
    pub exit: Exit,
    pub out: Vec<u8>,
    pub err: Vec<u8>,
}

/// What the user does in a terminal.
#[derive(Debug, Clone)]
pub enum Input {
    Bytes(Vec<u8>),
    Resize {
        columns: u16,
        rows: u16,
    },
    /// Closes the terminal.
    HangUp,
}

/// Which shell runs a script in a terminal.
#[derive(Debug, Clone, Copy)]
pub enum Shell<'a> {
    /// Only `sh`.
    Plain,
    /// The login and interactive shell, so that tools of version managers are found. Empty
    /// means bash where it exists.
    Login(&'a str),
}

/// A script for [`Connection::run_in_terminal`].
#[derive(Debug)]
pub struct TerminalRun<'a> {
    pub script: &'a Script,
    pub shell: Shell<'a>,
    /// Columns and rows.
    pub size: (u16, u16),
    pub limit: Option<Duration>,
    /// Presses Ctrl-C first.
    pub cancel: &'a CancellationToken,
    pub input: mpsc::UnboundedReceiver<Input>,
    /// While this is full, nothing more is read.
    pub output: mpsc::Sender<Vec<u8>>,
}

/// Content for a program on the server, sent after the script.
pub(crate) struct Data {
    pub content: Box<dyn AsyncRead + Send + Unpin>,
    /// Sent after the content, only when all of it was read.
    pub trailer: &'static [u8],
}

fn broken(error: impl std::fmt::Display) -> Error {
    Error::new(ErrorCode::Disconnected, "The connection was lost.").with_detail(error.to_string())
}

fn cancelled() -> Error {
    Error::new(ErrorCode::Cancelled, "Cancelled.")
}

impl Connection {
    /// Runs a script through `sh -s`. The script travels on standard input, so nothing of it
    /// appears in the list of processes. Output is passed on as it arrives.
    ///
    /// # Errors
    /// `Cancelled`, `Timeout`, `Disconnected` or `SudoRefused`. A script that ends with
    /// another status than 0 is not an error here.
    pub async fn run(
        &self,
        script: &Script,
        elevation: &Elevation,
        limit: Option<Duration>,
        cancel: &CancellationToken,
        on_chunk: impl FnMut(Chunk<'_>) + Send,
    ) -> Result<Exit> {
        self.run_with(script, None, elevation, limit, cancel, on_chunk)
            .await
    }

    /// Like [`Self::run`]. The script finds `data` on its standard input.
    pub(crate) async fn run_with(
        &self,
        script: &Script,
        data: Option<Data>,
        elevation: &Elevation,
        limit: Option<Duration>,
        cancel: &CancellationToken,
        mut on_chunk: impl FnMut(Chunk<'_>) + Send,
    ) -> Result<Exit> {
        let with_data = data.is_some();
        let mark = with_data.then_some(DATA_MARK);
        let elevated;
        let (script, with_password) = match elevation {
            Elevation::None => (script, false),
            Elevation::Sudo => {
                elevated = script.with_sudo(with_data)?;
                (&elevated, false)
            }
            Elevation::SudoPassword(password) => {
                elevated = script.with_sudo_password(password, with_data)?;
                (&elevated, true)
            }
        };
        let deadline = limit.map(|limit| Instant::now() + limit);
        let channel = self.handle.channel_open_session().await.map_err(broken)?;
        channel
            .exec(true, Script::receiver(mark)?.for_command_line())
            .await
            .map_err(broken)?;
        let (mut from_server, to_server) = channel.split();

        let stdin = script.sent(mark);
        // Reading and writing at once: a long script and long output could block each other.
        let send = async {
            to_server.data(&stdin[..]).await?;
            if let Some(mut data) = data {
                let mut buffer = vec![0; 64 * 1024];
                loop {
                    // Without the end of the file the trailer is missing, and the script knows.
                    let Ok(size) = data.content.read(&mut buffer).await else {
                        return to_server.close().await;
                    };
                    if size == 0 {
                        break;
                    }
                    to_server.data(&buffer[..size]).await?;
                }
                to_server.data(data.trailer).await?;
            }
            to_server.eof().await
        };
        let receive = async {
            let mut exit = None;
            while let Some(message) = from_server.wait().await {
                match message {
                    ChannelMsg::Data { data } => on_chunk(Chunk::Out(&data)),
                    ChannelMsg::ExtendedData { data, .. } => on_chunk(Chunk::Err(&data)),
                    ChannelMsg::ExitStatus { exit_status } => {
                        exit = Some(Exit::Code(i32::try_from(exit_status).unwrap_or(-1)));
                    }
                    ChannelMsg::ExitSignal { signal_name, .. } => {
                        exit = Some(Exit::Signal(format!("{signal_name:?}")));
                    }
                    ChannelMsg::Failure => {
                        return Err(broken("the server refused to run a command"));
                    }
                    _ => {}
                }
            }
            exit.ok_or_else(|| broken("no exit status"))
        };
        // A script may end before it has read everything, even while `data` has more to come.
        let work = async {
            tokio::pin!(send, receive);
            tokio::select! {
                exit = &mut receive => exit,
                _ = &mut send => receive.await,
            }
        };
        let result = tokio::select! {
            exit = work => exit,
            () = cancel.cancelled() => Err(cancelled()),
            () = until(deadline) => Err(Error::new(ErrorCode::Timeout, "The server took too long.")),
        };
        if result.is_err() {
            let _ = to_server.close().await;
        }
        match result {
            Ok(Exit::Code(SUDO_REFUSED)) if with_password => Err(Error::new(
                ErrorCode::SudoRefused,
                "sudo did not accept the password.",
            )
            .with_hint("Check the sudo password, and that this user may use sudo.")),
            other => other,
        }
    }

    /// Runs a script and returns everything it printed. For our own short commands.
    ///
    /// # Errors
    /// Those of [`Self::run`], and when the output is unreasonably large.
    pub async fn output(
        &self,
        script: &Script,
        elevation: &Elevation,
        limit: Duration,
        cancel: &CancellationToken,
    ) -> Result<Output> {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let too_much = CancellationToken::new();
        let run = self.run(script, elevation, Some(limit), cancel, |chunk| {
            let (buffer, data) = match chunk {
                Chunk::Out(data) => (&mut out, data),
                Chunk::Err(data) => (&mut err, data),
            };
            if buffer.len() + data.len() > MAX_OUTPUT {
                too_much.cancel();
            } else {
                buffer.extend_from_slice(data);
            }
        });
        let exit = tokio::select! {
            exit = run => exit?,
            () = too_much.cancelled() => {
                return Err(Error::new(ErrorCode::Remote, "The command printed too much."));
            }
        };
        Ok(Output { exit, out, err })
    }

    /// Runs a script in a terminal.
    ///
    /// # Errors
    /// `Cancelled`, `Timeout` or `Disconnected`.
    pub async fn run_in_terminal(&self, run: TerminalRun<'_>) -> Result<Exit> {
        let TerminalRun {
            script,
            shell,
            size,
            limit,
            cancel,
            mut input,
            output,
        } = run;
        let limit = limit.map(|limit| Instant::now() + limit);
        let channel = self.handle.channel_open_session().await.map_err(broken)?;
        channel
            .request_pty(
                false,
                "xterm-256color",
                size.0.into(),
                size.1.into(),
                0,
                0,
                &[],
            )
            .await
            .map_err(broken)?;
        channel
            .exec(true, script.for_terminal(shell)?)
            .await
            .map_err(broken)?;
        let (mut from_server, to_server) = channel.split();

        // Beside reading: a large paste waits for the program, which may wait for its output
        // to be read.
        let write = async {
            while let Some(action) = input.recv().await {
                match action {
                    Input::Bytes(bytes) => to_server.data(&bytes[..]).await?,
                    Input::Resize { columns, rows } => {
                        to_server
                            .window_change(columns.into(), rows.into(), 0, 0)
                            .await?;
                    }
                    Input::HangUp => to_server.close().await?,
                }
            }
            Ok::<_, russh::Error>(())
        };
        let read = async {
            let mut exit = None;
            while let Some(message) = from_server.wait().await {
                match message {
                    ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. } => {
                        // Without a reader the program still runs to its end.
                        let _ = output.send(data.to_vec()).await;
                    }
                    ChannelMsg::ExitStatus { exit_status } => {
                        exit = Some(Exit::Code(i32::try_from(exit_status).unwrap_or(-1)));
                    }
                    ChannelMsg::ExitSignal { signal_name, .. } => {
                        exit = Some(Exit::Signal(format!("{signal_name:?}")));
                    }
                    ChannelMsg::Failure => {
                        return Err(broken("the server refused to run a command"));
                    }
                    _ => {}
                }
            }
            exit.ok_or_else(|| broken("no exit status"))
        };
        tokio::pin!(write, read);

        let mut stopping: Option<(Instant, Error)> = None;
        let mut writing = true;
        loop {
            let grace = stopping.as_ref().map(|(until, _)| *until);
            let stop = tokio::select! {
                result = &mut read => {
                    return match stopping {
                        Some((_, error)) => Err(error),
                        None => result,
                    };
                }
                // When writing fails, the reading side tells why.
                _ = &mut write, if writing => {
                    writing = false;
                    continue;
                }
                () = cancel.cancelled(), if stopping.is_none() => cancelled(),
                () = until(limit), if stopping.is_none() => {
                    Error::new(ErrorCode::Timeout, "The command took too long and was stopped.")
                }
                () = until(grace), if grace.is_some() => {
                    // Closing the terminal hangs up on whatever still runs in it.
                    let _ = to_server.close().await;
                    return Err(stopping.map_or_else(cancelled, |(_, error)| error));
                }
            };
            stopping = Some((Instant::now() + INTERRUPT_GRACE, stop));
            let _ = to_server.data(&b"\x03"[..]).await;
        }
    }
}

/// Waits for a moment, or for ever.
async fn until(moment: Option<Instant>) {
    match moment {
        Some(moment) => sleep_until(moment).await,
        None => std::future::pending().await,
    }
}
