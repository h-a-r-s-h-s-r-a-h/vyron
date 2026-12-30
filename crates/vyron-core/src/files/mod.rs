//! Files on a server: listing, changing, searching, the trash and the editor.
//!
//! Listing and transfers use SFTP. Everything else is one short script, so that it works the same with
//! `sudo` and is fast for whole folders.

mod edit;
mod path;
mod replace;
mod scripts;

use std::collections::HashMap;
use std::sync::Arc;

use base64::Engine as _;
use futures_util::{StreamExt as _, stream};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::{Session, json};
use crate::error::{Error, ErrorCode, Result};
use crate::ssh::Script;

pub(crate) use path::{RemotePath, check_name};
pub(crate) use scripts::check;

const MAX_RESULTS: usize = 500;
const MAX_IMAGE: usize = 10 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    File,
    Folder,
    Other,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct Entry {
    pub name: RemotePath,
    /// Of the target, for a link.
    pub kind: Kind,
    pub link: bool,
    pub size: u64,
    /// Seconds since 1970.
    pub modified: i64,
    /// Permission bits, for example `0o644`.
    pub mode: u32,
    pub owner: String,
    pub group: String,
}

pub(crate) fn kind_of(mode: u32) -> Kind {
    match mode & 0o170_000 {
        0o040_000 => Kind::Folder,
        0o100_000 => Kind::File,
        _ => Kind::Other,
    }
}

/// Names of users and groups by number.
#[derive(Debug, Default)]
pub(crate) struct Names {
    users: HashMap<u32, String>,
    groups: HashMap<u32, String>,
}

impl Names {
    fn parse(text: &str) -> Self {
        let (users, groups) = text.split_once("\n##\n").unwrap_or((text, ""));
        let table = |text: &str| {
            text.lines()
                .filter_map(|line| {
                    let mut fields = line.split(':');
                    let name = fields.next()?;
                    Some((fields.nth(1)?.parse().ok()?, name.to_owned()))
                })
                .collect()
        };
        Self {
            users: table(users),
            groups: table(groups),
        }
    }

    pub(crate) fn user(&self, id: u32) -> String {
        let name = self.users.get(&id).cloned();
        name.unwrap_or_else(|| id.to_string())
    }

    fn group(&self, id: u32) -> String {
        let name = self.groups.get(&id).cloned();
        name.unwrap_or_else(|| id.to_string())
    }
}

pub(crate) async fn load_names(session: &Session) -> Result<Names> {
    let script = Script::new(
        "getent passwd 2>/dev/null || cat /etc/passwd\necho '##'\ngetent group 2>/dev/null || cat /etc/group",
    );
    session
        .job("Read user names", script)
        .text()
        .await
        .map(|text| Names::parse(&text))
}

/// What the SFTP server said, in our words.
pub(crate) fn sftp_error(error: russh_sftp::client::error::Error) -> Error {
    use russh_sftp::client::error::Error as Sftp;
    use russh_sftp::protocol::StatusCode;
    match &error {
        Sftp::Status(status) => match status.status_code {
            StatusCode::NoSuchFile => {
                Error::new(ErrorCode::NotFound, "This file or folder does not exist.")
            }
            StatusCode::PermissionDenied => Error::new(
                ErrorCode::PermissionDenied,
                "You do not have permission for this.",
            )
            .with_hint("Try again with sudo."),
            _ => Error::new(ErrorCode::Remote, "The server refused this.")
                .with_detail(status.error_message.to_string()),
        },
        _ => Error::new(ErrorCode::Disconnected, "The file connection was lost.")
            .with_detail(error.to_string()),
    }
}

