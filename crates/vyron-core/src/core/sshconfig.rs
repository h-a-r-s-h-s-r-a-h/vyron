//! Reads `~/.ssh/config` for the import. Nothing is ever written there.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::{Error, ErrorCode, Result};
use crate::store::{Login, Server};

const MAX_INCLUDE_DEPTH: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Duplicate {
    /// Host, port and user are already saved.
    Same,
    /// The address is saved with another user.
    Address,
}

/// One server found in the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct Entry {
    pub alias: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub key_file: Option<PathBuf>,
    pub jump: Option<String>,
    pub duplicate: Option<Duplicate>,
}

/// `Host` patterns and the options below them.
type Block = (Vec<String>, Vec<(String, String)>);

/// `*` and `?`, as in `ssh_config`.
fn matches(pattern: &str, name: &str) -> bool {
    let (pattern, name): (Vec<char>, Vec<char>) =
        (pattern.chars().collect(), name.chars().collect());
    let (mut p, mut n, mut star) = (0, 0, None);
    while n < name.len() {
        if p < pattern.len() && pattern[p] == '*' {
            star = Some((p, n));
            p += 1;
        } else if p < pattern.len() && (pattern[p] == '?' || pattern[p] == name[n]) {
            (p, n) = (p + 1, n + 1);
        } else if let Some((at, from)) = star {
            star = Some((at, from + 1));
            (p, n) = (at + 1, from + 1);
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|c| *c == '*')
}

fn words(text: &str) -> Vec<String> {
    let (mut words, mut word, mut quoted, mut started) = (Vec::new(), String::new(), false, false);
    for c in text.chars() {
        match c {
            '"' => (quoted, started) = (!quoted, true),
            c if c.is_whitespace() && !quoted => {
                if started {
                    words.push(std::mem::take(&mut word));
                }
                started = false;
            }
            c => {
                word.push(c);
                started = true;
            }
        }
    }
    if started {
        words.push(word);
    }
    words
}

/// `Keyword value` or `Keyword=value`.
fn option(line: &str) -> Option<(String, String)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let end = line.find(|c: char| c.is_whitespace() || c == '=')?;
    let value = line[end..].trim_start();
    let value = value.strip_prefix('=').unwrap_or(value).trim();
    Some((line[..end].to_lowercase(), value.to_owned()))
}

pub(super) fn expand_home(path: &str, home: &Path) -> PathBuf {
    let path = path.replace("%d", &home.to_string_lossy());
    match path.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(path),
    }
}

/// Files that an `Include` names. Patterns are supported in the last part, as people use them.
fn included(pattern: &str, home: &Path) -> Vec<PathBuf> {
    let path = expand_home(pattern, home);
    let path = if path.is_absolute() {
        path
    } else {
        home.join(".ssh").join(path)
    };
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
        return Vec::new();
    };
    let name = name.to_string_lossy();
    if !name.contains(['*', '?']) {
        return vec![path];
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| matches(&name, &entry.file_name().to_string_lossy()))
        .map(|entry| entry.path())
        .collect();
    files.sort();
    files
}

fn collect(text: &str, home: &Path, depth: usize, blocks: &mut Vec<Block>) {
    for (name, value) in text.lines().filter_map(option) {
        match name.as_str() {
            "host" => blocks.push((words(&value), Vec::new())),
            // Conditions of `Match` cannot be checked here; its options apply to nothing.
            "match" => blocks.push((Vec::new(), Vec::new())),
            "include" if depth < MAX_INCLUDE_DEPTH => {
                for file in words(&value).iter().flat_map(|p| included(p, home)) {
                    if let Ok(text) = std::fs::read_to_string(file) {
                        collect(&text, home, depth + 1, blocks);
                    }
                }
            }
            _ => {
                if let Some((_, options)) = blocks.last_mut() {
                    options.push((name, value));
                }
            }
        }
    }
}

fn applies(patterns: &[String], alias: &str) -> bool {
    let negated = |p: &String| p.strip_prefix('!').is_some_and(|p| matches(p, alias));
    !patterns.iter().any(negated) && patterns.iter().any(|pattern| matches(pattern, alias))
}

