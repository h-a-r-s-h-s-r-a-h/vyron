//! The queue of uploads and downloads.
//!
//! Files stream between disk and server with bounded memory. Every file is written under a
//! temporary name and renamed when it is complete, so that a half-written file never carries
//! the final name.

mod download;
mod upload;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest as _, Sha256};
use tokio::sync::{Semaphore, oneshot};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::core::{Core, Event, Session, json, take};
use crate::error::{Error, ErrorCode, Result};
use crate::files::RemotePath;
use crate::ssh::Script;

/// Transfers that run at the same time; the others wait.
const RUNNING: usize = 3;
const REPORT_EVERY: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Waiting,
    Running,
    Done,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Upload,
    Download,
    Fetch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verified {
    No,
    Yes,
    /// The server has no tool for it, or there is nothing to compare with.
    Unavailable,
}

/// What the interface shows of a transfer.
#[derive(Debug, Clone, Serialize)]
pub struct View {
    pub id: u64,
    pub server: String,
    pub server_name: String,
    pub direction: Direction,
    pub name: String,
    /// The folder or file it goes to.
    pub to: String,
    pub state: State,
    pub bytes: u64,
    /// Unknown for archives and web addresses.
    pub total: Option<u64>,
    pub files: u64,
    pub files_total: u64,
    /// Left out by name, or skipped because of a file that is already there.
    pub skipped: u64,
    /// Bytes per second.
    pub rate: u64,
    pub verified: Verified,
    pub error: Option<Error>,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Side {
    pub size: u64,
    pub modified: i64,
}

/// A file that is already there.
#[derive(Debug, Clone, Serialize)]
pub struct Conflict {
    pub id: u64,
    pub transfer: u64,
    pub path: String,
    pub existing: Side,
    pub incoming: Side,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Choice {
    Replace,
    /// Replace only when the incoming file is newer; skip otherwise.
    Newer,
    Skip,
    KeepBoth,
}

type Answer = (Choice, bool);

pub(crate) struct Transfers {
    items: Mutex<BTreeMap<u64, Arc<Transfer>>>,
    conflicts: Mutex<HashMap<u64, oneshot::Sender<Answer>>>,
    slots: Semaphore,
}

impl Default for Transfers {
    fn default() -> Self {
        Self {
            items: Mutex::default(),
            conflicts: Mutex::default(),
            slots: Semaphore::new(RUNNING),
        }
    }
}

#[derive(Debug, Clone)]
enum Work {
    Upload { files: Vec<PathBuf>, to: RemotePath },
    Download { paths: Vec<RemotePath>, to: PathBuf },
    Fetch { url: String, to: RemotePath },
}

struct Transfer {
    session: Arc<Session>,
    work: Work,
    root: bool,
    verify: bool,
    exclude: Vec<String>,
    /// Makes temporary names unique, and the same again when it is retried.
    tag: String,
    view: Mutex<View>,
    bytes: AtomicU64,
    cancel: Mutex<CancellationToken>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum Request {
    /// `verify` and `exclude` replace the settings for this transfer.
    Upload {
        files: Vec<PathBuf>,
        to: RemotePath,
        #[serde(default)]
        root: bool,
        verify: Option<bool>,
        exclude: Option<Vec<String>>,
    },
    /// One file is saved as it is, anything else as a `.tar.gz` archive.
    Download {
        paths: Vec<RemotePath>,
        to: PathBuf,
        #[serde(default)]
        root: bool,
        verify: Option<bool>,
        exclude: Option<Vec<String>>,
    },
    /// The server itself downloads a web address to the path `to`.
    Fetch {
        url: String,
        to: RemotePath,
        #[serde(default)]
        root: bool,
    },
    Retry {
        id: u64,
    },
}

impl crate::core::Request for Request {
    fn changes(&self) -> bool {
        matches!(self, Self::Upload { .. } | Self::Fetch { .. })
    }

