//! From this computer to the server.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::UNIX_EPOCH;

use futures_util::{StreamExt as _, stream};
use russh_sftp::client::SftpSession;
use russh_sftp::protocol::{FileAttributes, OpenFlags};
use sha2::{Digest as _, Sha256};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio_util::sync::CancellationToken;

use super::{Choice, Side, Transfer, cancelled, hex, local_error, remote_error};
use crate::error::{Error, ErrorCode, Result};
use crate::files::{Kind, RemotePath, kind_of, sftp_error};
use crate::ssh::Script;

/// Files of one transfer that are sent at the same time.
const FILES_AT_ONCE: usize = 16;
/// With checksums each file also needs a command, and servers limit those.
const VERIFIED_AT_ONCE: usize = 4;
const BUFFER: usize = 256 * 1024;

#[derive(Debug)]
enum What {
    Folder,
    File {
        size: u64,
        modified: i64,
        mode: Option<u32>,
    },
    Link {
        target: RemotePath,
    },
}

/// Something to send. Folders come before what is in them.
#[derive(Debug)]
struct Node {
    local: PathBuf,
    remote: RemotePath,
    what: What,
}

/// A file on the server that will be replaced.
#[derive(Debug, Clone)]
struct Existing {
    mode: u32,
    uid: u32,
    gid: u32,
}

struct Job {
    local: PathBuf,
    remote: RemotePath,
    modified: i64,
    mode: u32,
    replaces: Option<Existing>,
}

fn name_bytes(path: &Path) -> Result<Vec<u8>> {
    let name = path
        .file_name()
        .ok_or_else(|| Error::invalid_input("This cannot be uploaded."))?;
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt as _;
        Ok(name.as_bytes().to_vec())
    }
    #[cfg(not(unix))]
    Ok(name.to_string_lossy().into_owned().into_bytes())
}

fn file_mode(metadata: &std::fs::Metadata) -> Option<u32> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        Some(metadata.permissions().mode() & 0o777)
    }
    #[cfg(not(unix))]
    {
        let _ = metadata;
        None
    }
}

fn describe(metadata: &std::fs::Metadata) -> What {
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .and_then(|time| i64::try_from(time.as_secs()).ok())
        .unwrap_or(0);
    What::File {
        size: metadata.len(),
        modified,
        mode: file_mode(metadata),
    }
}

/// Lists everything below the chosen files. Returns also how many were left out.
fn walk(
    chosen: &[PathBuf],
    to: &RemotePath,
    excluded: impl Fn(&[u8]) -> bool,
) -> Result<(Vec<Node>, u64)> {
    let mut nodes = Vec::new();
    let mut skipped = 0;
    let mut open: Vec<(PathBuf, RemotePath)> = Vec::new();
    // What was chosen itself is always sent, and followed when it is a link.
    for local in chosen {
        let metadata = std::fs::metadata(local).map_err(local_error)?;
        let remote = to.join(&name_bytes(local)?);
        if metadata.is_dir() {
            open.push((local.clone(), remote));
        } else {
            nodes.push(Node {
                local: local.clone(),
                remote,
                what: describe(&metadata),
            });
        }
    }
    while let Some((folder, remote)) = open.pop() {
        nodes.push(Node {
            local: folder.clone(),
            remote: remote.clone(),
            what: What::Folder,
        });
        for entry in std::fs::read_dir(&folder).map_err(local_error)? {
            let entry = entry.map_err(local_error)?;
            let local = entry.path();
            let name = name_bytes(&local)?;
            if excluded(&name) {
                skipped += 1;
                continue;
            }
            let kind = entry.file_type().map_err(local_error)?;
            let target = remote.join(&name);
            if kind.is_dir() {
                open.push((local, target));
            } else if kind.is_symlink() {
                let link = std::fs::read_link(&local).map_err(local_error)?;
                nodes.push(Node {
                    local,
                    remote: target,
                    what: What::Link {
                        target: RemotePath::from_text(&link.to_string_lossy()),
                    },
                });
            } else if kind.is_file() {
                let metadata = entry.metadata().map_err(local_error)?;
                nodes.push(Node {
                    local,
                    remote: target,
                    what: describe(&metadata),
                });
            } else {
                // Sockets and devices have no content to send.
                skipped += 1;
            }
        }
    }
    Ok((nodes, skipped))
}

type Listing = HashMap<Vec<u8>, FileAttributes>;

async fn listing(sftp: &SftpSession, folder: &RemotePath) -> Result<Listing> {
    let entries = sftp.read_dir(folder).await.map_err(sftp_error)?;
    Ok(entries
        .map(|entry| (entry.file_name().into_bytes(), entry.metadata()))
        .collect())
}

