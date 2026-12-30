//! Git on the server: looking at repositories, changing them, and talking to the git host
//! with an account of the user.

mod account;
mod errors;
mod read;
mod remote;
mod verify;

use std::sync::Arc;

use serde::Deserialize;
use serde_json::Value;
use tokio_util::sync::CancellationToken;

pub(crate) use errors::explain;
use read::{ENTRY_FORMAT, LOG_FORMAT, limited, start};
use remote::Remote;
pub(crate) use remote::check_url;
pub(crate) use verify::owner;

use crate::core::{Session, json};
use crate::error::{Error, ErrorCode, Result};
use crate::files::{RemotePath, check_name};
use crate::ssh::{Chunk, Exit, Output, Script};
use crate::store::{GitAccount, GitChoice};

/// Output kept to explain a failure.
const MAX_KEPT: usize = 64 * 1024;
const PAGE: i64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PullKind {
    #[default]
    FastForward,
    Rebase,
}

/// Actions that talk to the git host.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum Network {
    Pull {
        #[serde(default)]
        mode: PullKind,
        /// Puts local changes aside and brings them back afterwards.
        #[serde(default)]
        stash: bool,
    },
    Fetch,
    Push,
    Submodules,
    Clone {
        url: String,
        name: RemotePath,
    },
}

/// A network action as the interface asks for it.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct NetworkRequest {
    pub path: RemotePath,
    /// Id of the account; without one the server uses its own login.
    pub account: Option<String>,
    #[serde(flatten)]
    pub action: Network,
}

impl Network {
    fn title(&self) -> &'static str {
        match self {
            Self::Pull { .. } => "Pull",
            Self::Fetch => "Fetch",
            Self::Push => "Push",
            Self::Submodules => "Update submodules",
            Self::Clone { .. } => "Clone",
        }
    }

    /// The command for the activity log.
    fn command(&self) -> String {
        match self {
            Self::Pull { mode, stash } => format!(
                "{}git pull {}",
                if *stash { "git stash; " } else { "" },
                match mode {
                    PullKind::FastForward => "--ff-only",
                    PullKind::Rebase => "--rebase",
                }
            ),
            Self::Fetch => "git fetch --all --prune".to_owned(),
            Self::Push => "git push".to_owned(),
            Self::Submodules => "git submodule update --init --recursive".to_owned(),
            Self::Clone { url, .. } => format!("git clone {url}"),
        }
    }

    /// What runs after `git_net` is defined, in the folder.
    fn script(&self) -> Result<Script> {
        Ok(match self {
            Self::Pull { mode, stash } => {
                let pull = match mode {
                    PullKind::FastForward => "git_net pull --ff-only --progress",
                    PullKind::Rebase => "git_net pull --rebase --progress",
                };
                if *stash {
                    // Nothing to put aside is fine; then there is nothing to bring back.
                    Script::new("before=$(git rev-parse -q --verify refs/stash)\ngit stash push -u -m 'VYRON: before pull' || exit 1\nafter=$(git rev-parse -q --verify refs/stash)\n")
                        .text(pull)
                        .text("\ncode=$?\nif [ \"$before\" != \"$after\" ]; then git stash pop || exit 1; fi\nexit $code")
                } else {
                    Script::new(pull)
                }
            }
            Self::Fetch => Script::new("git_net fetch --all --prune --tags --progress"),
            Self::Push => Script::new(
                "if git rev-parse -q --verify '@{u}' >/dev/null 2>&1; then git_net push --progress
else git_net push --progress -u \"$(git remote | head -n 1)\" HEAD; fi",
            ),
            Self::Submodules => {
                Script::new("git_net submodule update --init --recursive --progress")
            }
            Self::Clone { url, name } => {
                check_name(name)?;
                Script::new("GIT_ALLOW_PROTOCOL=https:http:ssh:git; export GIT_ALLOW_PROTOCOL\ngit_net clone --progress -- ")
                    .arg(check_url(url)?)?
                    .text(" ")
                    .arg(name)?
            }
        })
    }
}

fn saved_account(session: &Session, id: Option<&str>) -> Result<Option<GitAccount>> {
    let Some(id) = id else { return Ok(None) };
    session
        .core
        .data(|data| data.git_accounts.iter().find(|a| a.id == id).cloned())?
        .map(Some)
        .ok_or_else(|| Error::new(ErrorCode::NotFound, "This git account no longer exists."))
}

