//! Copying files from one server to another, through this computer: neither server gets a login
//! for the other one. Only what is new or different travels.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::io::AsyncWriteExt as _;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::core::{Session, failure, json};
use crate::error::{Error, Result};
use crate::files::{RemotePath, trash};
use crate::metrics::sections;
use crate::ssh::{Chunk, Data, Exit, Output, Script};

/// What the source sends for one permission; the same number as in `send.sh`.
const BLOCK: usize = 64 * 65536;
/// Blocks on the way at the same time.
const AHEAD: usize = 2;
/// Names shown of each kind of change.
const MAX_SHOWN: usize = 200;

/// Copies `names` from a folder of this server into a folder of another one.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Open {
    folder: RemotePath,
    names: Vec<RemotePath>,
    #[serde(default)]
    root: bool,
    /// The other server.
    to_server: String,
    to: RemotePath,
    #[serde(default)]
    to_root: bool,
    /// Moves to the trash there what is not here.
    #[serde(default)]
    delete: bool,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum Request {
    /// What copying would change.
    Compare(Open),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Entry {
    mode: u32,
    size: u64,
    time: i64,
}

impl Entry {
    const fn kind(self) -> u32 {
        self.mode & 0o170_000
    }

    const fn is_folder(self) -> bool {
        self.kind() == 0o040_000
    }

    /// The times of links are not kept everywhere, so only their length is compared.
    fn same(self, other: Self) -> bool {
        self.kind() == other.kind()
            && (self.is_folder()
                || self.size == other.size && (self.kind() == 0o120_000 || self.time == other.time))
    }
}

type List = BTreeMap<String, Entry>;

#[derive(Debug, Default)]
struct Plan {
    new: Vec<String>,
    changed: Vec<String>,
    /// Only on the other server; without what lies in a folder of this list.
    extra: Vec<String>,
    same: usize,
    bytes: u64,
    /// Names with a line break, which are left out.
    odd: u32,
}

#[derive(Debug, Serialize)]
struct Shown<'a> {
    count: usize,
    names: &'a [String],
}

fn shown(names: &[String]) -> Shown<'_> {
    Shown {
        count: names.len(),
        names: &names[..names.len().min(MAX_SHOWN)],
    }
}

fn parse(text: &str) -> (List, u32) {
    let found = sections(text);
    let list = found
        .get("entries")
        .into_iter()
        .flatten()
        .filter_map(|line| {
            let mut words = line.splitn(4, '|');
            let entry = Entry {
                mode: u32::from_str_radix(words.next()?, 16).ok()?,
                size: words.next()?.parse().ok()?,
                time: words.next()?.parse().ok()?,
            };
            Some((words.next()?.to_owned(), entry))
        })
        .collect();
    let odd = found
        .get("odd")
        .and_then(|lines| lines.first()?.parse().ok())
        .unwrap_or(0);
    (list, odd)
}

fn plan(from: &List, to: &List) -> Plan {
    let mut plan = Plan::default();
    for (path, entry) in from {
        match to.get(path) {
            Some(there) if entry.same(*there) => {
                plan.same += usize::from(!entry.is_folder());
                continue;
            }
            Some(_) => plan.changed.push(path.clone()),
            None => plan.new.push(path.clone()),
        }
        if !entry.is_folder() {
            plan.bytes += entry.size;
        }
    }
    for path in to.keys().filter(|path| !from.contains_key(*path)) {
        let inside = plan
            .extra
            .last()
            .is_some_and(|last| path.starts_with(&format!("{last}/")));
        if !inside {
            plan.extra.push(path.clone());
        }
    }
    plan
}

impl Open {
    fn check(&self) -> Result<()> {
        self.folder.check()?;
        self.to.check()?;
        let fine = |name: &RemotePath| {
            let bytes = name.bytes();
            !bytes.is_empty()
                && !bytes.contains(&b'/')
                && !bytes.contains(&b'\n')
                && bytes != b"."
                && bytes != b".."
        };
        if self.names.is_empty() || !self.names.iter().all(fine) {
            return Err(Error::invalid_input("Choose files or folders to copy."));
        }
        Ok(())
    }

