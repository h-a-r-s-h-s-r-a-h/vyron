//! Compares the names in an env file with those in its example. Values never leave the core.

use serde::Serialize;

use super::Project;
use crate::core::Session;
use crate::error::{Error, ErrorCode, Result};
use crate::files::RemotePath;
use crate::ssh::Script;

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub(super) struct Comparison {
    /// Full path of the example; nothing when there is none.
    example: Option<String>,
    /// In the example but not in the env file.
    missing: Vec<String>,
    /// In the env file but not in the example.
    extra: Vec<String>,
}

fn names(text: &str) -> Vec<&str> {
    let mut names = Vec::new();
    let mut open: Option<char> = None;
    for line in text.lines() {
        if let Some(quote) = open {
            if line.contains(quote) {
                open = None;
            }
            continue;
        }
        let line = line.trim();
        let line = line.strip_prefix("export ").unwrap_or(line);
        let Some((name, value)) = line.split_once('=').filter(|_| !line.starts_with('#')) else {
            continue;
        };
        let name = name.trim();
        if !name.is_empty() && !names.contains(&name) {
            names.push(name);
        }
        // A quoted value can go on over several lines.
        open = value
            .trim_start()
            .chars()
            .next()
            .filter(|c| matches!(c, '"' | '\'' | '`'))
            .filter(|quote| value.trim_start()[1..].matches(*quote).count() == 0);
    }
    names
}

fn compare(env: &str, example: &str) -> (Vec<String>, Vec<String>) {
    let (have, want) = (names(env), names(example));
    let only = |of: &[&str], other: &[&str]| {
        of.iter()
            .filter(|name| !other.contains(name))
            .map(|name| (*name).to_owned())
            .collect()
    };
    (only(&want, &have), only(&have, &want))
}

pub(super) async fn check(session: &Session, project: &Project) -> Result<Comparison> {
    let Some(file) = project.env_files.first() else {
        return Ok(Comparison::default());
    };
    let path = RemotePath::from_text(&project.place(file));
    path.check()?;
    let script = Script::default().set("env", path.bytes())?.text(
        r#"[ -r "$env" ] || { echo 'cannot read the env file' >&2; exit 3; }
folder=$(dirname -- "$env")
for example in "$env.example" "$env.sample" "$env.dist" "$folder/.env.example" "$folder/.env.sample" "$folder/env.example"; do
  if [ -r "$example" ] && [ "$example" != "$env" ]; then
    printf '%s\0' "$example"
    head -c 1000000 -- "$env"
    printf '\0'
    head -c 1000000 -- "$example"
    exit 0
  fi
done"#,
    );
    let output = session
        .job("Compare the env file with its example", script)
        .repeated()
        .output()
        .await?;
    if !output.exit.is_success() {
        return Err(Error::new(
            ErrorCode::NotFound,
            "The env file could not be read.",
        ));
    }
    let mut parts = output.out.splitn(3, |byte| *byte == 0);
    let (Some(example), Some(env), Some(wanted)) = (parts.next(), parts.next(), parts.next())
    else {
        return Ok(Comparison::default());
    };
    let (missing, extra) = compare(
        &String::from_utf8_lossy(env),
        &String::from_utf8_lossy(wanted),
    );
    Ok(Comparison {
        example: Some(RemotePath::from_bytes(example).to_text()),
        missing,
        extra,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_compared_and_long_values_skipped() {
        let env = "# A=1\nAPP=x\nexport PORT = 3\nKEY=\"-----BEGIN\nNOT=this\nEND\"\nOLD='a=b'\n";
        let example = "APP=\nPORT=\nKEY=\nNEW=\n";
        let (missing, extra) = compare(env, example);
        assert_eq!(missing, ["NEW"]);
        assert_eq!(extra, ["OLD"]);
    }
}