/// Remembers the choice, to offer it first the next time.
fn remember(session: &Session, path: &RemotePath, account: Option<&str>) -> Result<()> {
    let choice = GitChoice {
        server: session.id(),
        path: path.to_text(),
        account: account.map(str::to_owned),
    };
    if session
        .core
        .data(|data| data.git_choices.contains(&choice))?
    {
        return Ok(());
    }
    session.core.update(|data| {
        data.git_choices
            .retain(|old| old.server != choice.server || old.path != choice.path);
        data.git_choices.push(choice);
        Ok(())
    })
}

/// Runs a network action. Everything git prints goes to `on_output`.
pub(crate) async fn run_network(
    session: &Session,
    request: &NetworkRequest,
    cancel: &CancellationToken,
    mut on_output: impl FnMut(&[u8]) + Send,
) -> Result<Exit> {
    let NetworkRequest {
        path,
        account,
        action,
    } = request;
    path.check()?;
    let account = saved_account(session, account.as_deref())?;
    let mut place = path.clone();
    let mut used = None;
    if let Some(account) = &account {
        let remote = match action {
            Network::Clone { url, .. } => Remote::parse(url),
            _ => {
                let status = status(session, path).await?;
                place = status.root.unwrap_or(place);
                status
                    .remote
                    .ok_or_else(|| Error::invalid_input("This repository has no remote."))?
            }
        };
        account::check_host(account, &remote)?;
        used = Some((account, remote));
    }
    let key = account
        .as_ref()
        .map(account::plain_key)
        .transpose()?
        .flatten();
    let used = used.as_ref().map(|(account, remote)| (*account, remote));
    let script = start(path)?
        .then(&account::define(used, key.as_ref())?)
        .then(&action.script()?);
    if let Network::Clone { name, .. } = action {
        place = path.join(name.bytes());
    }
    remember(session, &place, account.as_ref().map(|a| a.id.as_str()))?;

    // The log says what was done and with which account, not the script with the credential.
    let with = account
        .as_ref()
        .map_or("the login of the server", |account| account.label.as_str());
    let logged = format!("{} in {}, with {with}", action.command(), place.to_text());
    let mut kept = Vec::new();
    let exit = session
        .job(action.title(), script)
        .log_as(&logged)
        .no_limit()
        .cancel(cancel)
        .stream(|chunk| {
            let (Chunk::Out(bytes) | Chunk::Err(bytes)) = chunk;
            kept.extend_from_slice(bytes);
            if kept.len() > 2 * MAX_KEPT {
                kept.drain(..kept.len() - MAX_KEPT);
            }
            on_output(bytes);
        })
        .await?;
    if exit.is_success() {
        return Ok(exit);
    }
    // Progress lines are overwritten on a screen; here only their last state counts.
    let said: String = String::from_utf8_lossy(&kept)
        .lines()
        .map(|line| {
            line.rsplit('\r')
                .find(|part| !part.is_empty())
                .unwrap_or("")
        })
        .collect::<Vec<_>>()
        .join("\n");
    Err(explain(action.title(), &session.core.redact(&said)))
}

fn finished(session: &Session, action: &str, output: Output) -> Result<Vec<u8>> {
    if output.exit.is_success() {
        return Ok(output.out);
    }
    let said = [output.err, output.out].concat();
    let said = String::from_utf8_lossy(&said);
    Err(explain(action, &session.core.redact(&said)))
}

async fn run(session: &Session, action: &str, script: Script) -> Result<Vec<u8>> {
    let output = session.job(action, script).output().await?;
    finished(session, action, output)
}

