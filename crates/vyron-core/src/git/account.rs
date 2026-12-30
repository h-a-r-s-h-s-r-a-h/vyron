//! Using an account for exactly one git command, without a trace on the server.

use russh::keys::ssh_key::LineEnding;

use super::remote::Remote;
use crate::error::{Error, ErrorCode, Result};
use crate::secret::Secret;
use crate::ssh::{Script, read_key};
use crate::store::{GitAccount, GitAuth};

/// Refuses an account that belongs to another host than the remote.
pub fn check_host(account: &GitAccount, remote: &Remote) -> Result<()> {
    if remote.host.as_deref() == Some(account.host_name()) {
        if remote.has_password {
            // Git would use that password instead of the account.
            return Err(Error::new(
                ErrorCode::GitPasswordInUrl,
                "The address of the remote contains a password, which is saved on the server.",
            )
            .with_hint("Remove it from the address, then your account can be used."));
        }
        return Ok(());
    }
    Err(Error::new(
        ErrorCode::GitAuth,
        format!(
            "This account is for {}, but the repository is on {}.",
            account.host_name(),
            remote.host.as_deref().unwrap_or("the server itself")
        ),
    )
    .with_hint("Choose another account."))
}

/// The key without its passphrase, which nobody could type on the server.
pub fn plain_key(account: &GitAccount) -> Result<Option<Secret>> {
    let GitAuth::Key {
        private_key,
        passphrase,
    } = &account.auth
    else {
        return Ok(None);
    };
    let key = read_key(private_key, passphrase.as_ref())?;
    let text = key
        .to_openssh(LineEnding::LF)
        .map_err(|_| Error::internal("The key could not be prepared."))?;
    Ok(Some(Secret::new(text.as_str())))
}

/// Defines the shell function `git_net`: git for one command that talks to the host. The
/// credential exists only in that subshell, and is offered only to the host of the account.
pub fn define(account: Option<(&GitAccount, &Remote)>, key: Option<&Secret>) -> Result<Script> {
    let Some((account, remote)) = account else {
        return Ok(Script::new("git_net() { git \"$@\"; }\n"));
    };
    let host = &account.host;
    let name = account.host_name();
    match (&account.auth, key) {
        (GitAuth::Token { token }, _) => {
            let username = match account.username.as_str() {
                "" => "x-access-token",
                name => name,
            };
            // The empty helper forgets those of the server: nothing is read from or saved to
            // a credential store.
            let script = Script::new("git_net() (\nVYRON_GIT_USER=")
                .arg(username)?
                .text("\nVYRON_GIT_TOKEN=")
                .arg(token.expose())?
                .text("\nexport VYRON_GIT_USER VYRON_GIT_TOKEN\ngit -c credential.helper= -c ")
                .arg(format!(
                    "credential.https://{host}.helper=!f() {{ test \"$1\" = get && printf 'username=%s\\npassword=%s\\n' \"$VYRON_GIT_USER\" \"$VYRON_GIT_TOKEN\"; }}; f"
                ))?;
            rewrite(
                script,
                &format!("https://{host}/"),
                &[
                    remote.prefix.clone(),
                    format!("git@{name}:"),
                    format!("ssh://git@{name}/"),
                ],
            )
        }
        (GitAuth::Key { .. }, Some(key)) => {
            let script = Script::new(
            "key_folder=
for place in \"$XDG_RUNTIME_DIR\" /dev/shm /tmp; do
  [ -d \"$place\" ] && [ -w \"$place\" ] || continue
  key_folder=$(umask 077; mktemp -d \"$place/vyron.XXXXXX\") && break
done
[ -n \"$key_folder\" ] || { echo 'No folder for a temporary file.' >&2; exit 1; }
trap 'rm -rf -- \"$key_folder\"' EXIT
trap 'exit 1' INT TERM HUP
(umask 077; printf '%s\\n' ",
        )
        .arg(key.expose().trim_end())?
        .text(
            " > \"$key_folder/key\") || exit 1
git_net() (
GIT_SSH_COMMAND=\"ssh -i '$key_folder/key' -o IdentitiesOnly=yes -o IdentityAgent=none -o BatchMode=yes -o StrictHostKeyChecking=accept-new\"
export GIT_SSH_COMMAND
git",
        );
            // An address that already uses SSH keeps its user and port.
            let own = remote
                .prefix
                .starts_with("http")
                .then(|| remote.prefix.clone());
            rewrite(
                script,
                &format!("git@{name}:"),
                &[format!("https://{host}/"), own.unwrap_or_default()],
            )
        }
        (GitAuth::Key { .. }, None) => Err(Error::internal("The key was not prepared.")),
    }
}

/// Uses `to` instead of each address in `from`, for this command only. Background work of git
/// is switched off: it would keep the credential in its environment after the command.
fn rewrite(mut script: Script, to: &str, from: &[String]) -> Result<Script> {
    for prefix in from {
        if !prefix.is_empty() && prefix != to {
            script = script
                .text(" -c ")
                .arg(format!("url.{to}.insteadOf={prefix}"))?;
        }
    }
    Ok(script.text(" -c gc.auto=0 -c maintenance.auto=false \"$@\"\n)\n"))
}
