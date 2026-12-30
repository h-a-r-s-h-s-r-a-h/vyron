//! Addresses of remotes: which host they name, and whether they contain a password.

use serde::Serialize;

use crate::error::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Remote {
    /// The address without a password.
    pub url: String,
    /// The host without its port; `None` for a folder on the server itself.
    pub host: Option<String>,
    /// Everything before the path, as git compares it: `git@host:`, `ssh://git@host:22/`.
    #[serde(skip)]
    pub prefix: String,
    /// Somebody saved a password or token in the address.
    pub has_password: bool,
}

impl Remote {
    pub fn parse(url: &str) -> Self {
        let url = url.trim();
        if let Some((scheme, rest)) = url.split_once("://") {
            if scheme == "file" {
                return Self::plain(url, None);
            }
            let (authority, path) = match rest.find('/') {
                Some(at) => rest.split_at(at),
                None => (rest, ""),
            };
            let (login, address) = match authority.rsplit_once('@') {
                Some((login, address)) => (Some(login), address),
                None => (None, authority),
            };
            let host = address.split(':').next().unwrap_or_default().to_lowercase();
            // Over HTTPS also a lone name can be a token.
            let (name, has_password) = match login.map(|login| login.split_once(':')) {
                None => (String::new(), false),
                Some(Some((name, _))) => (format!("{name}@"), true),
                Some(None) => (format!("{}@", login.unwrap_or_default()), false),
            };
            return Self {
                url: format!("{scheme}://{name}{address}{path}"),
                host: (!host.is_empty()).then_some(host),
                prefix: format!("{scheme}://{name}{address}/"),
                has_password,
            };
        }
        // `git@host:path`; a slash before the colon means a folder.
        match url.split_once(':') {
            Some((before, _)) if !before.contains('/') => {
                let host = before.rsplit('@').next().unwrap_or_default().to_lowercase();
                Self {
                    prefix: format!("{before}:"),
                    ..Self::plain(url, Some(host))
                }
            }
            _ => Self::plain(url, None),
        }
    }

    fn plain(url: &str, host: Option<String>) -> Self {
        Self {
            url: url.to_owned(),
            host,
            prefix: String::new(),
            has_password: false,
        }
    }
}

/// Checks an address the user typed.
pub fn check_url(url: &str) -> Result<&str> {
    let url = url.trim();
    let remote = Remote::parse(url);
    let known = ["https://", "http://", "ssh://", "git://"]
        .iter()
        .any(|scheme| url.starts_with(scheme))
        || !url.contains("::") && !url.contains("://") && remote.host.is_some();
    if url.starts_with('-') || url.chars().any(char::is_control) || !known || remote.host.is_none()
    {
        return Err(Error::invalid_input("This is not the address of a repository.")
            .with_hint("Use a form like https://github.com/owner/name.git or git@github.com:owner/name.git."));
    }
    if remote.has_password {
        return Err(Error::invalid_input(
            "The address contains a password, which git would save on the server.",
        )
        .with_hint("Remove it from the address and add a git account in VYRON instead."));
    }
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_and_passwords() {
        for (url, host, clean, password) in [
            (
                "git@github.com:a/b.git",
                Some("github.com"),
                "git@github.com:a/b.git",
                false,
            ),
            (
                "ssh://git@Git.Example.com:2222/a",
                Some("git.example.com"),
                "ssh://git@Git.Example.com:2222/a",
                false,
            ),
            (
                "https://github.com/a/b",
                Some("github.com"),
                "https://github.com/a/b",
                false,
            ),
            (
                "https://me:tok@host.dev:8443/a",
                Some("host.dev"),
                "https://me@host.dev:8443/a",
                true,
            ),
            (
                "https://me@host.dev/a",
                Some("host.dev"),
                "https://me@host.dev/a",
                false,
            ),
            ("/srv/git/a.git", None, "/srv/git/a.git", false),
            ("file:///srv/a", None, "file:///srv/a", false),
        ] {
            let remote = Remote::parse(url);
            assert_eq!(remote.host.as_deref(), host, "{url}");
            assert!(host.is_none() || clean.starts_with(&remote.prefix));
            assert_eq!(
                (remote.url.as_str(), remote.has_password),
                (clean, password)
            );
        }
    }

    #[test]
    fn typed_addresses() {
        for good in ["https://a.b/c", "git@a.b:c/d.git", "ssh://git@a.b/c"] {
            assert!(check_url(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            "-x",
            "ext::sh -c id",
            "/etc",
            "--upload-pack=x",
            "https://a:b@c/d",
            "file:///x",
        ] {
            assert!(check_url(bad).is_err(), "{bad}");
        }
    }
}