    async fn handle(self, session: &Arc<Session>) -> Result<Value> {
        let settings = session.core.data(|data| data.settings.clone())?;
        let (work, root, verify, exclude) = match self {
            Self::Upload {
                files,
                to,
                root,
                verify,
                exclude,
            } => {
                to.check()?;
                (Work::Upload { files, to }, root, verify, exclude)
            }
            Self::Download {
                paths,
                to,
                root,
                verify,
                exclude,
            } => {
                paths.iter().try_for_each(RemotePath::check)?;
                (Work::Download { paths, to }, root, verify, exclude)
            }
            Self::Fetch { url, to, root } => {
                to.check()?;
                check_url(&url)?;
                (Work::Fetch { url, to }, root, None, None)
            }
            Self::Retry { id } => {
                let transfer = session.core.transfer(id)?;
                if !matches!(transfer.work, Work::Download { .. }) {
                    transfer.session.check_writable()?;
                }
                let state = take(&transfer.view).state;
                if matches!(state, State::Failed | State::Cancelled) {
                    transfer.start();
                }
                return json(id);
            }
        };
        let id = session.core.next_id();
        let transfer = Arc::new(Transfer {
            view: Mutex::new(new_view(id, session, &work)?),
            session: session.clone(),
            work,
            root,
            verify: verify.unwrap_or(settings.verify_transfers),
            exclude: exclude.unwrap_or(settings.transfer_exclude),
            tag: Uuid::new_v4().simple().to_string()[..12].to_owned(),
            bytes: AtomicU64::new(0),
            cancel: Mutex::default(),
        });
        take(&session.core.0.transfers.items).insert(id, transfer.clone());
        transfer.start();
        json(id)
    }
}

/// Only plain web addresses. The server fetches it with the rights of the user, and other
/// kinds of address (`file:`) could read files.
fn check_url(url: &str) -> Result<()> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"));
    match rest {
        Some(rest)
            if !rest.is_empty() && !url.chars().any(|c| c.is_whitespace() || c.is_control()) =>
        {
            Ok(())
        }
        _ => Err(Error::invalid_input(
            "Enter an address that starts with http:// or https://.",
        )),
    }
}

fn new_view(id: u64, session: &Session, work: &Work) -> Result<View> {
    let nothing = || Error::invalid_input("Nothing is selected.");
    let more = |first: String, count: usize| match count {
        1 => first,
        _ => format!("{first} and {} more", count - 1),
    };
    let (direction, name, to) = match work {
        Work::Upload { files, to } => {
            let first = files
                .first()
                .and_then(|file| file.file_name())
                .ok_or_else(nothing)?;
            let name = more(first.to_string_lossy().into_owned(), files.len());
            (Direction::Upload, name, to.to_text())
        }
        Work::Download { paths, to } => {
            let first = paths.first().ok_or_else(nothing)?;
            let first = RemotePath::from_bytes(first.name()).to_text();
            (
                Direction::Download,
                more(first, paths.len()),
                to.to_string_lossy().into_owned(),
            )
        }
        Work::Fetch { url, to } => (Direction::Fetch, url.clone(), to.to_text()),
    };
    let server = session.server();
    Ok(View {
        id,
        server: server.id,
        server_name: server.name,
        direction,
        name,
        to,
        state: State::Waiting,
        bytes: 0,
        total: None,
        files: 0,
        files_total: 0,
        skipped: 0,
        rate: 0,
        verified: Verified::No,
        error: None,
    })
}

/// `*` and `?` as in file names.
fn matches_pattern(pattern: &[u8], name: &[u8]) -> bool {
    match (pattern.split_first(), name.split_first()) {
        (None, None) => true,
        (Some((b'*', rest)), _) => {
            matches_pattern(rest, name)
                || name
                    .split_first()
                    .is_some_and(|(_, tail)| matches_pattern(pattern, tail))
        }
        (Some((b'?', rest)), Some((_, tail))) => matches_pattern(rest, tail),
        (Some((a, rest)), Some((b, tail))) if a == b => matches_pattern(rest, tail),
        _ => false,
    }
}

fn local_error(error: impl std::fmt::Display) -> Error {
    Error::new(
        ErrorCode::LocalIo,
        "A file on this computer could not be read or written.",
    )
    .with_detail(error.to_string())
}

fn remote_error(error: impl std::fmt::Display) -> Error {
    Error::new(
        ErrorCode::Remote,
        "The server could not read or write the file.",
    )
    .with_hint("Its disk may be full, or the connection was lost.")
    .with_detail(error.to_string())
}

fn cancelled() -> Error {
    Error::new(ErrorCode::Cancelled, "Cancelled.")
}

fn hex(hash: Sha256) -> String {
    use std::fmt::Write as _;
    hash.finalize()
        .iter()
        .fold(String::new(), |mut text, byte| {
            let _ = write!(text, "{byte:02x}");
            text
        })
}

impl Transfer {
    /// Queues it, from the beginning.
    fn start(self: &Arc<Self>) {
        let cancel = CancellationToken::new();
        *take(&self.cancel) = cancel.clone();
        self.bytes.store(0, Ordering::Relaxed);
        self.change(|view| {
            *view = View {
                state: State::Waiting,
                bytes: 0,
                total: None,
                files: 0,
                files_total: 0,
                skipped: 0,
                rate: 0,
                verified: Verified::No,
                error: None,
                ..view.clone()
            };
        });
        let transfer = self.clone();
        tokio::spawn(async move {
            let result = tokio::select! {
                slot = transfer.session.core.0.transfers.slots.acquire() => {
                    transfer.change(|view| view.state = State::Running);
                    let result = transfer.run_and_report(&cancel).await;
                    drop(slot);
                    result
                }
                () = cancel.cancelled() => Err(cancelled()),
            };
            let bytes = transfer.bytes.load(Ordering::Relaxed);
            transfer.change(|view| {
                view.bytes = bytes;
                view.rate = 0;
                (view.state, view.error) = match result {
                    Ok(()) => (State::Done, None),
                    Err(error) if error.code == ErrorCode::Cancelled => (State::Cancelled, None),
                    Err(error) => (State::Failed, Some(error)),
                };
            });
        });
    }

