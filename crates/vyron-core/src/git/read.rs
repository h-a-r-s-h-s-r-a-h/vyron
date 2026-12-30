//! Looking at a repository: status, branches, commits, differences.

use serde::Serialize;

use super::remote::Remote;
use crate::error::Result;
use crate::files::RemotePath;
use crate::ssh::Script;

/// Longer differences are cut.
const MAX_DIFF: i64 = 1_000_000;

/// Starts every git script: messages in English, no questions, no pager, plain file names.
pub fn start(path: &RemotePath) -> Result<Script> {
    Ok(Script::new(
        "LANG=\"${LC_ALL:-$LANG}\"; export LANG; unset LC_ALL LANGUAGE CDPATH; LC_MESSAGES=C; export LC_MESSAGES
export GIT_TERMINAL_PROMPT=0 GIT_PAGER=cat GIT_EDITOR=true GIT_MERGE_AUTOEDIT=no
git() { command git -c core.quotePath=false -c color.ui=false -c i18n.logOutputEncoding=UTF-8 \"$@\"; }
cd -- ",
    )
    .arg(path)?
    .text(" || exit 1\n"))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Commit {
    pub hash: String,
    pub short: String,
    pub author: String,
    pub time: i64,
    /// Branches and tags on this commit.
    pub refs: String,
    pub subject: String,
}

/// Fields of a commit, separated by a character no message contains.
pub const LOG_FORMAT: &str = " --pretty=format:'%H%x1f%h%x1f%an%x1f%at%x1f%D%x1f%s' ";

pub fn parse_log(text: &str) -> Vec<Commit> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.splitn(6, '\x1f');
            let mut next = || fields.next().map(str::to_owned);
            Some(Commit {
                hash: next()?,
                short: next()?,
                author: next()?,
                time: next()?.parse().ok()?,
                refs: next()?,
                subject: next()?,
            })
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Changed {
    pub path: RemotePath,
    /// Where a renamed file was before.
    pub from: Option<RemotePath>,
    /// Two letters as git prints them: in the next commit, in the folder. `??` is untracked.
    pub state: String,
    pub conflict: bool,
}

#[derive(Debug, Default, Serialize)]
pub struct Status {
    pub root: Option<RemotePath>,
    /// `None` when a commit or tag is checked out instead.
    pub branch: Option<String>,
    pub head: Option<Commit>,
    /// The nearest tag and the distance to it.
    pub described: String,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub files: Vec<Changed>,
    pub remote: Option<Remote>,
    pub stashes: u32,
    /// `merge`, `rebase`, `revert` or `cherry-pick` that waits to be finished.
    pub unfinished: Option<String>,
}

/// Prints the parts one after another; the status comes last because it is not text.
pub fn status_script(path: &RemotePath) -> Result<Script> {
    Ok(start(path)?
        .text(
            r#"top=$(git rev-parse --show-toplevel) || exit 128
cd -- "$top" || exit 1
export GIT_OPTIONAL_LOCKS=0
part() { printf '\0'; }
printf %s "$top"; part
git config --get remote.origin.url || git remote get-url "$(git remote | head -n 1)" 2>/dev/null; part
git describe --tags --always 2>/dev/null; part
git stash list 2>/dev/null | wc -l; part
state=$(git rev-parse --git-dir)
if [ -d "$state/rebase-merge" ] || [ -d "$state/rebase-apply" ]; then echo rebase
elif [ -f "$state/MERGE_HEAD" ]; then echo merge
elif [ -f "$state/REVERT_HEAD" ]; then echo revert
elif [ -f "$state/CHERRY_PICK_HEAD" ]; then echo cherry-pick; fi; part
git log -1"#,
        )
        .text(LOG_FORMAT)
        .text("2>/dev/null; part\ngit status --porcelain=v2 --branch --untracked-files=normal -z"))
}

pub fn parse_status(bytes: &[u8]) -> Status {
    let mut parts = bytes.splitn(7, |byte| *byte == 0);
    let mut raw = || parts.next().unwrap_or_default();
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_owned();
    let mut status = Status {
        root: Some(RemotePath::from_bytes(raw())),
        ..Status::default()
    };
    let remote = text(raw());
    status.remote = (!remote.is_empty()).then(|| Remote::parse(&remote));
    status.described = text(raw());
    status.stashes = text(raw()).parse().unwrap_or(0);
    status.unfinished = Some(text(raw())).filter(|state| !state.is_empty());
    status.head = parse_log(&text(raw())).pop();

    let mut entries = raw().split(|byte| *byte == 0);
    while let Some(entry) = entries.next() {
        let line = String::from_utf8_lossy(entry);
        if let Some(branch) = line.strip_prefix("# branch.head ") {
            status.branch = Some(branch.to_owned()).filter(|name| name != "(detached)");
        } else if let Some(upstream) = line.strip_prefix("# branch.upstream ") {
            status.upstream = Some(upstream.to_owned());
        } else if let Some(counts) = line.strip_prefix("# branch.ab ") {
            let mut counts = counts
                .split(' ')
                .map(|count| count.trim_start_matches(['+', '-']).parse().unwrap_or(0));
            status.ahead = counts.next().unwrap_or(0);
            status.behind = counts.next().unwrap_or(0);
        } else {
            // The path follows a fixed number of fields.
            let (fields, conflict) = match entry.first() {
                Some(b'1') => (8, false),
                Some(b'2') => (9, false),
                Some(b'u') => (10, true),
                Some(b'?') => (1, false),
                _ => continue,
            };
            let mut words = entry.splitn(fields + 1, |byte| *byte == b' ');
            let state = match words.nth(1) {
                Some(state) if fields > 1 => String::from_utf8_lossy(state).replace('.', " "),
                _ => "??".to_owned(),
            };
            let path = if fields == 1 {
                entry.get(2..)
            } else {
                words.nth(fields - 2)
            };
            status.files.push(Changed {
                path: RemotePath::from_bytes(path.unwrap_or_default()),
                from: (fields == 9)
                    .then(|| entries.next().map(RemotePath::from_bytes))
                    .flatten(),
                state,
                conflict,
            });
        }
    }
    status
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Branch {
    /// `main`, or `origin/main` for one of the remote.
    pub name: String,
    pub remote: bool,
    pub current: bool,
    pub upstream: String,
    /// `ahead 1, behind 2` or `gone`.
    pub track: String,
    pub time: i64,
    pub subject: String,
}

pub const BRANCHES: &str = "git for-each-ref --sort=-committerdate --format='%(refname)%1f%(HEAD)%1f%(upstream:short)%1f%(upstream:track,nobracket)%1f%(committerdate:unix)%1f%(contents:subject)' refs/heads refs/remotes";

pub fn parse_branches(text: &str) -> Vec<Branch> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.splitn(6, '\x1f');
            let mut next = || fields.next();
            let full = next()?;
            let (name, remote) = match full.strip_prefix("refs/heads/") {
                Some(name) => (name, false),
                None => (full.strip_prefix("refs/remotes/")?, true),
            };
            // `origin/HEAD` only points to another one.
            if remote && name.ends_with("/HEAD") {
                return None;
            }
            Some(Branch {
                name: name.to_owned(),
                remote,
                current: next()? == "*",
                upstream: next()?.to_owned(),
                track: next()?.to_owned(),
                time: next()?.parse().unwrap_or(0),
                subject: next()?.to_owned(),
            })
        })
        .collect()
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Tag {
    pub name: String,
    pub time: i64,
    pub subject: String,
}

pub const TAGS: &str = "git for-each-ref --sort=-creatordate --count=500 --format='%(refname:short)%1f%(creatordate:unix)%1f%(contents:subject)' refs/tags";

pub fn parse_tags(text: &str) -> Vec<Tag> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.splitn(3, '\x1f');
            Some(Tag {
                name: fields.next()?.to_owned(),
                time: fields.next()?.parse().unwrap_or(0),
                subject: fields.next()?.to_owned(),
            })
        })
        .collect()
}

