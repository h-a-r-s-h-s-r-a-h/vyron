//! From the server to this computer.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{Duration, UNIX_EPOCH};

use sha2::{Digest as _, Sha256};
use tokio::io::AsyncReadExt as _;
use tokio_util::sync::CancellationToken;

use super::{Transfer, Verified, cancelled, hex, local_error, remote_error};
use crate::error::{Error, Result};
use crate::files::{Kind, RemotePath, kind_of, sftp_error};
use crate::ssh::{Chunk, Output, Script};

const BUFFER: usize = 256 * 1024;

/// Removes the unfinished file unless it was renamed.
struct Temporary(PathBuf);

impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

impl Transfer {
    pub(super) async fn download(
        &self,
        paths: &[RemotePath],
        to: &Path,
        cancel: &CancellationToken,
    ) -> Result<()> {
        let folder = to
            .parent()
            .ok_or_else(|| Error::invalid_input("Choose where to save the file."))?;
        let temporary = Temporary(folder.join(format!(".vyron-part-{}", self.tag)));
        let sftp = self.session.sftp(self.root).await?;
        let single = match paths {
            [path] => {
                let found = sftp.metadata(path).await.map_err(sftp_error)?;
                (kind_of(found.permissions.unwrap_or(0)) == Kind::File).then_some((path, found))
            }
            _ => None,
        };
        // Dropping the work closes the files, so the temporary one can be removed.
        tokio::select! {
            result = async {
                match single {
                    Some((path, found)) => self.save_file(path, &found, &temporary.0, cancel).await,
                    None => self.save_archive(paths, &temporary.0, cancel).await,
                }
            } => result?,
            () = cancel.cancelled() => return Err(cancelled()),
        }
        std::fs::rename(&temporary.0, to).map_err(local_error)?;
        super::take(&self.view).files = 1;
        Ok(())
    }

    async fn save_file(
        &self,
        path: &RemotePath,
        found: &russh_sftp::protocol::FileAttributes,
        to: &Path,
        cancel: &CancellationToken,
    ) -> Result<()> {
        self.change(|view| (view.total, view.files_total) = (found.size, 1));
        let sftp = self.session.sftp(self.root).await?;
        let mut remote = sftp.open(path).await.map_err(sftp_error)?;
        let mut local = std::fs::File::create(to).map_err(local_error)?;
        let mut hash = self.verify.then(Sha256::new);
        let mut buffer = vec![0; BUFFER];
        loop {
            let length = remote.read(&mut buffer).await.map_err(remote_error)?;
            if length == 0 {
                break;
            }
            if let Some(hash) = &mut hash {
                hash.update(&buffer[..length]);
            }
            local.write_all(&buffer[..length]).map_err(local_error)?;
            self.bytes.fetch_add(length as u64, Ordering::Relaxed);
        }
        if let Some(hash) = hash {
            self.verify(path, &hex(hash), cancel).await?;
        }
        #[cfg(unix)]
        if let Some(mode) = found.permissions {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::Permissions::from_mode(mode & 0o777);
            local.set_permissions(mode).map_err(local_error)?;
        }
        if let Some(modified) = found.mtime {
            // Nice to have; some file systems cannot.
            let _ = local.set_modified(UNIX_EPOCH + Duration::from_secs(modified.into()));
        }
        local.sync_all().map_err(local_error)
    }

    async fn save_archive(
        &self,
        paths: &[RemotePath],
        to: &Path,
        cancel: &CancellationToken,
    ) -> Result<()> {
        let folder = paths.first().map(RemotePath::parent).unwrap_or_default();
        if paths.iter().any(|path| path.parent() != folder) {
            return Err(Error::invalid_input("Choose items of one folder."));
        }
        if self.verify {
            super::take(&self.view).verified = Verified::Unavailable;
        }
        let names: Vec<Vec<u8>> = paths
            .iter()
            .map(|path| [b"./", path.name()].concat())
            .collect();
        if !self.exclude.is_empty() {
            let mut count = Script::default()
                .list(&names)?
                .in_folder(&folder)?
                .text("find \"$@\" -mindepth 1 \\( -name ");
            for (number, pattern) in self.exclude.iter().enumerate() {
                if number > 0 {
                    count = count.text(" -o -name ");
                }
                count = count.arg(pattern)?;
            }
            let count = count.text(" \\) -prune -print 2>/dev/null | wc -l");
            let job = self
                .session
                .job("Count what is left out", count)
                .root(self.root);
            let skipped = job.limit(300).cancel(cancel).text().await?;
            super::take(&self.view).skipped = skipped.trim().parse().unwrap_or(0);
        }
        let excludes = self
            .exclude
            .iter()
            .map(|pattern| format!("--exclude={pattern}"));
        let script = Script::default()
            .in_folder(&folder)?
            .text("tar -czf -")
            .args(excludes)?
            .text(" --")
            .args(&names)?
            // GNU tar ends with 1 when a file changed while it was read. That is normal for logs.
            .text("\ncode=$?\ncase \"$code:$(tar --version 2>/dev/null)\" in 1:*GNU*) exit 0;; esac\nexit $code");
        let mut local = std::fs::File::create(to).map_err(local_error)?;
        let mut failed = None;
        let mut err = Vec::new();
        let stop = cancel.child_token();
        let exit = self
            .session
            .job("Download as an archive", script)
            .root(self.root)
            .no_limit()
            .cancel(&stop)
            .stream(|chunk| match chunk {
                Chunk::Out(data) => {
                    if let Err(error) = local.write_all(data) {
                        failed = Some(error);
                        stop.cancel();
                    }
                    self.bytes.fetch_add(data.len() as u64, Ordering::Relaxed);
                }
                Chunk::Err(data) => err.extend_from_slice(&data[..data.len().min(4096)]),
            })
            .await;
        if let Some(error) = failed {
            return Err(local_error(error));
        }
        crate::files::check(
            "The download",
            Output {
                exit: exit?,
                out: Vec::new(),
                err,
            },
        )?;
        local.sync_all().map_err(local_error)
    }
}