pub(super) fn parse(text: &str, home: &Path, local_user: &str) -> Vec<Entry> {
    let mut blocks: Vec<Block> = vec![(vec!["*".to_owned()], Vec::new())];
    collect(text, home, 0, &mut blocks);
    let mut entries: Vec<Entry> = Vec::new();
    let aliases = blocks.iter().flat_map(|(patterns, _)| patterns);
    for alias in aliases.filter(|name| !name.contains(['*', '?', '!'])) {
        if entries.iter().any(|entry| entry.alias == *alias) {
            continue;
        }
        // The first value found counts, as in ssh itself.
        let get = |name: &str| {
            blocks
                .iter()
                .filter(|(patterns, _)| applies(patterns, alias))
                .flat_map(|(_, options)| options)
                .find(|(option, _)| option == name)
                .and_then(|(_, value)| words(value).into_iter().next())
        };
        let user = get("user").unwrap_or_else(|| local_user.to_owned());
        entries.push(Entry {
            alias: alias.clone(),
            host: get("hostname").map_or_else(|| alias.clone(), |host| host.replace("%h", alias)),
            port: get("port").and_then(|port| port.parse().ok()).unwrap_or(22),
            user,
            key_file: get("identityfile")
                .filter(|file| file != "none")
                .map(|file| expand_home(&file, home)),
            jump: get("proxyjump")
                .filter(|jump| jump != "none")
                // Several hops: the last one is next to the server.
                .and_then(|jump| jump.rsplit(',').next().map(str::to_owned)),
            duplicate: None,
        });
    }
    entries
}

/// Marks entries that are already saved.
pub(super) fn mark_duplicates(
    entries: &mut [Entry],
    servers: &[Server],
    username: impl Fn(&Login) -> Option<String>,
) {
    for entry in entries {
        for server in servers {
            if server.port == entry.port && server.host.eq_ignore_ascii_case(&entry.host) {
                if username(&server.login).as_deref() == Some(&entry.user) {
                    entry.duplicate = Some(Duplicate::Same);
                    break;
                }
                entry.duplicate = Some(Duplicate::Address);
            }
        }
    }
}

/// The user's own configuration.
pub(super) fn load(home: &Path) -> Result<Vec<Entry>> {
    let path = home.join(".ssh").join("config");
    let text = std::fs::read_to_string(&path).map_err(|error| {
        Error::new(
            ErrorCode::NotFound,
            "There is no SSH configuration to import.",
        )
        .with_hint(format!("VYRON looked for {}.", path.display()))
        .with_detail(error.to_string())
    })?;
    let user = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_default();
    Ok(parse(&text, home, &user))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_realistic_file_is_understood() {
        let home = tempfile::tempdir().unwrap();
        let ssh = home.path().join(".ssh");
        std::fs::create_dir_all(ssh.join("conf.d")).unwrap();
        std::fs::write(
            ssh.join("conf.d/a.conf"),
            "Host inner\n  HostName 10.0.0.5\n",
        )
        .unwrap();
        let text = "\
# comment
Include conf.d/*.conf
Host web web2
    HostName web.example.com
    User=deploy
    Port 2222
    IdentityFile \"~/.ssh/my key\"
Host db
    ProxyJump first,web
Host *.internal !x.internal
    User nobody
Match host web exec true
    User wrong
Host *
    User fallback
    Port 22
";
        let entries = parse(text, home.path(), "me");
        let names: Vec<&str> = entries.iter().map(|entry| entry.alias.as_str()).collect();
        assert_eq!(names, ["inner", "web", "web2", "db"]);
        let web = &entries[1];
        assert_eq!(
            (web.host.as_str(), web.port, web.user.as_str()),
            ("web.example.com", 2222, "deploy")
        );
        assert_eq!(web.key_file, Some(ssh.join("my key")));
        assert_eq!(entries[0].host, "10.0.0.5");
        assert_eq!(entries[0].user, "fallback");
        assert_eq!(entries[3].jump.as_deref(), Some("web"));
        assert_eq!(entries[3].host, "db");
    }

    #[test]
    fn patterns() {
        for (pattern, name, expected) in [
            ("*", "", true),
            ("a*c", "abbc", true),
            ("a*c", "abcd", false),
            ("a?c", "abc", true),
            ("*.x", "a.b.x", true),
        ] {
            assert_eq!(matches(pattern, name), expected, "{pattern} {name}");
        }
    }
}