    fn change(&self, change: impl FnOnce(&mut View)) {
        let view = {
            let mut view = take(&self.view);
            change(&mut view);
            view.clone()
        };
        self.session.core.emit(Event::Transfer { transfer: view });
    }

    async fn run_and_report(&self, cancel: &CancellationToken) -> Result<()> {
        let work = self.run(cancel);
        tokio::pin!(work);
        let mut tick = tokio::time::interval(REPORT_EVERY);
        let mut last = 0;
        loop {
            tokio::select! {
                result = &mut work => return result,
                _ = tick.tick() => {
                    let bytes = self.bytes.load(Ordering::Relaxed);
                    let now = bytes.saturating_sub(last) * 4;
                    last = bytes;
                    self.change(|view| {
                        view.bytes = bytes;
                        // Smoothed, or the number could not be read.
                        view.rate = if view.rate == 0 { now } else { (view.rate * 7 + now) / 8 };
                    });
                }
            }
        }
    }

    async fn run(&self, cancel: &CancellationToken) -> Result<()> {
        match &self.work {
            Work::Upload { files, to } => self.upload(files, to, cancel).await,
            Work::Download { paths, to } => self.download(paths, to, cancel).await,
            Work::Fetch { url, to } => self.fetch(url, to, cancel).await,
        }
    }

    /// Asks the user what to do with a file that is already there.
    async fn ask(
        &self,
        path: &RemotePath,
        existing: Side,
        incoming: Side,
        cancel: &CancellationToken,
    ) -> Result<Answer> {
        let core = &self.session.core;
        let id = core.next_id();
        let (send, receive) = oneshot::channel();
        take(&core.0.transfers.conflicts).insert(id, send);
        let conflict = Conflict {
            id,
            transfer: take(&self.view).id,
            path: path.to_text(),
            existing,
            incoming,
        };
        core.emit(Event::Conflict { conflict });
        let answer = tokio::select! {
            answer = receive => answer.map_err(|_| cancelled()),
            () = cancel.cancelled() => Err(cancelled()),
        };
        take(&core.0.transfers.conflicts).remove(&id);
        core.emit(Event::ConflictClosed { id });
        answer
    }

    /// Compares a file on the server with what was sent or received.
    async fn verify(
        &self,
        path: &RemotePath,
        expected: &str,
        cancel: &CancellationToken,
    ) -> Result<()> {
        let script = Script::default().set("p", path)?.text(
            r#"if command -v sha256sum >/dev/null 2>&1; then sha256sum < "$p"
elif command -v openssl >/dev/null 2>&1; then openssl dgst -r -sha256 < "$p"
else echo none; fi"#,
        );
        let found = self
            .session
            .job("Verify a transfer", script)
            .root(self.root)
            .limit(3600)
            .cancel(cancel)
            .text()
            .await?;
        let found = found.split_whitespace().next().unwrap_or("none");
        let verified = match found {
            "none" => Verified::Unavailable,
            same if same == expected => Verified::Yes,
            _ => {
                return Err(Error::new(
                    ErrorCode::Remote,
                    "The checksums differ, so the file was discarded.",
                )
                .with_hint("Try again. If it happens again, check the disk of the server."));
            }
        };
        take(&self.view).verified = verified;
        Ok(())
    }