async fn list(session: &Session, path: &RemotePath, root: bool) -> Result<Vec<Entry>> {
    let (sftp, names) = tokio::try_join!(session.sftp(root), session.names())?;
    let found = sftp.read_dir(path).await.map_err(sftp_error)?;
    let entries = stream::iter(found).map(|item| {
        let (sftp, names) = (sftp.clone(), names.clone());
        async move {
            let name = RemotePath::from_bytes(item.file_name().as_bytes());
            let own = item.metadata();
            let link = own.file_type().is_symlink();
            // A link is shown as what it points to; a broken one as itself.
            let target = if link {
                sftp.metadata(&path.join(name.bytes())).await.ok()
            } else {
                None
            };
            let shown = target.as_ref().unwrap_or(&own);
            let mode = shown.permissions.unwrap_or(0);
            Entry {
                kind: kind_of(mode),
                link,
                size: shown.size.unwrap_or(0),
                modified: shown.mtime.unwrap_or(0).into(),
                mode: mode & 0o7777,
                owner: names.user(own.uid.unwrap_or(0)),
                group: names.group(own.gid.unwrap_or(0)),
                name,
            }
        }
    });
    Ok(entries.buffer_unordered(32).collect().await)
}

#[derive(Debug, Serialize)]
struct Match {
    path: RemotePath,
    line: Option<u32>,
    text: Option<String>,
}

/// Splits what `rg --null` and `grep` print: `path NUL line:text` or `path:line:text`.
fn parse_match(line: &[u8]) -> Option<Match> {
    let (path, rest) = if let Some(end) = line.iter().position(|byte| *byte == 0) {
        (&line[..end], &line[end + 1..])
    } else {
        let mut from = 0;
        loop {
            let colon = from + line[from..].iter().position(|byte| *byte == b':')?;
            let digits = line[colon + 1..]
                .iter()
                .take_while(|b| b.is_ascii_digit())
                .count();
            if digits > 0 && line.get(colon + 1 + digits) == Some(&b':') {
                break (&line[..colon], &line[colon + 1..]);
            }
            from = colon + 1;
        }
    };
    let colon = rest.iter().position(|byte| *byte == b':')?;
    let number = std::str::from_utf8(&rest[..colon]).ok()?.parse().ok()?;
    let text = String::from_utf8_lossy(&rest[colon + 1..]);
    Some(Match {
        path: RemotePath::from_bytes(path),
        line: Some(number),
        text: Some(text.chars().take(300).collect()),
    })
}

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum Request {
    List {
        path: RemotePath,
        #[serde(default)]
        root: bool,
    },
    Properties {
        path: RemotePath,
        #[serde(default)]
        root: bool,
    },
    Checksums {
        path: RemotePath,
        #[serde(default)]
        root: bool,
    },
    Size {
        path: RemotePath,
        #[serde(default)]
        root: bool,
    },
    CreateFile {
        path: RemotePath,
        #[serde(default)]
        root: bool,
    },
    CreateFolder {
        path: RemotePath,
        #[serde(default)]
        root: bool,
    },
    CreateLink {
        path: RemotePath,
        target: RemotePath,
        #[serde(default)]
        root: bool,
    },
    Rename {
        path: RemotePath,
        name: RemotePath,
        #[serde(default)]
        root: bool,
    },
    /// `keep_both` gives a free name when the name is taken.
    Copy {
        paths: Vec<RemotePath>,
        to: RemotePath,
        keep_both: bool,
        #[serde(default)]
        root: bool,
    },
    Move {
        paths: Vec<RemotePath>,
        to: RemotePath,
        keep_both: bool,
        #[serde(default)]
        root: bool,
    },
    Delete {
        paths: Vec<RemotePath>,
        permanent: bool,
        #[serde(default)]
        root: bool,
    },
    Trash,
    /// Without a name it goes back to where it was.
    Restore {
        id: String,
        name: Option<RemotePath>,
        #[serde(default)]
        root: bool,
    },
    EmptyTrash {
        #[serde(default)]
        root: bool,
    },
    SetMode {
        paths: Vec<RemotePath>,
        mode: String,
        recursive: bool,
        #[serde(default)]
        root: bool,
    },
    SetOwner {
        paths: Vec<RemotePath>,
        owner: String,
        recursive: bool,
        #[serde(default)]
        root: bool,
    },
    SearchNames {
        path: RemotePath,
        text: String,
        #[serde(default)]
        root: bool,
    },
    SearchContent {
        path: RemotePath,
        text: String,
        regex: bool,
        ignore_case: bool,
        #[serde(default)]
        root: bool,
    },
    /// What replacing a text in all files of a folder would change.
    ReplacePreview {
        path: RemotePath,
        text: String,
        with: String,
        ignore_case: bool,
        #[serde(default)]
        root: bool,
    },
    /// Changes the chosen files, if they are still as they were shown.
    Replace {
        files: Vec<replace::Chosen>,
        text: String,
        with: String,
        ignore_case: bool,
        #[serde(default)]
        root: bool,
    },
    Archive {
        paths: Vec<RemotePath>,
        format: Format,
        name: RemotePath,
        #[serde(default)]
        root: bool,
    },
    Extract {
        path: RemotePath,
        #[serde(default)]
        root: bool,
    },
    Image {
        path: RemotePath,
        #[serde(default)]
        root: bool,
    },
    Read {
        path: RemotePath,
        #[serde(default)]
        root: bool,
    },
    /// `version` is the one from `read`; nothing overwrites whatever is there.
    Write {
        path: RemotePath,
        text: String,
        version: Option<String>,
        #[serde(default)]
        root: bool,
        /// Tests the configuration of a web server, and puts the old one back when it is wrong.
        #[serde(default)]
        test: bool,
    },
    Versions {
        path: RemotePath,
    },
    VersionText {
        id: i64,
    },
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub(crate) enum Format {
    #[serde(rename = "tar.gz")]
    TarGz,
    #[serde(rename = "zip")]
    Zip,
}

fn check_all(paths: &[RemotePath]) -> Result<()> {
    if paths.is_empty() {
        return Err(Error::invalid_input("Nothing is selected."));
    }
    paths.iter().try_for_each(RemotePath::check)
}

fn check_all_removable(paths: &[RemotePath]) -> Result<()> {
    check_all(paths)?;
    paths.iter().try_for_each(RemotePath::check_removable)
}

/// Moves to the trash of the user.
pub(crate) async fn trash(session: &Session, paths: &[RemotePath], root: bool) -> Result<()> {
    const ACTION: &str = "Move to the trash";
    check_all_removable(paths)?;
    let probe = session.probe().await?;
    let output = session
        .job(ACTION, scripts::trash(paths, &probe.home, &probe.user)?)
        .root(root)
        .limit(3600)
        .output()
        .await?;
    scripts::check(ACTION, output).map(|_| ())
}

fn check_owner(owner: &str) -> Result<()> {
    let part = |text: &str| {
        !text.starts_with('-')
            && text
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '$' | '@'))
    };
    if owner.is_empty() || owner == ":" || !owner.splitn(2, ':').all(part) {
        return Err(Error::invalid_input("This is not a valid owner.")
            .with_hint("Write user, user:group or :group."));
    }
    Ok(())
}

