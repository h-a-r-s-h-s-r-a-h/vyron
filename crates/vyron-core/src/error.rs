//! The error type shared by the whole core and shown by the UI.
//!
//! Every failure that reaches the UI has the same four parts:
//!
//! - `code`: a stable machine-readable name the UI can branch on,
//! - `message`: one sentence saying what went wrong,
//! - `hint`: one sentence saying what the user can do about it (optional),
//! - `detail`: technical text for the "details" disclosure (optional).
//!
//! Secrets must never be placed in any of these fields. Output that may contain a secret
//! goes through the redaction layer before it becomes `detail`.

use std::fmt;

use serde::Serialize;

/// Shorthand used across the core.
pub type Result<T> = std::result::Result<T, Error>;

/// A stable identifier for a kind of failure.
///
/// Serialised in `snake_case`. New codes are added as features arrive; the UI treats an
/// unknown code like [`ErrorCode::Internal`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ErrorCode {
    /// A bug or an unexpected state inside VYRON.
    Internal,
    /// A value supplied by the user or the UI was rejected before anything was done.
    InvalidInput,
    /// The thing asked for does not exist.
    NotFound,
    /// The action was cancelled by the user.
    Cancelled,
    /// The action took longer than its time limit.
    Timeout,
    /// A local file or folder could not be read or written.
    LocalIo,
    /// The vault is locked; the user has to unlock it first.
    VaultLocked,
    /// The master or export password is not the right one.
    WrongPassword,
    /// The vault file and its backup are both unreadable.
    VaultCorrupt,
    /// The system keychain is missing, locked, or no longer holds the vault key.
    KeychainUnavailable,
    /// The server did not answer, or the network is down.
    Unreachable,
    /// The server refused the login.
    AuthFailed,
    /// First contact: the user has to confirm the host key.
    HostKeyUnknown,
    /// The server shows another host key than the trusted one.
    HostKeyChanged,
    /// The connection was lost while something was running.
    Disconnected,
    /// `sudo` did not accept the password or the user may not use it.
    SudoRefused,
    /// The server is locked against changes in VYRON.
    ServerReadOnly,
    /// A command on the server failed.
    Remote,
    /// The user of this login may not do that; `sudo` may help.
    PermissionDenied,
    /// Something with this name is already there.
    Exists,
    /// The file on the server is not the one that was opened.
    FileChanged,
    /// This cannot go to the trash (another disk, no permission).
    CannotTrash,
    /// The git host refused the account.
    GitAuth,
    /// The repository belongs to another user.
    GitOwnership,
    /// The folder is not in a git repository.
    GitNotRepository,
    /// Local changes are in the way.
    GitLocalChanges,
    /// Both sides changed the same lines.
    GitConflict,
    /// The address of the remote contains a password.
    GitPasswordInUrl,
    /// Both sides have commits of their own.
    GitDiverged,
    /// Another run of the same thing is not over yet.
    Busy,
    /// The server lacks what this needs.
    NotSupported,
    /// A changed configuration was refused by the program it is for.
    TestFailed,
}

impl ErrorCode {
    /// The code as it appears in serialised errors and in logs.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Internal => "internal",
            Self::InvalidInput => "invalid_input",
            Self::NotFound => "not_found",
            Self::Cancelled => "cancelled",
            Self::Timeout => "timeout",
            Self::LocalIo => "local_io",
            Self::VaultLocked => "vault_locked",
            Self::WrongPassword => "wrong_password",
            Self::VaultCorrupt => "vault_corrupt",
            Self::KeychainUnavailable => "keychain_unavailable",
            Self::Unreachable => "unreachable",
            Self::AuthFailed => "auth_failed",
            Self::HostKeyUnknown => "host_key_unknown",
            Self::HostKeyChanged => "host_key_changed",
            Self::Disconnected => "disconnected",
            Self::SudoRefused => "sudo_refused",
            Self::ServerReadOnly => "server_read_only",
            Self::Remote => "remote",
            Self::PermissionDenied => "permission_denied",
            Self::Exists => "exists",
            Self::FileChanged => "file_changed",
            Self::CannotTrash => "cannot_trash",
            Self::GitAuth => "git_auth",
            Self::GitOwnership => "git_ownership",
            Self::GitNotRepository => "git_not_repository",
            Self::GitLocalChanges => "git_local_changes",
            Self::GitConflict => "git_conflict",
            Self::GitPasswordInUrl => "git_password_in_url",
            Self::GitDiverged => "git_diverged",
            Self::Busy => "busy",
            Self::NotSupported => "not_supported",
            Self::TestFailed => "test_failed",
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// An error as the UI receives it: `{ code, message, hint, detail }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error)]
#[error("{message}")]
pub struct Error {
    /// What kind of failure this is.
    pub code: ErrorCode,
    /// One sentence for the user.
    pub message: String,
    /// What the user can do about it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// Technical detail, already free of secrets.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl Error {
    /// Creates an error with a code and a message.
    #[must_use]
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            hint: None,
            detail: None,
        }
    }

    /// Adds the sentence that tells the user what to do next.
    #[must_use]
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Adds technical detail. The caller guarantees it holds no secret.
    #[must_use]
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// A bug or unexpected state.
    #[must_use]
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Internal, message)
    }

    /// A rejected input value.
    #[must_use]
    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidInput, message)
    }
}

#[cfg(test)]
mod tests {
    use super::{Error, ErrorCode};

    #[test]
    fn serialises_to_the_shape_the_ui_expects() {
        let error = Error::new(ErrorCode::NotFound, "No such server.")
            .with_hint("It may have been deleted.")
            .with_detail("id=42");
        let json = serde_json::to_value(&error).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "code": "not_found",
                "message": "No such server.",
                "hint": "It may have been deleted.",
                "detail": "id=42",
            })
        );
    }

    #[test]
    fn leaves_out_empty_optional_parts() {
        let json = serde_json::to_value(Error::internal("Broken.")).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "code": "internal", "message": "Broken." })
        );
    }

    #[test]
    fn code_text_matches_its_serialised_form() {
        for code in [
            ErrorCode::Internal,
            ErrorCode::InvalidInput,
            ErrorCode::NotFound,
            ErrorCode::Cancelled,
            ErrorCode::Timeout,
            ErrorCode::LocalIo,
            ErrorCode::VaultLocked,
            ErrorCode::WrongPassword,
            ErrorCode::VaultCorrupt,
            ErrorCode::KeychainUnavailable,
            ErrorCode::Unreachable,
            ErrorCode::AuthFailed,
            ErrorCode::HostKeyUnknown,
            ErrorCode::HostKeyChanged,
            ErrorCode::Disconnected,
            ErrorCode::SudoRefused,
            ErrorCode::ServerReadOnly,
            ErrorCode::Remote,
            ErrorCode::PermissionDenied,
            ErrorCode::Exists,
            ErrorCode::FileChanged,
            ErrorCode::CannotTrash,
        ] {
            let json = serde_json::to_value(code).unwrap();
            assert_eq!(json, serde_json::Value::String(code.as_str().to_owned()));
        }
    }

    #[test]
    fn displays_the_message_only() {
        let error = Error::invalid_input("Port must be between 1 and 65535.").with_detail("got 0");
        assert_eq!(error.to_string(), "Port must be between 1 and 65535.");
    }
}