    async fn fetch(&self, url: &str, to: &RemotePath, cancel: &CancellationToken) -> Result<()> {
        let temporary = to
            .parent()
            .join(format!(".vyron-part-{}", self.tag).as_bytes());
        let script = Script::default()
            .set("u", url)?
            .set("p", to)?
            .set("t", &temporary)?
            .text(
                r#"if [ -e "$p" ] || [ -L "$p" ]; then printf %s "${p##*/}"; exit 92; fi
trap 'kill "$pid" 2>/dev/null; rm -f -- "$t"' EXIT
trap 'exit 1' HUP INT TERM PIPE
if command -v curl >/dev/null 2>&1; then curl -fsSL --proto '=http,https' -o "$t" "$u" &
elif command -v wget >/dev/null 2>&1; then wget -q -O "$t" "$u" &
else printf 'curl or wget'; exit 96; fi
pid=$!
while kill -0 "$pid" 2>/dev/null; do
  printf '%s\n' "$(stat -c %s -- "$t" 2>/dev/null || echo 0)" || exit 1
  sleep 1
done
wait "$pid" || exit 1
stat -c %s -- "$t"
mv -- "$t" "$p""#,
            );
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let exit = self
            .session
            .job("Fetch a web address", script)
            .root(self.root)
            .no_limit()
            .cancel(cancel)
            .stream(|chunk| match chunk {
                crate::ssh::Chunk::Out(data) => {
                    out = data.to_vec();
                    let text = String::from_utf8_lossy(data);
                    let size = text.lines().last().and_then(|line| line.parse().ok());
                    if let Some(size) = size {
                        self.bytes.store(size, Ordering::Relaxed);
                    }
                }
                crate::ssh::Chunk::Err(data) => {
                    err.extend_from_slice(&data[..data.len().min(4096)])
                }
            })
            .await?;
        crate::files::check(
            "Fetching the address",
            crate::ssh::Output { exit, out, err },
        )
        .map(|_| ())
    }
}

impl Core {
    fn transfer(&self, id: u64) -> Result<Arc<Transfer>> {
        take(&self.0.transfers.items)
            .get(&id)
            .cloned()
            .ok_or_else(|| Error::new(ErrorCode::NotFound, "This transfer no longer exists."))
    }

    pub(crate) fn transfers(&self) -> Vec<View> {
        take(&self.0.transfers.items)
            .values()
            .map(|transfer| take(&transfer.view).clone())
            .collect()
    }

    pub(crate) fn cancel_transfer(&self, id: u64) -> Result<()> {
        take(&self.transfer(id)?.cancel).cancel();
        Ok(())
    }

    /// Forgets the transfers that are over.
    pub(crate) fn clear_transfers(&self) {
        take(&self.0.transfers.items).retain(|_, transfer| {
            matches!(take(&transfer.view).state, State::Waiting | State::Running)
        });
    }

    pub(crate) fn resolve_conflict(&self, id: u64, choice: Choice, all: bool) {
        // Bound first: the lock must not be held while the other side wakes up.
        let sender = take(&self.0.transfers.conflicts).remove(&id);
        if let Some(sender) = sender {
            let _ = sender.send((choice, all));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns() {
        for (pattern, name) in [
            ("*.log", "a.log"),
            ("node_modules", "node_modules"),
            ("a?c*", "abcd"),
            ("*", ""),
        ] {
            assert!(
                matches_pattern(pattern.as_bytes(), name.as_bytes()),
                "{pattern}"
            );
        }
        for (pattern, name) in [("*.log", "a.logs"), ("vendor", "vendors"), ("?", "")] {
            assert!(
                !matches_pattern(pattern.as_bytes(), name.as_bytes()),
                "{pattern}"
            );
        }
    }

    #[test]
    fn only_web_addresses_are_fetched() {
        check_url("https://example.com/a?b=$(id)").unwrap();
        for bad in [
            "file:///etc/shadow",
            "https://",
            "-o /etc/x",
            "http://a b",
            "http://a\nb",
        ] {
            assert!(check_url(bad).is_err(), "{bad}");
        }
    }
}