impl crate::core::Request for Request {
    fn changes(&self) -> bool {
        !matches!(
            self,
            Self::List { .. }
                | Self::Properties { .. }
                | Self::Checksums { .. }
                | Self::Size { .. }
                | Self::Trash
                | Self::SearchNames { .. }
                | Self::SearchContent { .. }
                | Self::ReplacePreview { .. }
                | Self::Image { .. }
                | Self::Read { .. }
                | Self::Versions { .. }
                | Self::VersionText { .. }
        )
    }

    #[allow(clippy::too_many_lines, reason = "one arm per request")]
    async fn handle(self, session: &Arc<Session>) -> Result<Value> {
        // Runs a script whose special exit codes are explained in `scripts`.
        let run = async |action: &str, script: Script, root: bool| {
            let output = session
                .job(action, script)
                .root(root)
                .limit(3600)
                .output()
                .await?;
            scripts::check(action, output)
        };
        match self {
            Self::List { path, root } => {
                path.check()?;
                json(list(session, &path, root).await?)
            }
            Self::Properties { path, root } => {
                path.check()?;
                let out = run("Read properties", scripts::properties(&path)?, root).await?;
                json(scripts::parse_properties(&out)?)
            }
            Self::Checksums { path, root } => {
                path.check()?;
                let out = run("Compute checksums", scripts::checksums(&path)?, root).await?;
                let text = String::from_utf8_lossy(&out).into_owned();
                let mut lines = text
                    .lines()
                    .map(|line| line.split(' ').next().unwrap_or("").to_owned());
                json(serde_json::json!({ "sha256": lines.next(), "md5": lines.next() }))
            }
            Self::Size { path, root } => {
                path.check()?;
                let out = run("Measure a folder", scripts::size(&path)?, root).await?;
                let text = String::from_utf8_lossy(&out).into_owned();
                let kilobytes: u64 = text
                    .split_whitespace()
                    .next()
                    .and_then(|number| number.parse().ok())
                    .ok_or_else(|| Error::new(ErrorCode::Remote, "The size could not be read."))?;
                json(kilobytes * 1024)
            }
            Self::CreateFile { path, root } => {
                path.check()?;
                run("Create a file", scripts::create(&path, false)?, root)
                    .await
                    .and_then(|_| json(()))
            }
            Self::CreateFolder { path, root } => {
                path.check()?;
                run("Create a folder", scripts::create(&path, true)?, root)
                    .await
                    .and_then(|_| json(()))
            }
            Self::CreateLink { path, target, root } => {
                path.check()?;
                run("Create a link", scripts::link(&path, &target)?, root)
                    .await
                    .and_then(|_| json(()))
            }
            Self::Rename { path, name, root } => {
                path.check_removable()?;
                check_name(&name)?;
                let to = path.parent().join(name.bytes());
                run("Rename", scripts::rename(&path, &to)?, root)
                    .await
                    .and_then(|_| json(()))
            }
            Self::Copy {
                paths,
                to,
                keep_both,
                root,
            } => {
                check_all(&paths)?;
                to.check()?;
                run("Copy", scripts::copy(&paths, &to, keep_both, false)?, root)
                    .await
                    .and_then(|_| json(()))
            }
            Self::Move {
                paths,
                to,
                keep_both,
                root,
            } => {
                check_all_removable(&paths)?;
                to.check()?;
                run("Move", scripts::copy(&paths, &to, keep_both, true)?, root)
                    .await
                    .and_then(|_| json(()))
            }
            Self::Delete {
                paths,
                permanent,
                root,
            } => {
                check_all_removable(&paths)?;
                if permanent {
                    run("Delete permanently", scripts::delete(&paths)?, root).await?;
                } else {
                    trash(session, &paths, root).await?;
                }
                json(())
            }
            Self::Trash => {
                let out = run("List the trash", scripts::list_trash(), false).await?;
                json(scripts::parse_trash(&out))
            }
            Self::Restore { id, name, root } => {
                scripts::check_trash_id(&id)?;
                if let Some(name) = &name {
                    check_name(name)?;
                }
                let home = session.probe().await?.home;
                run(
                    "Restore from the trash",
                    scripts::restore(&home, &id, name.as_ref())?,
                    root,
                )
                .await?;
                json(())
            }
            Self::EmptyTrash { root } => {
                let home = session.probe().await?.home;
                run("Empty the trash", scripts::empty_trash(&home)?, root)
                    .await
                    .and_then(|_| json(()))
            }
            Self::SetMode {
                paths,
                mode,
                recursive,
                root,
            } => {
                check_all_removable(&paths)?;
                if !(3..=4).contains(&mode.len())
                    || !mode.bytes().all(|b| (b'0'..=b'7').contains(&b))
                {
                    return Err(Error::invalid_input(
                        "Permissions are three or four digits from 0 to 7.",
                    ));
                }
                run(
                    "Change permissions",
                    scripts::set_mode(&paths, &mode, recursive)?,
                    root,
                )
                .await
                .and_then(|_| json(()))
            }
            Self::SetOwner {
                paths,
                owner,
                recursive,
                root,
            } => {
                check_all_removable(&paths)?;
                check_owner(&owner)?;
                run(
                    "Change the owner",
                    scripts::set_owner(&paths, &owner, recursive)?,
                    root,
                )
                .await
                .and_then(|_| json(()))
            }
            Self::SearchNames { path, text, root } => {
                path.check()?;
                let out = run("Search names", scripts::search_names(&path, &text)?, root).await?;
                let found: Vec<Match> = out
                    .split(|byte| *byte == 0)
                    .filter(|path| !path.is_empty())
                    .take(MAX_RESULTS)
                    .map(|path| Match {
                        path: RemotePath::from_bytes(path),
                        line: None,
                        text: None,
                    })
                    .collect();
                json(found)
            }
            Self::SearchContent {
                path,
                text,
                regex,
                ignore_case,
                root,
            } => {
                path.check()?;
                let script = scripts::search_content(&path, &text, regex, ignore_case)?;
                let out = run("Search in files", script, root).await?;
                let found: Vec<Match> = out
                    .split(|byte| *byte == b'\n')
                    .filter_map(parse_match)
                    .take(MAX_RESULTS)
                    .collect();
                json(found)
            }
            Self::ReplacePreview {
                path,
                text,
                with,
                ignore_case,
                root,
            } => {
                path.check()?;
                json(replace::preview(session, &path, &text, &with, ignore_case, root).await?)
            }
            Self::Replace {
                files,
                text,
                with,
                ignore_case,
                root,
            } => json(replace::replace(session, files, &text, &with, ignore_case, root).await?),
            Self::Archive {
                paths,
                format,
                name,
                root,
            } => {
                check_all(&paths)?;
                check_name(&name)?;
                run(
                    "Create an archive",
                    scripts::archive(&paths, format, &name)?,
                    root,
                )
                .await
                .and_then(|_| json(()))
            }
            Self::Extract { path, root } => {
                path.check()?;
                let out = run("Extract an archive", scripts::extract(&path)?, root).await?;
                json(RemotePath::from_bytes(out))
            }
            Self::Image { path, root } => {
                path.check()?;
                let out = run(
                    "Preview an image",
                    scripts::content(&path, MAX_IMAGE)?,
                    root,
                )
                .await?;
                json(base64::engine::general_purpose::STANDARD.encode(out))
            }
            Self::Read { path, root } => {
                path.check()?;
                json(edit::read(session, &path, root).await?)
            }
            Self::Write {
                path,
                text,
                version,
                root,
                test,
            } => {
                path.check()?;
                json(edit::write(session, &path, &text, version.as_deref(), root, test).await?)
            }
            Self::Versions { path } => json(
                session
                    .core
                    .history()
                    .versions(&session.id(), &path.to_text())?,
            ),
            Self::VersionText { id } => {
                let content =
                    session
                        .core
                        .history()
                        .version(&session.core.blob_key()?, &session.id(), id)?;
                json(String::from_utf8_lossy(&content))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_of_both_search_tools_are_read() {
        for line in [
            &b"/a:1/b.txt\x0012:let x: u8;"[..],
            b"/a:1/b.txt:12:let x: u8;",
        ] {
            let found = parse_match(line).unwrap();
            assert_eq!(found.path.to_text(), "/a:1/b.txt");
            assert_eq!(
                (found.line, found.text.as_deref()),
                (Some(12), Some("let x: u8;"))
            );
        }
        assert!(parse_match(b"grep: /x: Permission denied").is_none());
    }

    #[test]
    fn owners() {
        for fine in [
            "www-data",
            "www-data:www-data",
            ":adm",
            "1000:1000",
            "user:",
        ] {
            check_owner(fine).unwrap();
        }
        for bad in ["", ":", "-R", "a b", "a;b", "a:b:c", "$(x)"] {
            assert!(check_owner(bad).is_err(), "{bad}");
        }
    }
}
