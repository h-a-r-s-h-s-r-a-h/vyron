//! Asks a web address, from the server itself, whether the project works.

use std::time::Duration;

use tokio_util::sync::CancellationToken;

use crate::core::Session;
use crate::error::{Error, ErrorCode, Result};
use crate::ssh::Script;
use crate::store::Health;

const PAUSE: Duration = Duration::from_secs(2);

/// Redirects are not followed: the status the user expects is the one of this address.
fn script(health: &Health) -> Result<Script> {
    Ok(Script::default()
        .set("url", &health.url)?
        .text("limit=")
        .number(health.timeout_seconds)
        .text(
            r#"
if command -v curl >/dev/null 2>&1; then
  curl -sS -g -i --max-time "$limit" -- "$url"
elif command -v wget >/dev/null 2>&1; then
  wget -S -T "$limit" -O - "$url"
else echo 'The server has neither curl nor wget.' >&2; exit 90; fi"#,
        ))
}

/// The status and what follows the headers. `curl` prints both; `wget` prints the headers to
/// the error output.
fn answer(out: &str, err: &str) -> Option<(u16, String)> {
    let status = |line: &str| line.split_whitespace().nth(1)?.parse::<u16>().ok();
    if !out.starts_with("HTTP/") {
        let line = err
            .lines()
            .map(str::trim)
            .find(|line| line.starts_with("HTTP/"))?;
        return Some((status(line)?, out.to_owned()));
    }
    let mut rest = out;
    loop {
        let (head, body) = rest
            .split_once("\r\n\r\n")
            .or_else(|| rest.split_once("\n\n"))
            .unwrap_or((rest, ""));
        let found = status(head.lines().next()?)?;
        // “Early hints” come before the real answer.
        if found >= 200 || body.is_empty() {
            return Some((found, body.to_owned()));
        }
        rest = body;
    }
}

/// Why the answer is not the expected one.
fn problem(health: &Health, found: Option<&(u16, String)>, err: &str) -> Option<String> {
    match found {
        None => Some(err.trim().lines().last().unwrap_or("no answer").to_owned()),
        Some((status, _)) if *status != health.status => {
            Some(format!("status {status} instead of {}", health.status))
        }
        Some((_, body)) if !body.contains(&health.text) => {
            Some(format!("the answer does not contain \"{}\"", health.text))
        }
        Some(_) => None,
    }
}

pub(super) async fn check(
    session: &Session,
    health: &Health,
    cancel: &CancellationToken,
    say: impl Fn(String),
) -> Result<()> {
    let pause = |time: Duration| async move {
        tokio::select! {
            () = tokio::time::sleep(time) => Ok(()),
            () = cancel.cancelled() => Err(Error::new(ErrorCode::Cancelled, "Cancelled.")),
        }
    };
    if health.wait_seconds > 0 {
        say(format!("Waiting {} s for the start.", health.wait_seconds));
        pause(Duration::from_secs(health.wait_seconds.into())).await?;
    }
    let mut last = String::new();
    for attempt in 1..=health.attempts {
        if attempt > 1 {
            pause(PAUSE).await?;
        }
        let output = session
            .job("Check the health", script(health)?)
            .limit(u64::from(health.timeout_seconds) + 10)
            .cancel(cancel)
            .output()
            .await?;
        let (out, err) = (
            String::from_utf8_lossy(&output.out),
            String::from_utf8_lossy(&output.err),
        );
        let found = answer(&out, &err);
        match problem(health, found.as_ref(), &err) {
            None => {
                say(format!("{} answered with {}.", health.url, health.status));
                return Ok(());
            }
            Some(problem) => {
                say(format!(
                    "Attempt {attempt} of {}: {problem}",
                    health.attempts
                ));
                last = problem;
            }
        }
    }
    Err(Error::new(ErrorCode::Remote, "The health check failed.")
        .with_hint(format!("{}: {last}", health.url)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_of_both_programs_are_read() {
        let hints = "HTTP/2 103 \r\nlink: x\r\n\r\nHTTP/2 200 \r\na: b\r\n\r\nall good";
        assert_eq!(answer(hints, ""), Some((200, "all good".into())));
        assert_eq!(answer("HTTP/1.0 502 Bad\r\n\r\n", "").unwrap().0, 502);
        let busybox = "Connecting to x\n  HTTP/1.1 200 OK\n  Server: y\n";
        assert_eq!(answer("fine", busybox), Some((200, "fine".into())));
        assert_eq!(answer("", "wget: can't connect"), None);
        let health = Health {
            url: "http://x/".into(),
            status: 200,
            text: "good".into(),
            wait_seconds: 0,
            timeout_seconds: 1,
            attempts: 1,
        };
        assert!(problem(&health, Some(&(200, "all good".into())), "").is_none());
        assert!(problem(&health, Some(&(200, "bad".into())), "").is_some());
        assert_eq!(problem(&health, None, "a\nrefused\n").unwrap(), "refused");
    }
}