/// `photo.jpg` becomes `photo (2).jpg`.
fn free_name(name: &[u8], taken: &Listing) -> Vec<u8> {
    let dot = name
        .iter()
        .rposition(|byte| *byte == b'.')
        .filter(|at| *at > 0);
    let (stem, extension) = name.split_at(dot.unwrap_or(name.len()));
    (2..)
        .map(|number: u32| [stem, format!(" ({number})").as_bytes(), extension].concat())
        .find(|name| !taken.contains_key(name))
        .unwrap_or_else(|| name.to_vec())
}

impl Transfer {
    pub(super) async fn upload(
        &self,
        files: &[PathBuf],
        to: &RemotePath,
        cancel: &CancellationToken,
    ) -> Result<()> {
        let sftp = self.session.sftp(self.root).await?;
        let (nodes, skipped) = {
            let (files, to, exclude) = (files.to_vec(), to.clone(), self.exclude.clone());
            let excluded = move |name: &[u8]| {
                exclude
                    .iter()
                    .any(|pattern| super::matches_pattern(pattern.as_bytes(), name))
            };
            tokio::task::spawn_blocking(move || walk(&files, &to, excluded))
                .await
                .map_err(local_error)??
        };
        let (mut total, mut count) = (0, 0);
        for node in &nodes {
            if let What::File { size, .. } = node.what {
                (total, count) = (total + size, count + 1);
            }
        }
        self.change(|view| {
            view.total = Some(total);
            view.files_total = count;
            view.skipped = skipped;
        });
        let jobs = tokio::select! {
            jobs = self.prepare(&sftp, nodes, to, cancel) => jobs?,
            () = cancel.cancelled() => return Err(cancelled()),
        };

        // Stops the other files after a failure, and still lets them clean up.
        let stop = cancel.child_token();
        let at_once = if self.verify {
            VERIFIED_AT_ONCE
        } else {
            FILES_AT_ONCE
        };
        let mut running = stream::iter(jobs.into_iter().enumerate())
            .map(|(number, job)| {
                let (sftp, stop) = (&sftp, &stop);
                async move { self.send(sftp, &job, number, stop).await }
            })
            .buffer_unordered(at_once);
        let mut result = Ok(());
        while let Some(sent) = running.next().await {
            match sent {
                Ok(()) => super::take(&self.view).files += 1,
                Err(error) if result.is_ok() => {
                    stop.cancel();
                    result = Err(error);
                }
                Err(_) => {}
            }
        }
        result
    }

    /// Creates the folders and links, and settles what happens to files that are there already.
    async fn prepare(
        &self,
        sftp: &SftpSession,
        nodes: Vec<Node>,
        to: &RemotePath,
        cancel: &CancellationToken,
    ) -> Result<Vec<Job>> {
        let mut known: HashMap<RemotePath, Listing> = HashMap::new();
        known.insert(to.clone(), listing(sftp, to).await?);
        let mut jobs = Vec::new();
        let mut for_all: Option<Choice> = None;
        let in_the_way = |path: &RemotePath| {
            Error::new(
                ErrorCode::Exists,
                format!("“{}” is in the way.", path.to_text()),
            )
            .with_hint("A folder and a file cannot have the same name.")
        };
        for node in nodes {
            let (folder, name) = (node.remote.parent(), node.remote.name().to_vec());
            let mut found = known
                .get(&folder)
                .and_then(|names| names.get(&name))
                .cloned();
            let mut remote = node.remote.clone();
            // A link is replaced at its target, or the link would be lost.
            if let Some(attributes) = &found
                && attributes.file_type().is_symlink()
                && !matches!(node.what, What::Link { .. })
            {
                let target = sftp.canonicalize(&remote).await;
                let behind = sftp.metadata(&remote).await;
                if let (Ok(target), Ok(behind)) = (target, behind) {
                    remote = RemotePath::from_bytes(target.as_bytes());
                    found = Some(behind);
                }
            }
            let kind = found
                .as_ref()
                .map(|found| kind_of(found.permissions.unwrap_or(0)));
            match node.what {
                What::Folder => match kind {
                    Some(Kind::Folder) => {
                        let names = listing(sftp, &node.remote).await?;
                        known.insert(node.remote, names);
                    }
                    Some(_) => return Err(in_the_way(&node.remote)),
                    None => {
                        sftp.create_dir(&node.remote).await.map_err(sftp_error)?;
                        known.insert(node.remote, Listing::new());
                    }
                },
                What::Link { target } => {
                    if found.is_some() {
                        super::take(&self.view).skipped += 1;
                    } else {
                        // OpenSSH expects the two the other way round than the protocol says.
                        sftp.symlink(&target, &node.remote)
                            .await
                            .map_err(sftp_error)?;
                    }
                }
                What::File {
                    size,
                    modified,
                    mode,
                } => {
                    let skip = || {
                        let mut view = super::take(&self.view);
                        view.skipped += 1;
                        view.files_total -= 1;
                        view.total = view.total.map(|total| total - size);
                    };
                    let mut replaces = None;
                    if let Some(found) = found {
                        if kind == Some(Kind::Folder) {
                            return Err(in_the_way(&node.remote));
                        }
                        let existing = Side {
                            size: found.size.unwrap_or(0),
                            modified: found.mtime.unwrap_or(0).into(),
                        };
                        let incoming = Side { size, modified };
                        let choice = if let Some(choice) = for_all {
                            choice
                        } else {
                            let (choice, all) =
                                self.ask(&node.remote, existing, incoming, cancel).await?;
                            for_all = all.then_some(choice);
                            choice
                        };
                        match choice {
                            Choice::Skip => {
                                skip();
                                continue;
                            }
                            Choice::Newer if modified <= existing.modified => {
                                skip();
                                continue;
                            }
                            Choice::KeepBoth => {
                                let names = known.entry(folder.clone()).or_default();
                                let name = free_name(&name, names);
                                names.insert(name.clone(), FileAttributes::empty());
                                remote = folder.join(&name);
                            }
                            Choice::Replace | Choice::Newer => {
                                replaces = Some(Existing {
                                    mode: found.permissions.unwrap_or(0o644) & 0o7777,
                                    uid: found.uid.unwrap_or(0),
                                    gid: found.gid.unwrap_or(0),
                                });
                            }
                        }
                    }
                    jobs.push(Job {
                        local: node.local,
                        remote,
                        modified,
                        mode: mode.unwrap_or(0o644),
                        replaces,
                    });
                }
            }
        }
        Ok(jobs)
    }

