//! Turns what git says into something a person can act on.

use crate::error::{Error, ErrorCode};

/// Reads the messages of git, which the scripts ask for in English.
pub fn explain(action: &str, said: &str) -> Error {
    let lower = said.to_lowercase();
    let has = |texts: &[&str]| texts.iter().any(|text| lower.contains(text));
    let error = |code, message: &str| Error::new(code, message);
    let found = if has(&["dubious ownership"]) {
        error(
            ErrorCode::GitOwnership,
            "This folder belongs to another user, so git refuses to use it.",
        )
        .with_hint("Tell git to trust this folder if you know who made it.")
    } else if has(&["not a git repository", "must be run in a work tree"]) {
        error(
            ErrorCode::GitNotRepository,
            "This folder is not a git repository.",
        )
    } else if has(&["ssh: not found", "ssh: command not found", "cannot run ssh"]) {
        error(
            ErrorCode::NotFound,
            "The server has no SSH program, which an account with a key needs.",
        )
        .with_hint(
            "Install the package openssh-client on the server, or use an account with a token.",
        )
    } else if has(&[
        "authentication failed",
        "could not read username",
        "could not read password",
        "terminal prompts disabled",
        "permission denied (publickey",
        "repository not found",
        "returned error: 403",
        "access denied",
        "could not read from remote repository",
    ]) {
        error(ErrorCode::GitAuth, "The git host refused this account.").with_hint(
            "The token may be expired, or the account may lack access to this repository. Try another account.",
        )
    } else if has(&[
        "would be overwritten",
        "please commit your changes or stash",
        "please commit or stash",
        "you have unstaged changes",
        "your index contains uncommitted changes",
    ]) {
        error(
            ErrorCode::GitLocalChanges,
            "Files were changed on the server, and this would overwrite them.",
        )
        .with_hint("Put the changes aside, pull, and bring them back.")
    } else if has(&[
        "conflict (",
        "unmerged files",
        "fix conflicts",
        "could not apply",
        "unresolved conflict",
        "needs merge",
    ]) {
        error(
            ErrorCode::GitConflict,
            "The same lines were changed on both sides.",
        )
        .with_hint("Resolve the files in the editor, or abort to return to the state before.")
    } else if has(&[
        "not possible to fast-forward",
        "divergent branches",
        "diverging branches",
        "non-fast-forward",
        "fetch first",
    ]) {
        error(
            ErrorCode::GitDiverged,
            "The server and the remote both have commits the other does not have.",
        )
        .with_hint("Rebase the commits of the server, or reset to the remote.")
    } else if has(&["author identity unknown", "please tell me who you are"]) {
        error(
            ErrorCode::InvalidInput,
            "Git does not know who makes this commit.",
        )
        .with_hint("Set user.name and user.email with “git config --global” in a terminal.")
    } else if has(&["already exists and is not an empty directory"]) {
        error(
            ErrorCode::Exists,
            "This folder already exists and is not empty.",
        )
    } else if has(&[
        "could not resolve host",
        "connection timed out",
        "connection refused",
        "failed to connect",
        "network is unreachable",
    ]) {
        error(ErrorCode::Remote, "The server cannot reach the git host.")
            .with_hint("Check the network and the firewall of the server.")
    } else if has(&[
        "permission denied",
        "insufficient permission",
        "read-only file system",
    ]) {
        error(
            ErrorCode::PermissionDenied,
            "This user may not change the repository.",
        )
        .with_hint("Log in as the user the folder belongs to, or change its owner.")
    } else if has(&["git: not found", "git: command not found"]) {
        error(ErrorCode::NotFound, "Git is not installed on this server.")
    } else if has(&["not a valid branch name", "not a valid ref"]) {
        error(ErrorCode::InvalidInput, "This is not a valid name.")
    } else {
        Error::new(ErrorCode::Remote, format!("{action} failed."))
    };
    let lines: Vec<&str> = said.trim().lines().collect();
    let last = &lines[lines.len().saturating_sub(20)..];
    if last.is_empty() {
        found
    } else {
        found.with_detail(last.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_of_git_are_recognised() {
        use ErrorCode as Code;
        for (said, code) in [
            (
                "fatal: detected dubious ownership in repository at '/srv/x'",
                Code::GitOwnership,
            ),
            (
                "fatal: not a git repository (or any of the parent directories): .git",
                Code::GitNotRepository,
            ),
            (
                "remote: Repository not found.\nfatal: repository 'https://x/y/' not found",
                Code::GitAuth,
            ),
            (
                "fatal: Authentication failed for 'https://x/y.git/'",
                Code::GitAuth,
            ),
            ("git@x: Permission denied (publickey).", Code::GitAuth),
            (
                "sh: line 0: ssh: not found\nfatal: Could not read from remote repository.",
                Code::NotFound,
            ),
            (
                "error: Your local changes to the following files would be overwritten by merge:",
                Code::GitLocalChanges,
            ),
            ("CONFLICT (content): Merge conflict in a", Code::GitConflict),
            (
                "fatal: Not possible to fast-forward, aborting.",
                Code::GitDiverged,
            ),
            (
                "fatal: unable to access 'https://x/': Could not resolve host: x",
                Code::Remote,
            ),
            (
                "error: cannot open '.git/FETCH_HEAD': Permission denied",
                Code::PermissionDenied,
            ),
            ("Author identity unknown", Code::InvalidInput),
            ("something else", Code::Remote),
        ] {
            assert_eq!(explain("Pull", said).code, code, "{said}");
        }
        assert_eq!(explain("Pull", "").message, "Pull failed.");
    }
}