async fn text(session: &Session, action: &str, script: Script) -> Result<String> {
    let bytes = run(session, action, script).await?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

pub(crate) async fn status(session: &Session, path: &RemotePath) -> Result<read::Status> {
    let script = read::status_script(path)?;
    // The interface looks again after every change and in every folder.
    let output = session
        .job("Look at the repository", script)
        .repeated()
        .output()
        .await?;
    Ok(read::parse_status(&finished(
        session,
        "Look at the repository",
        output,
    )?))
}

/// Moves the branch and the files to a commit.
pub(crate) async fn reset(session: &Session, path: &RemotePath, commit: &str) -> Result<String> {
    let target = commit.to_owned();
    let (title, script) = change(path, Action::Reset { target })?;
    text(session, title, script).await
}

/// A name of a commit, branch or tag that git cannot mistake for an option.
fn reference(name: &str) -> Result<&str> {
    let allowed =
        |c: char| !c.is_control() && !c.is_whitespace() && !matches!(c, '\\' | '?' | '*' | '[');
    if name.is_empty() || name.starts_with('-') || !name.chars().all(allowed) {
        return Err(Error::invalid_input("This is not a valid name."));
    }
    Ok(name)
}

/// Lets git itself check the name of a new branch.
fn check_branch(script: Script, name: &str) -> Result<Script> {
    // Git would read this as “the branch before”.
    if name.contains("@{") {
        return Err(Error::invalid_input("This is not a valid name."));
    }
    Ok(script
        .text("git check-ref-format --branch ")
        .arg(reference(name)?)?
        .text(" >/dev/null || exit 1\n"))
}

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum Action {
    /// `null` when the folder is not in a repository.
    Status,
    Branches,
    Tags,
    Stashes,
    Reflog,
    Log {
        #[serde(default)]
        skip: u32,
        /// Only commits that changed this file.
        #[serde(default)]
        file: Option<RemotePath>,
    },
    /// Commits of the remote that a pull would bring, and the files they change.
    Incoming,
    /// Commits and files between two versions.
    Compare {
        from: String,
        to: String,
    },
    /// What a commit changed.
    Show {
        commit: String,
    },
    /// What changed in a file since the last commit.
    Diff {
        file: RemotePath,
    },
    Blame {
        file: RemotePath,
    },
    Switch {
        branch: String,
        remote: bool,
    },
    CreateBranch {
        name: String,
    },
    DeleteBranch {
        name: String,
        force: bool,
    },
    /// Checks out a tag or commit without a branch.
    CheckOut {
        target: String,
    },
    Stash {
        message: String,
    },
    PopStash {
        name: String,
    },
    DropStash {
        name: String,
    },
    Discard {
        files: Vec<RemotePath>,
    },
    /// The untracked files that `clean` would delete.
    CleanPreview,
    Clean {
        files: Vec<RemotePath>,
    },
    /// Moves the branch and the files to a commit; local changes are lost.
    Reset {
        target: String,
    },
    Revert {
        commit: String,
    },
    Commit {
        message: String,
        files: Vec<RemotePath>,
    },
    /// Gives up an unfinished merge, rebase, revert or cherry-pick.
    Abort,
    SetRemote {
        url: String,
    },
    /// Adds the folder to the ones git trusts.
    Trust,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Request {
    path: RemotePath,
    #[serde(flatten)]
    action: Action,
}

const CHANGES: &str = "git --literal-pathspecs diff --no-ext-diff --no-textconv --stat=200 ";

async fn read_only(session: &Session, path: &RemotePath, action: Action) -> Result<Value> {
    let here = || start(path);
    // Paths of the interface start at the top of the repository.
    let top = || {
        Ok::<_, Error>(start(path)?.text("cd -- \"$(git rev-parse --show-toplevel)\" || exit 1\n"))
    };
    let log = |script: Script| script.text("git log").text(LOG_FORMAT);
    match action {
        Action::Status => match status(session, path).await {
            Ok(status) => json(status),
            Err(error) if error.code == ErrorCode::GitNotRepository => json(()),
            Err(error) => Err(error),
        },
        Action::Branches => {
            let text = text(session, "List branches", here()?.text(read::BRANCHES)).await?;
            json(read::parse_branches(&text))
        }
        Action::Tags => {
            let text = text(session, "List tags", here()?.text(read::TAGS)).await?;
            json(read::parse_tags(&text))
        }
        Action::Stashes => {
            let script = here()?.text("git stash list").text(ENTRY_FORMAT);
            json(read::parse_entries(
                &text(session, "List stashes", script).await?,
            ))
        }
        Action::Reflog => {
            let script = here()?.text("git reflog -n 100").text(ENTRY_FORMAT);
            json(read::parse_entries(
                &text(session, "List the reflog", script).await?,
            ))
        }
        Action::Log { skip, file } => {
            // A new repository has no commits, which is not a mistake.
            let script = top()?.text("git rev-parse -q --verify HEAD >/dev/null || exit 0\n");
            let mut script = log(script)
                .text("-n ")
                .number(PAGE)
                .text(" --skip=")
                .number(skip);
            if let Some(file) = file {
                script = script.text(" --follow -- ").arg(file)?;
            }
            json(read::parse_log(
                &text(session, "List commits", script).await?,
            ))
        }
        Action::Incoming => {
            let script = log(here()?).text("-n 200 'HEAD..@{u}' && printf '\\n\\036\\n' && ");
            let script = script.text(CHANGES).text("'HEAD...@{u}'");
            json(commits_and_files(
                &text(session, "List incoming commits", script).await?,
            ))
        }
        Action::Compare { from, to } => {
            let range = format!("{}..{}", reference(&from)?, reference(&to)?);
            let script = log(here()?).text("-n 200 ").arg(&range)?;
            let script = script.text(" -- && printf '\\n\\036\\n' && ").text(CHANGES);
            json(commits_and_files(
                &text(session, "Compare versions", script.arg(&range)?.text(" --")).await?,
            ))
        }
        Action::Show { commit } => {
            let script = top()?
                .text("git show --no-ext-diff --no-textconv --stat=200 --patch --format='%B' ")
                .arg(reference(&commit)?)?
                .text(" --");
            json(text(session, "Show a commit", limited(script)).await?)
        }
        Action::Diff { file } => {
            let script = top()?
                .set("file", &file)?
                .text(
                    "if git --literal-pathspecs ls-files --error-unmatch -- \"$file\" >/dev/null 2>&1; then
  base=$(git rev-parse -q --verify HEAD || git hash-object -t tree /dev/null)
  git --literal-pathspecs diff --no-ext-diff --no-textconv \"$base\" -- \"$file\"
else git diff --no-ext-diff --no-index -- /dev/null \"$file\"; fi",
                );
            json(text(session, "Show changes", limited(script)).await?)
        }
        Action::Blame { file } => {
            let script = top()?.text("git blame --line-porcelain -- ").arg(file)?;
            let text = text(session, "Show who changed a file", limited(script)).await?;
            json(read::parse_blame(&text))
        }
        Action::CleanPreview => {
            let script = top()?.text("git ls-files -z --others --exclude-standard --directory");
            let bytes = run(session, "List untracked files", script).await?;
            let files: Vec<RemotePath> = bytes
                .split(|byte| *byte == 0)
                .filter(|name| !name.is_empty())
                .map(RemotePath::from_bytes)
                .collect();
            json(files)
        }
        _ => Err(Error::internal("This action changes something.")),
    }
}

fn commits_and_files(text: &str) -> Value {
    let (commits, files) = text.split_once("\n\u{1e}\n").unwrap_or((text, ""));
    serde_json::json!({ "commits": read::parse_log(commits), "files": files.trim_end() })
}

fn change(path: &RemotePath, action: Action) -> Result<(&'static str, Script)> {
    let here = start(path)?;
    let top = start(path)?.text("cd -- \"$(git rev-parse --show-toplevel)\" || exit 1\n");
    let stash = |name: &str| {
        let number = name
            .strip_prefix("stash@{")
            .and_then(|rest| rest.strip_suffix('}'))
            .and_then(|number| number.parse::<u32>().ok())
            .ok_or_else(|| Error::invalid_input("This stash does not exist."))?;
        Ok::<_, Error>(format!("stash@{{{number}}}"))
    };
    Ok(match action {
        Action::Switch { branch, remote } => {
            let script = here.text(if remote {
                "git checkout --track "
            } else {
                "git checkout "
            });
            ("Switch branch", script.arg(reference(&branch)?)?.text(" --"))
        }
        Action::CreateBranch { name } => {
            let script = check_branch(here, &name)?.text("git checkout -b ").arg(&name)?;
            ("Create a branch", script)
        }
        Action::DeleteBranch { name, force } => {
            let script = here.text(if force { "git branch -D " } else { "git branch -d " });
            ("Delete a branch", script.arg(reference(&name)?)?)
        }
        Action::CheckOut { target } => {
            let script = here.text("git checkout --detach ").arg(reference(&target)?)?;
            ("Check out a version", script.text(" --"))
        }
        Action::Stash { message } => {
            let script = here.text("git stash push -u");
            let script = if message.trim().is_empty() {
                script
            } else {
                script.text(" -m ").arg(message.trim())?
            };
            ("Stash changes", script)
        }
        Action::PopStash { name } => {
            ("Bring back stashed changes", here.text("git stash pop ").arg(stash(&name)?)?)
        }
        Action::DropStash { name } => {
            ("Delete a stash", here.text("git stash drop ").arg(stash(&name)?)?)
        }
        Action::Discard { files } => (
            "Discard changes",
            top.list(files)?.text(
                "for file; do
  git --literal-pathspecs reset -q -- \"$file\" 2>/dev/null
  if git --literal-pathspecs ls-files --error-unmatch -- \"$file\" >/dev/null 2>&1; then
    git --literal-pathspecs checkout -q -- \"$file\" || exit 1
  else git --literal-pathspecs clean -fdq -- \"$file\" || exit 1; fi
done",
            ),
        ),
        Action::Clean { files } if files.is_empty() => {
            return Err(Error::invalid_input("Choose what to delete."));
        }
        Action::Clean { files } => (
            "Delete untracked files",
            top.text("git --literal-pathspecs clean -fd --").args(files)?,
        ),
        Action::Reset { target } => {
            let script = here.text("git reset --hard ").arg(reference(&target)?)?;
            ("Reset", script.text(" --"))
        }
        Action::Revert { commit } => {
            let script = here.text("git revert --no-edit ").arg(reference(&commit)?)?;
            ("Revert a commit", script.text(" --"))
        }
        Action::Commit { files, .. } if files.is_empty() => {
            return Err(Error::invalid_input("Choose the files of the commit."));
        }
        Action::Commit { message, .. } if message.trim().is_empty() => {
            return Err(Error::invalid_input("Describe the commit."));
        }
        Action::Commit { message, files } => (
            "Commit",
            top.set("message", message.trim())?
                .list(files)?
                .text("git --literal-pathspecs add -A -- \"$@\" && git --literal-pathspecs commit -m \"$message\" -- \"$@\""),
        ),
        Action::Abort => (
            "Abort",
            here.text(
                "state=$(git rev-parse --git-dir)
if [ -d \"$state/rebase-merge\" ] || [ -d \"$state/rebase-apply\" ]; then git rebase --abort
elif [ -f \"$state/MERGE_HEAD\" ]; then git merge --abort
elif [ -f \"$state/REVERT_HEAD\" ]; then git revert --abort
elif [ -f \"$state/CHERRY_PICK_HEAD\" ]; then git cherry-pick --abort
else git reset --merge; fi",
            ),
        ),
        Action::SetRemote { url } => (
            "Change the remote address",
            here.set("url", check_url(&url)?)?
                .text("name=$(git remote | head -n 1)\nif [ -n \"$name\" ]; then git remote set-url \"$name\" \"$url\"; else git remote add origin \"$url\"; fi"),
        ),
        Action::Trust => (
            "Trust a folder",
            // Git names the folder it means, which can be above this one.
            here.text(
                "top=$(git rev-parse --show-toplevel 2>&1) && exit 0
top=$(printf '%s\\n' \"$top\" | sed -n \"s/.*dubious ownership in repository at '\\(.*\\)'.*/\\1/p\" | head -n 1)
[ -n \"$top\" ] || top=$PWD
git config --global --add safe.directory \"$top\"",
            ),
        ),
        _ => return Err(Error::internal("This action changes nothing.")),
    })
}

impl crate::core::Request for Request {
    fn changes(&self) -> bool {
        !matches!(
            self.action,
            Action::Status
                | Action::Branches
                | Action::Tags
                | Action::Stashes
                | Action::Reflog
                | Action::Log { .. }
                | Action::Incoming
                | Action::Compare { .. }
                | Action::Show { .. }
                | Action::Diff { .. }
                | Action::Blame { .. }
                | Action::CleanPreview
        )
    }

    async fn handle(self, session: &Arc<Session>) -> Result<Value> {
        self.path.check()?;
        if !self.changes() {
            return read_only(session, &self.path, self.action).await;
        }
        let (title, script) = change(&self.path, self.action)?;
        json(text(session, title, script).await?.trim_end())
    }
}