    async fn send(
        &self,
        sftp: &SftpSession,
        job: &Job,
        number: usize,
        cancel: &CancellationToken,
    ) -> Result<()> {
        let temporary = job
            .remote
            .parent()
            .join(format!(".vyron-part-{}-{number}", self.tag).as_bytes());
        let result = tokio::select! {
            result = self.send_as(sftp, job, &temporary, cancel) => result,
            () = cancel.cancelled() => Err(cancelled()),
        };
        if result.is_err() {
            let _ = sftp.remove_file(&temporary).await;
        }
        result
    }

    async fn send_as(
        &self,
        sftp: &SftpSession,
        job: &Job,
        temporary: &RemotePath,
        cancel: &CancellationToken,
    ) -> Result<()> {
        let mut local = tokio::fs::File::open(&job.local)
            .await
            .map_err(local_error)?;
        let flags = OpenFlags::CREATE | OpenFlags::TRUNCATE | OpenFlags::WRITE;
        // Private until it is complete.
        let mut private = FileAttributes::empty();
        private.permissions = Some(0o600);
        let mut remote = sftp
            .open_with_flags_and_attributes(temporary, flags, private)
            .await
            .map_err(sftp_error)?;
        let mut hash = self.verify.then(Sha256::new);
        let mut buffer = vec![0; BUFFER];
        loop {
            let length = local.read(&mut buffer).await.map_err(local_error)?;
            if length == 0 {
                break;
            }
            if let Some(hash) = &mut hash {
                hash.update(&buffer[..length]);
            }
            remote
                .write_all(&buffer[..length])
                .await
                .map_err(remote_error)?;
            self.bytes.fetch_add(length as u64, Ordering::Relaxed);
        }
        let own = remote.metadata().await.map_err(sftp_error)?;
        remote.close().await.map_err(remote_error)?;
        if let Some(hash) = hash {
            self.verify(temporary, &hex(hash), cancel).await?;
        }

        let mut attributes = FileAttributes::empty();
        attributes.permissions = Some(job.replaces.as_ref().map_or(job.mode, |old| old.mode));
        attributes.mtime = u32::try_from(job.modified).ok();
        attributes.atime = attributes.mtime;
        if let Some(old) = &job.replaces
            && (own.uid, own.gid) != (Some(old.uid), Some(old.gid))
        {
            let mut owner = FileAttributes::empty();
            (owner.uid, owner.gid) = (Some(old.uid), Some(old.gid));
            if sftp.set_metadata(temporary, owner).await.is_err() {
                // Only root may give files away. Writing into the old file keeps its owner.
                let script = Script::default()
                    .set("t", temporary)?
                    .set("p", &job.remote)?
                    .text(r#"cat -- "$t" > "$p" && rm -f -- "$t""#);
                return self
                    .session
                    .job("Replace a file", script)
                    .root(self.root)
                    .limit(3600)
                    .done()
                    .await;
            }
        }
        sftp.set_metadata(temporary, attributes)
            .await
            .map_err(sftp_error)?;
        // Replaces in one step where the server can; everybody else has to delete first.
        if !sftp
            .posix_rename(temporary, &job.remote)
            .await
            .map_err(sftp_error)?
        {
            if job.replaces.is_some() {
                sftp.remove_file(&job.remote).await.map_err(sftp_error)?;
            }
            sftp.rename(temporary, &job.remote)
                .await
                .map_err(sftp_error)?;
        }
        Ok(())
    }
}