/// A line of `git stash list` or of the reflog: the name to use, the time, the text.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub name: String,
    pub hash: String,
    pub time: i64,
    pub subject: String,
}

pub const ENTRY_FORMAT: &str = " --format='%gd%x1f%h%x1f%ct%x1f%gs' ";

pub fn parse_entries(text: &str) -> Vec<Entry> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.splitn(4, '\x1f');
            Some(Entry {
                name: fields.next()?.to_owned(),
                hash: fields.next()?.to_owned(),
                time: fields.next()?.parse().unwrap_or(0),
                subject: fields.next()?.to_owned(),
            })
        })
        .collect()
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Blamed {
    pub short: String,
    pub author: String,
    pub time: i64,
    pub text: String,
}

/// Reads `git blame --line-porcelain`.
pub fn parse_blame(text: &str) -> Vec<Blamed> {
    let mut lines = Vec::new();
    let (mut short, mut author, mut time) = (String::new(), String::new(), 0);
    let mut first = true;
    for line in text.lines() {
        if let Some(content) = line.strip_prefix('\t') {
            lines.push(Blamed {
                short: std::mem::take(&mut short),
                author: std::mem::take(&mut author),
                time,
                text: content.to_owned(),
            });
            first = true;
        } else if first {
            short = line.chars().take(8).collect();
            first = false;
        } else if let Some(name) = line.strip_prefix("author ") {
            name.clone_into(&mut author);
        } else if let Some(seconds) = line.strip_prefix("author-time ") {
            time = seconds.parse().unwrap_or(0);
        }
    }
    lines
}

