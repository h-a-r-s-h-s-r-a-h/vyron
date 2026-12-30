//! Opening and saving text files without losing anything.

use serde::Serialize;

use super::{RemotePath, scripts};
use crate::core::Session;
use crate::error::{Error, ErrorCode, Result};
use crate::ssh::Script;
use crate::web::Kind;

/// Larger files open read-only.
const MAX_EDITABLE: u64 = 5 * 1024 * 1024;
/// More than this is never shown.
const MAX_SHOWN: usize = 8 * 1024 * 1024;

#[derive(Debug, Serialize)]
pub(super) struct Document {
    /// Changes whenever the content on the server changes.
    version: String,
    size: u64,
    /// Exactly as on the server, line endings included. Empty for a binary file.
    text: String,
    binary: bool,
    /// Only the beginning is shown.
    truncated: bool,
    writable: bool,
}

/// What saving did.
#[derive(Debug, Serialize)]
pub(super) struct Saved {
    version: String,
    /// The program that found the new configuration right; it has not read it yet.
    tested: Option<Kind>,
}

struct Found {
    version: String,
    size: u64,
    writable: bool,
    content: Vec<u8>,
}

async fn fetch(session: &Session, path: &RemotePath, root: bool) -> Result<Found> {
    let output = session
        .job("Open a file", scripts::read(path, MAX_SHOWN)?)
        .root(root)
        .limit(300)
        .output()
        .await?;
    let out = scripts::check("Open a file", output)?;
    let end = out
        .iter()
        .position(|byte| *byte == b'\n')
        .unwrap_or(out.len());
    let header = String::from_utf8_lossy(&out[..end]).into_owned();
    let mut fields = header.split('|');
    Ok(Found {
        version: fields.next().unwrap_or_default().to_owned(),
        size: fields
            .next()
            .and_then(|size| size.parse().ok())
            .unwrap_or(0),
        writable: fields.next() == Some("1"),
        content: out.get(end + 1..).unwrap_or_default().to_vec(),
    })
}

pub(super) async fn read(session: &Session, path: &RemotePath, root: bool) -> Result<Document> {
    let mut found = fetch(session, path, root).await?;
    let truncated = found.size > found.content.len() as u64;
    if truncated {
        // The end may be in the middle of a character.
        while found.content.last().is_some_and(|byte| *byte >= 0x80) {
            found.content.pop();
        }
    }
    let text = Some(found.content)
        .filter(|content| !content.contains(&0))
        .and_then(|content| String::from_utf8(content).ok());
    Ok(Document {
        version: found.version,
        size: found.size,
        binary: text.is_none(),
        text: text.unwrap_or_default(),
        truncated,
        writable: found.writable && found.size <= MAX_EDITABLE,
    })
}

/// The text and version of a file that may be changed. Nothing for binary and huge files.
pub(super) async fn text_of(
    session: &Session,
    path: &RemotePath,
    root: bool,
) -> Result<Option<(String, String)>> {
    let found = fetch(session, path, root).await?;
    Ok((found.size <= MAX_EDITABLE && !found.content.contains(&0))
        .then(|| String::from_utf8(found.content).ok())
        .flatten()
        .map(|text| (text, found.version)))
}

/// Saves and returns the new version. What was there before is kept in the history first.
pub(super) async fn write(
    session: &Session,
    path: &RemotePath,
    text: &str,
    version: Option<&str>,
    root: bool,
    test: bool,
) -> Result<Saved> {
    if text.len() as u64 > MAX_EDITABLE {
        return Err(
            Error::invalid_input("The text is too large to be saved here.")
                .with_hint("Upload it as a file instead."),
        );
    }
    let before = match fetch(session, path, root).await {
        Ok(found) => Some(found),
        // A new file, or one that was deleted meanwhile; the script checks which.
        Err(error) if error.code == ErrorCode::Remote => None,
        Err(error) => return Err(error),
    };
    let old = before.as_ref().map(|before| before.content.clone());
    if let (Some(before), Some(version)) = (&before, version)
        && before.version != version
    {
        return Err(scripts::changed());
    }
    if let Some(before) = before
        && before.size <= MAX_EDITABLE
        && before.content != text.as_bytes()
    {
        let key = session.core.blob_key()?;
        session.core.history().add_version(
            &key,
            &session.id(),
            &path.to_text(),
            &before.content,
        )?;
    }
    let output = session
        .job("Save a file", scripts::write(path, text, version)?)
        // The content may be a file full of passwords.
        .log_as("write the new content to the file")
        .root(root)
        .limit(300)
        .output()
        .await?;
    let out = scripts::check("Save a file", output)?;
    let version = String::from_utf8_lossy(&out).trim().to_owned();
    // Only root may read all that belongs to a configuration.
    let kind = Kind::of_file(&path.to_text()).filter(|_| test && root);
    let Some(kind) = kind else {
        return Ok(Saved {
            version,
            tested: None,
        });
    };
    match kind.test(session).await {
        Ok(_) => Ok(Saved {
            version,
            tested: Some(kind),
        }),
        Err(error) if error.code == ErrorCode::TestFailed => {
            let script = match old.as_deref().map(std::str::from_utf8) {
                Some(Ok(old)) => scripts::write(path, old, Some(&version))?,
                // A new file.
                _ => Script::new("rm -f --").args([path])?,
            };
            session
                .job("Put a file back", script)
                .log_as("write the old content to the file")
                .root(root)
                .limit(300)
                .done()
                .await?;
            Err(error.with_hint("The old content was put back. Your text is still in the editor."))
        }
        // The program is not there; nothing can be said.
        Err(_) => Ok(Saved {
            version,
            tested: None,
        }),
    }
}