    async fn list(
        &self,
        session: &Session,
        folder: &RemotePath,
        root: bool,
    ) -> Result<(List, u32)> {
        let script = Script::default()
            .set("folder", folder)?
            .list(&self.names)?
            .text(include_str!("list.sh"));
        let bytes = session
            .job("Compare files", script)
            .root(root)
            .limit(900)
            .bytes()
            .await?;
        // Other names could not be told apart after this, so they would be copied wrongly.
        let text = String::from_utf8(bytes).map_err(|_| {
            Error::invalid_input(
                "A name here is not valid text, so VYRON cannot copy it to another server.",
            )
        })?;
        Ok(parse(&text))
    }

    async fn compare(&self, session: &Session, other: &Session) -> Result<Plan> {
        self.check()?;
        let there = async {
            let made = other
                .job(
                    "Look for a folder",
                    Script::new("[ -d ").arg(&self.to)?.text(" ]"),
                )
                .root(self.to_root)
                .output()
                .await?;
            if made.exit.is_success() {
                self.list(other, &self.to, self.to_root).await
            } else {
                Ok((List::new(), 0))
            }
        };
        let (here, there) = tokio::join!(self.list(session, &self.folder, self.root), there);
        let ((here, odd), (there, _)) = (here?, there?);
        // A file in the place of a folder, or the other way round, is for the user to solve.
        if let Some((path, _)) = here.iter().find(|(path, entry)| {
            there
                .get(*path)
                .is_some_and(|other| other.is_folder() != entry.is_folder())
        }) {
            return Err(Error::invalid_input(format!(
                "“{}” is a folder on one server and a file on the other.",
                path.trim_start_matches("./")
            ))
            .with_hint("Rename one of them first. Nothing was changed."));
        }
        let mut plan = plan(&here, &there);
        plan.odd = odd;
        Ok(plan)
    }