/// Cuts what a command prints.
pub fn limited(script: Script) -> Script {
    Script::new("{\n")
        .then(&script)
        .text("\n} | head -c ")
        .number(MAX_DIFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_status_with_everything() {
        let bytes = [
            &b"/srv/app\0git@github.com:a/b.git\n\0v1.0-2-gabc\n\0  2\n\0merge\n\0"[..],
            "abc123\x1fabc\x1fAda\x1f1700000000\x1fHEAD -> main\x1fA subject\n\0".as_bytes(),
            b"# branch.oid abc123\0# branch.head main\0# branch.upstream origin/main\0# branch.ab +1 -3\0",
            b"1 .M N... 100644 100644 100644 a b with space.txt\0",
            b"2 R. N... 100644 100644 100644 a b R100 new.txt\0old name.txt\0",
            b"u UU N... 100644 100644 100644 100644 a b c both.txt\0",
            b"? -dash \xffbyte\0",
        ]
        .concat();
        let status = parse_status(&bytes);
        assert_eq!(status.branch.as_deref(), Some("main"));
        assert_eq!((status.ahead, status.behind, status.stashes), (1, 3, 2));
        assert_eq!(status.unfinished.as_deref(), Some("merge"));
        assert_eq!(status.head.unwrap().subject, "A subject");
        let files: Vec<_> = status
            .files
            .iter()
            .map(|file| (file.path.to_text(), file.state.as_str(), file.conflict))
            .collect();
        assert_eq!(
            files,
            [
                ("with space.txt".into(), " M", false),
                ("new.txt".into(), "R ", false),
                ("both.txt".into(), "UU", true),
                ("-dash \u{efff}byte".into(), "??", false),
            ]
        );
        assert_eq!(
            status.files[1].from.as_ref().unwrap().to_text(),
            "old name.txt"
        );
    }

    #[test]
    fn a_detached_and_an_empty_repository() {
        let detached = parse_status(
            b"/a\0\0v1\0"
                .iter()
                .chain(b"0\0\0\0# branch.head (detached)\0")
                .copied()
                .collect::<Vec<_>>()
                .as_slice(),
        );
        assert_eq!((detached.branch, detached.described.as_str()), (None, "v1"));
        let empty = parse_status(b"/a\0\0\0 0\0\0\0# branch.oid (initial)\0# branch.head main\0");
        assert!(empty.head.is_none() && empty.remote.is_none());
    }

    #[test]
    fn branches_and_blame() {
        let text = "refs/heads/main\x1f*\x1forigin/main\x1fbehind 2\x1f17\x1fone\nrefs/remotes/origin/HEAD\x1f \x1f\x1f\x1f17\x1fone\nrefs/remotes/origin/x/y\x1f \x1f\x1f\x1f16\x1ftwo";
        let branches = parse_branches(text);
        assert_eq!(branches.len(), 2);
        assert!(branches[0].current && branches[1].remote);
        assert_eq!(branches[1].name, "origin/x/y");
        let blame =
            "0123456789abcdef 1 1 1\nauthor Ada\nauthor-time 17\nsummary x\n\tauthor of text\n";
        let lines = parse_blame(blame);
        assert_eq!(
            (lines[0].short.as_str(), lines[0].text.as_str()),
            ("01234567", "author of text")
        );
    }
}
