//! Running saved commands. Values are filled in as quoted words, so that none of them can
//! become a command.

use std::collections::HashMap;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Instant;

use serde::Deserialize;
use serde_json::Value;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::core::{Session, json};
use crate::error::{Error, Result};
use crate::files::RemotePath;
use crate::ssh::{Chunk, Exit, Input, Script, Shell, TerminalRun};
use crate::store::{Snippet, is_name};

/// Stands for the files that were chosen.
const FILES: &str = "files";

/// A snippet with what is filled in.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Open {
    snippet: Snippet,
    #[serde(default)]
    values: HashMap<String, String>,
    #[serde(default)]
    files: Vec<RemotePath>,
    #[serde(default = "size")]
    columns: u16,
    #[serde(default = "size")]
    rows: u16,
}

const fn size() -> u16 {
    80
}

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum Request {
    /// The command as it would run, to copy it or to type it into a terminal.
    Expand(Open),
}

#[derive(Debug, PartialEq, Eq)]
enum Part<'a> {
    Text(&'a str),
    /// Name and what stands there unless something else is given.
    Value(&'a str, Option<&'a str>),
}

/// Finds `{{name}}` and `{{name=default}}`. Anything else in braces stays as it is, for example
/// the `{{.Names}}` of Docker.
fn parts(script: &str) -> Vec<Part<'_>> {
    let mut found = Vec::new();
    let (mut start, mut from) = (0, 0);
    while let Some(open) = script[from..].find("{{").map(|place| place + from) {
        let Some(close) = script[open..].find("}}").map(|place| place + open) else {
            break;
        };
        let inside = &script[open + 2..close];
        let (name, default) = match inside.split_once('=') {
            Some((name, default)) => (name.trim(), Some(default.trim())),
            None => (inside.trim(), None),
        };
        if is_name(name) && !inside.contains('\n') {
            if open > start {
                found.push(Part::Text(&script[start..open]));
            }
            found.push(Part::Value(name, default));
            start = close + 2;
            from = start;
        } else {
            from = open + 2;
        }
    }
    if start < script.len() {
        found.push(Part::Text(&script[start..]));
    }
    found
}

/// Follows quotes through a script, as far as needed to know whether a place is inside them.
#[derive(Default)]
struct Quotes {
    open: Option<char>,
    escaped: bool,
    comment: bool,
    /// A `#` begins a comment only at the start of a word.
    after_space: bool,
}

impl Quotes {
    fn follow(&mut self, text: &str) {
        for c in text.chars() {
            if self.comment {
                self.comment = c != '\n';
                self.after_space = true;
            } else if self.escaped {
                self.escaped = false;
                self.after_space = false;
            } else {
                match (self.open, c) {
                    (Some(open), c) if c == open => self.open = None,
                    (None | Some('"'), '\\') => self.escaped = true,
                    (None, '\'' | '"') => self.open = Some(c),
                    (None, '#') if self.after_space => self.comment = true,
                    _ => {}
                }
                self.after_space = c.is_whitespace() || matches!(c, ';' | '(' | '&' | '|');
            }
        }
    }
}

/// A quoted word inside quotes would end them.
pub(crate) fn check(script: &str) -> Result<()> {
    let mut quotes = Quotes {
        after_space: true,
        ..Quotes::default()
    };
    for part in parts(script) {
        match part {
            Part::Text(text) => quotes.follow(text),
            Part::Value(name, _) if quotes.open.is_some() => {
                return Err(Error::invalid_input(format!(
                    "{{{{{name}}}}} stands inside quotes."
                ))
                .with_hint("Take the quotes away: VYRON quotes every value itself. To join text and a value, write them side by side: 'some text '{{name}}."));
            }
            Part::Value(..) => quotes.after_space = false,
        }
    }
    Ok(())
}

impl Open {
    fn script(&self, session: &Session) -> Result<Script> {
        self.expand(
            &session
                .server()
                .variables
                .iter()
                .map(|v| (&*v.name, &*v.value))
                .collect(),
        )
    }

    /// The command without `cd`.
    fn expand(&self, known: &HashMap<&str, &str>) -> Result<Script> {
        self.snippet.validate()?;
        let mut script = Script::default();
        for part in parts(&self.snippet.script) {
            script = match part {
                Part::Text(text) => script.then(&Script::written_by_user(text)),
                Part::Value(FILES, _) if !self.files.is_empty() => {
                    let mut words = Script::default();
                    for (index, file) in self.files.iter().enumerate() {
                        words = words.text(if index == 0 { "" } else { " " }).arg(file)?;
                    }
                    script.then(&words)
                }
                Part::Value(name, default) => {
                    let value = self
                        .values
                        .get(name)
                        .map(String::as_str)
                        .or_else(|| known.get(name).copied())
                        .or(default);
                    let value = value.ok_or_else(|| {
                        Error::invalid_input(if name == FILES {
                            "Choose files first: this snippet works on them.".to_owned()
                        } else {
                            format!("Fill in “{name}”.")
                        })
                    })?;
                    script.arg(value)?
                }
            };
        }
        Ok(script)
    }