    /// Starts copying. The other server is asked for its rights at once.
    pub(crate) fn run(
        self,
        session: Arc<Session>,
        cancel: CancellationToken,
        output: mpsc::Sender<Vec<u8>>,
    ) -> Result<impl Future<Output = Result<Exit>> + Send + 'static> {
        self.check()?;
        let other = session.core.session(&self.to_server)?;
        other.check_writable()?;
        Ok(async move {
            let say = async |text: String| {
                let _ = output.send(text.into_bytes()).await;
            };
            let same_server = session.id() == other.id();
            if same_server && self.folder == self.to {
                return Err(Error::invalid_input("Both folders are the same."));
            }
            say("Comparing …\n".to_owned()).await;
            let plan = tokio::select! {
                plan = self.compare(&session, &other) => plan?,
                () = cancel.cancelled() => return Ok(Exit::Code(130)),
            };
            let names: Vec<&str> = plan
                .new
                .iter()
                .chain(&plan.changed)
                .map(String::as_str)
                .collect();
            say(format!(
                "{} new, {} changed, {} the same.\n",
                plan.new.len(),
                plan.changed.len(),
                plan.same
            ))
            .await;
            if !names.is_empty() {
                self.copy(
                    &session,
                    &other,
                    &names.join("\n"),
                    plan.bytes,
                    &cancel,
                    &output,
                )
                .await?;
            }
            if self.delete && !plan.extra.is_empty() {
                let paths: Vec<RemotePath> = plan
                    .extra
                    .iter()
                    .map(|path| self.to.join(path.trim_start_matches("./").as_bytes()))
                    .collect();
                trash(&other, &paths, self.to_root).await?;
                say(format!("{} moved to the trash there.\n", paths.len())).await;
            }
            say("Done.\n".to_owned()).await;
            Ok(Exit::Code(0))
        })
    }

    async fn copy(
        &self,
        session: &Session,
        other: &Session,
        list: &str,
        bytes: u64,
        cancel: &CancellationToken,
        output: &mpsc::Sender<Vec<u8>>,
    ) -> Result<()> {
        let send = Script::default()
            .set("folder", &self.folder)?
            .set("list", list)?
            .text(include_str!("send.sh"));
        // `-o`: the files belong to whoever unpacks them. Ids differ between servers.
        let receive = Script::new("mkdir -p -- ")
            .arg(&self.to)?
            .text(" && cd -- ")
            .arg(&self.to)?
            .text(" && exec tar -x -o -f -");

        let (blocks, mut arrived) = mpsc::unbounded_channel::<Vec<u8>>();
        let (mut permits, permits_end) = tokio::io::duplex(1024);
        let (mut archive, archive_end) = tokio::io::duplex(256 * 1024);
        let stop = cancel.child_token();

        let pump = async {
            let (mut size, mut since, mut last) = (0_u64, 0, Instant::now());
            let _ = permits.write_all(&[b'\n'; AHEAD]).await;
            while let Some(block) = arrived.recv().await {
                if archive.write_all(&block).await.is_err() {
                    break;
                }
                size += block.len() as u64;
                since += block.len();
                while since >= BLOCK {
                    since -= BLOCK;
                    let _ = permits.write_all(b"\n").await;
                }
                if last.elapsed().as_millis() >= 500 {
                    last = Instant::now();
                    let text = format!("\r{} of {} MB", size / 1_000_000, bytes / 1_000_000);
                    let _ = output.try_send(text.into_bytes());
                }
            }
            // Without the end of the archive nobody could take half of it for the whole.
            drop((archive, permits));
            size
        };
        let mut said = Vec::new();
        let sender = async {
            let blocks = blocks;
            session
                .job("Send files to another server", send)
                .root(self.root)
                .no_limit()
                .cancel(&stop)
                .data(Data {
                    content: Box::new(permits_end),
                    trailer: b"",
                })
                .stream(|chunk| match chunk {
                    Chunk::Out(data) => {
                        let _ = blocks.send(data.to_vec());
                    }
                    Chunk::Err(data) => said.extend_from_slice(data),
                })
                .await
        };
        let receiver = async {
            let result = other
                .job("Receive files of another server", receive)
                .root(self.to_root)
                .no_limit()
                .cancel(&stop)
                .data(Data {
                    content: Box::new(archive_end),
                    trailer: b"",
                })
                .output()
                .await;
            // A receiver that gave up reads nothing more, and the sender would wait for ever.
            if !matches!(&result, Ok(output) if output.exit.is_success()) {
                stop.cancel();
            }
            result
        };
        let (_, sent, received) = tokio::join!(pump, sender, receiver);
        if cancel.is_cancelled() {
            return sent.map(|_| ());
        }
        // What the receiver says explains more than the sender that was stopped.
        let received = received?;
        if !received.exit.is_success() && !matches!(&sent, Ok(exit) if !exit.is_success()) {
            return Err(failure("Receiving files", &received));
        }
        let exit = sent?;
        if !exit.is_success() || !said.is_empty() {
            return Err(failure(
                "Sending files",
                &Output {
                    exit,
                    out: Vec::new(),
                    err: said,
                },
            ));
        }
        let _ = output
            .send(format!("\r{} MB copied.      \n", bytes.div_ceil(1_000_000)).into_bytes())
            .await;
        Ok(())
    }
}

impl crate::core::Request for Request {
    fn changes(&self) -> bool {
        false
    }

    async fn handle(self, session: &Arc<Session>) -> Result<Value> {
        let Self::Compare(open) = self;
        let other = session.core.session(&open.to_server)?;
        let plan = open.compare(session, &other).await?;
        json(serde_json::json!({
            "new": shown(&plan.new),
            "changed": shown(&plan.changed),
            "extra": shown(&plan.extra),
            "same": plan.same,
            "bytes": plan.bytes,
            "odd": plan.odd,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_differs() {
        let (from, odd) = parse(
            "==> entries <==\n41ed|4096|5|./a\n81a4|10|5|./a/same\n81a4|10|6|./a/newer\n81a4|3|1|./a/x|y\na1ff|4|9|./a/link\n==> odd <==\n1\n",
        );
        let (to, _) = parse(
            "==> entries <==\n41ed|4096|9|./a\n81a4|10|5|./a/same\n81a4|10|5|./a/newer\na1ff|4|1|./a/link\n41ed|1|1|./a/old\n81a4|1|1|./a/old/in\n81a4|1|1|./a/older\n",
        );
        let plan = plan(&from, &to);
        assert_eq!(plan.new, ["./a/x|y"]);
        assert_eq!(plan.changed, ["./a/newer"]);
        assert_eq!(plan.extra, ["./a/old", "./a/older"]);
        assert_eq!((plan.same, plan.bytes, odd), (2, 13, 1));
    }
}
