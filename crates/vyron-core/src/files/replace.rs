//! Replacing a text in many files, with a look at every change first.

use std::ops::Range;

use futures_util::{StreamExt as _, stream};
use serde::{Deserialize, Serialize};

use super::{RemotePath, edit, scripts};
use crate::core::Session;
use crate::error::{Error, Result};

const MAX_FILES: usize = 300;
/// Changes shown of one file.
const MAX_SHOWN: usize = 30;
const TOGETHER: usize = 6;

/// A file the user agreed to change.
#[derive(Debug, Deserialize)]
pub(crate) struct Chosen {
    path: RemotePath,
    /// The one that was shown.
    version: String,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Change {
    line: usize,
    before: String,
    after: String,
}

#[derive(Debug, Serialize)]
pub(super) struct Preview {
    path: RemotePath,
    version: String,
    count: usize,
    changes: Vec<Change>,
}

#[derive(Debug, Serialize)]
pub(super) struct Previews {
    files: Vec<Preview>,
    /// There are more files than VYRON changes at once.
    more: bool,
}

#[derive(Debug, Serialize)]
pub(super) struct Done {
    path: RemotePath,
    error: Option<Error>,
}

/// Where the text is. Letters whose other case is longer or shorter only match themselves.
fn places(content: &str, text: &str, ignore_case: bool) -> Vec<Range<usize>> {
    let fold = |text: &str| -> String {
        if !ignore_case {
            return text.to_owned();
        }
        text.chars()
            .map(|c| {
                let mut lower = c.to_lowercase();
                match (lower.next(), lower.next()) {
                    (Some(l), None) if l.len_utf8() == c.len_utf8() => l,
                    _ => c,
                }
            })
            .collect()
    };
    fold(content)
        .match_indices(&fold(text))
        .map(|(start, found)| start..start + found.len())
        .collect()
}

fn replaced(content: &str, places: &[Range<usize>], with: &str) -> String {
    let mut result = String::with_capacity(content.len());
    let mut end = 0;
    for place in places {
        result.push_str(&content[end..place.start]);
        result.push_str(with);
        end = place.end;
    }
    result.push_str(&content[end..]);
    result
}

/// The changed lines, each with all its changes.
fn changes(content: &str, places: &[Range<usize>], with: &str) -> Vec<Change> {
    let mut list: Vec<Change> = Vec::new();
    let mut index = 0;
    let (mut line, mut counted) = (1, 0);
    while index < places.len() && list.len() < MAX_SHOWN {
        let first = &places[index];
        let start = content[..first.start].rfind('\n').map_or(0, |at| at + 1);
        let mut end = first.end;
        let mut own = Vec::new();
        while let Some(place) = places.get(index) {
            let line_end = content[end..]
                .find('\n')
                .map_or(content.len(), |at| end + at);
            if !own.is_empty() && place.start > line_end {
                break;
            }
            own.push(place.start - start..place.end - start);
            end = place.end;
            index += 1;
        }
        let end = content[end..]
            .find('\n')
            .map_or(content.len(), |at| end + at);
        line += content[counted..start].matches('\n').count();
        counted = start;
        let before = &content[start..end];
        list.push(Change {
            line,
            before: before.trim_end_matches('\r').to_owned(),
            after: replaced(before, &own, with)
                .trim_end_matches('\r')
                .to_owned(),
        });
    }
    list
}

pub(super) async fn preview(
    session: &Session,
    path: &RemotePath,
    text: &str,
    with: &str,
    ignore_case: bool,
    root: bool,
) -> Result<Previews> {
    let out = session
        .job(
            "Search files",
            scripts::files_with(path, text, ignore_case, MAX_FILES + 1)?,
        )
        .root(root)
        .limit(600)
        .bytes()
        .await?;
    let mut paths: Vec<RemotePath> = out
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
        .map(|path| RemotePath::from_bytes(path.to_vec()))
        .collect();
    let more = paths.len() > MAX_FILES;
    paths.truncate(MAX_FILES);
    let mut files: Vec<Preview> = stream::iter(paths)
        .map(|path| async move {
            let (content, version) = edit::text_of(session, &path, root).await.ok()??;
            let places = places(&content, text, ignore_case);
            (!places.is_empty()).then(|| Preview {
                count: places.len(),
                changes: changes(&content, &places, with),
                version,
                path,
            })
        })
        .buffer_unordered(TOGETHER)
        .filter_map(async |found| found)
        .collect()
        .await;
    files.sort_by_key(|file| file.path.to_text());
    Ok(Previews { files, more })
}

/// Each file is saved like in the editor: with its old version in the history.
pub(super) async fn replace(
    session: &Session,
    files: Vec<Chosen>,
    text: &str,
    with: &str,
    ignore_case: bool,
    root: bool,
) -> Result<Vec<Done>> {
    if text.is_empty() {
        return Err(Error::invalid_input("Enter what to search for."));
    }
    files.iter().try_for_each(|file| file.path.check())?;
    let mut done: Vec<Done> = stream::iter(files)
        .map(|file| async move {
            let change = async {
                let Some((content, version)) = edit::text_of(session, &file.path, root).await?
                else {
                    return Err(Error::invalid_input("This is not a text file."));
                };
                if version != file.version {
                    return Err(scripts::changed());
                }
                let content = replaced(&content, &places(&content, text, ignore_case), with);
                edit::write(session, &file.path, &content, Some(&version), root, false).await
            };
            Done {
                error: change.await.err(),
                path: file.path,
            }
        })
        .buffer_unordered(TOGETHER)
        .collect()
        .await;
    done.sort_by_key(|file| file.path.to_text());
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_and_shows_lines() {
        let content = "one\nold Old x\r\n\nTwo old\nend";
        let found = places(content, "old", true);
        assert_eq!(
            replaced(content, &found, "new"),
            "one\nnew new x\r\n\nTwo new\nend"
        );
        let list = changes(content, &found, "new");
        let line = |line, before: &str, after: &str| Change {
            line,
            before: before.to_owned(),
            after: after.to_owned(),
        };
        assert_eq!(
            list,
            [
                line(2, "old Old x", "new new x"),
                line(4, "Two old", "Two new")
            ]
        );
        assert_eq!(places(content, "old", false).len(), 2);
    }

    #[test]
    fn letters_that_change_their_length_stay_in_place() {
        // The small form of İ has another length.
        let content = "İ Äpfel äpfel";
        let found = places(content, "ÄPFEL", true);
        assert_eq!(replaced(content, &found, "x"), "İ x x");
        let several = "a\nb\nc";
        let found = places(several, "a\nb", false);
        assert_eq!(changes(several, &found, "z")[0].before, "a\nb");
    }
}