    fn in_place(&self, script: Script) -> Result<Script> {
        let folder = self.snippet.folder.trim();
        if folder.is_empty() {
            return Ok(script);
        }
        script.in_folder(folder)
    }

    /// Runs it in the login shell of the user, or as root without a terminal.
    pub(crate) fn run(
        self,
        session: Arc<Session>,
        cancel: CancellationToken,
        input: mpsc::UnboundedReceiver<Input>,
    ) -> Result<(Running, mpsc::Receiver<Vec<u8>>)> {
        let script = self.in_place(self.script(&session)?)?;
        let live = session.live()?;
        let (output, from_server) = mpsc::channel::<Vec<u8>>(256);
        // The values stay out of the log; one of them may be a password.
        let shown = self.snippet.script.clone();
        let name = format!("Snippet {}", self.snippet.name);
        let run = async move {
            if self.snippet.root {
                return session
                    .job(&name, script)
                    .log_as(&shown)
                    .root(true)
                    .no_limit()
                    .cancel(&cancel)
                    .stream(|chunk| {
                        let (Chunk::Out(data) | Chunk::Err(data)) = chunk;
                        let _ = output.try_send(data.to_vec());
                    })
                    .await;
            }
            let started = Instant::now();
            let shell = session.server().shell;
            let exit = live
                .connection
                .run_in_terminal(TerminalRun {
                    script: &script,
                    shell: Shell::Login(&shell),
                    size: (self.columns, self.rows),
                    limit: None,
                    cancel: &cancel,
                    input,
                    output,
                })
                .await;
            let code = match &exit {
                Ok(Exit::Code(code)) => Some(*code),
                _ => None,
            };
            session.log(&name, &shown, code, started);
            exit
        };
        Ok((Box::pin(run), from_server))
    }
}

type Running = Pin<Box<dyn Future<Output = Result<Exit>> + Send>>;

impl crate::core::Request for Request {
    fn changes(&self) -> bool {
        false
    }

    async fn handle(self, session: &Arc<Session>) -> Result<Value> {
        let Self::Expand(open) = self;
        json(open.script(session)?.to_text().as_str())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn open(script: &str, values: &Value, files: &[&str]) -> Open {
        serde_json::from_value(json!({
            "snippet": { "id": "", "name": "x", "script": script },
            "values": values,
            "files": files,
        }))
        .unwrap()
    }

    fn text(open: &Open) -> Result<String> {
        let known = HashMap::from([("app", "/srv/my app")]);
        open.expand(&known)
            .map(|script| script.to_text().to_string())
    }

    #[test]
    fn values_become_words() {
        let script = "cd {{app}} && ./run {{ mode=fast }} {{who}} # it's {{who}}\ndocker ps --format '{{.Names}}'";
        let found = text(&open(script, &json!({ "who": "$(id); it's" }), &[])).unwrap();
        assert_eq!(
            found,
            "cd '/srv/my app' && ./run 'fast' '$(id); it'\\''s' # it's '$(id); it'\\''s'\ndocker ps --format '{{.Names}}'"
        );
        let found = text(&open("ls {{files}}", &json!({}), &["/a b", "/c"])).unwrap();
        assert_eq!(found, "ls '/a b' '/c'");
        // What was typed goes before what the server has.
        let found = text(&open("{{app}}", &json!({ "app": "" }), &[])).unwrap();
        assert_eq!(found, "''");
    }

    #[test]
    fn missing_values_and_quotes_are_refused() {
        for (script, said) in [
            ("echo {{who}}", "who"),
            ("ls {{files}}", "Choose files"),
            ("echo \"{{app}}\"", "inside quotes"),
            ("echo 'a' '{{app}}'", "inside quotes"),
        ] {
            let error = text(&open(script, &json!({}), &[])).unwrap_err();
            assert!(error.message.contains(said), "{script}: {}", error.message);
        }
        for fine in [
            "echo \"it's\" {{app}}",
            "# don't\n{{app}}",
            "echo \\' {{app}}",
            "a#' ' {{app}}",
        ] {
            assert!(text(&open(fine, &json!({}), &[])).is_ok(), "{fine}");
        }
    }
}
