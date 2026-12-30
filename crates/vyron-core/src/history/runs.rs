//! What projects ran, with the output, encrypted.

use rusqlite::{OptionalExtension as _, Row, params};
use serde::{Deserialize, Serialize};

use super::{BlobKey, History, failed};
use crate::error::{Error, Result};

/// Entries without output that stay, so that older versions can still be reached.
const KEEP_ENTRIES: u32 = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunKind {
    Deploy,
    Command,
    Rollback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunState {
    /// A step that has not started, or was never reached.
    Waiting,
    Running,
    Done,
    /// A step that failed but was allowed to.
    Warned,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunStep {
    pub name: String,
    pub state: RunState,
    pub millis: i64,
    pub exit: Option<i32>,
    /// Why it failed, when it was not simply the exit status.
    pub message: Option<String>,
}

/// One run of a command or a deploy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Run {
    /// 0 while it runs.
    pub id: i64,
    pub project: String,
    pub server: String,
    pub kind: RunKind,
    pub title: String,
    /// The login on the server.
    pub user: String,
    /// Seconds since 1970.
    pub time: i64,
    pub millis: i64,
    pub state: RunState,
    /// The commit before and after.
    pub before: Option<String>,
    pub after: Option<String>,
    pub steps: Vec<RunStep>,
    pub has_output: bool,
}

/// Enums as the word they have in JSON.
pub(super) fn word(value: impl Serialize) -> Result<String> {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(word)) => Ok(word),
        _ => Err(Error::internal("The run could not be written.")),
    }
}

pub(super) fn parsed<T: serde::de::DeserializeOwned>(
    row: &Row<'_>,
    index: usize,
) -> rusqlite::Result<T> {
    let text: String = row.get(index)?;
    serde_json::from_str(&text)
        .or_else(|_| serde_json::from_value(serde_json::Value::String(text)))
        .map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                index,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })
}

fn read(row: &Row<'_>) -> rusqlite::Result<Run> {
    Ok(Run {
        id: row.get(0)?,
        project: row.get(1)?,
        server: row.get(2)?,
        kind: parsed(row, 3)?,
        title: row.get(4)?,
        user: row.get(5)?,
        time: row.get(6)?,
        millis: row.get(7)?,
        state: parsed(row, 8)?,
        before: row.get(9)?,
        after: row.get(10)?,
        steps: parsed(row, 11)?,
        has_output: row.get(12)?,
    })
}

const COLUMNS: &str = "id, project, server, kind, title, user, time, millis, state, \
                       before_commit, after_commit, steps, output IS NOT NULL";

impl History {
    /// Stores a run with the output of each step. Of older runs only `keep` keep their output.
    pub(crate) fn add_run(
        &self,
        key: &BlobKey,
        run: &Run,
        output: &[String],
        keep: u32,
    ) -> Result<i64> {
        let json = |value| {
            serde_json::to_string(value)
                .map_err(|_| Error::internal("The run could not be written."))
        };
        let steps =
            serde_json::to_string(&run.steps).map_err(|_| Error::internal("No steps written."))?;
        let sealed = key.seal(json(output)?.as_bytes())?;
        let connection = self.lock();
        connection
            .execute(
                "INSERT INTO runs (project, server, kind, title, user, time, millis, state,
                                   before_commit, after_commit, steps, output)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    run.project,
                    run.server,
                    word(run.kind)?,
                    run.title,
                    run.user,
                    run.time,
                    run.millis,
                    word(run.state)?,
                    run.before,
                    run.after,
                    steps,
                    sealed
                ],
            )
            .map_err(failed)?;
        let id = connection.last_insert_rowid();
        for (statement, count) in [
            (
                "UPDATE runs SET output = NULL WHERE project = ?1 AND output IS NOT NULL AND id NOT IN
                 (SELECT id FROM runs WHERE project = ?1 ORDER BY id DESC LIMIT ?2)",
                keep,
            ),
            (
                "DELETE FROM runs WHERE project = ?1 AND id NOT IN
                 (SELECT id FROM runs WHERE project = ?1 ORDER BY id DESC LIMIT ?2)",
                KEEP_ENTRIES,
            ),
        ] {
            connection
                .execute(statement, params![run.project, count])
                .map_err(failed)?;
        }
        Ok(id)
    }

    /// Newest first.
    pub(crate) fn runs(&self, project: &str, limit: u32) -> Result<Vec<Run>> {
        self.lock()
            .prepare_cached(&format!(
                "SELECT {COLUMNS} FROM runs WHERE project = ?1 ORDER BY id DESC LIMIT ?2"
            ))
            .and_then(|mut statement| {
                statement
                    .query_map(params![project, limit], read)
                    .and_then(Iterator::collect)
            })
            .map_err(failed)
    }

    /// The newest run of every project.
    pub(crate) fn last_runs(&self) -> Result<Vec<Run>> {
        self.lock()
            .prepare_cached(&format!(
                "SELECT {COLUMNS} FROM runs WHERE id IN (SELECT max(id) FROM runs GROUP BY project)"
            ))
            .and_then(|mut statement| statement.query_map([], read).and_then(Iterator::collect))
            .map_err(failed)
    }

    /// What each step printed; nothing when it was cleared.
    pub(crate) fn run_output(
        &self,
        key: &BlobKey,
        project: &str,
        id: i64,
    ) -> Result<Option<Vec<String>>> {
        let sealed: Option<Vec<u8>> = self
            .lock()
            .query_row(
                "SELECT output FROM runs WHERE project = ?1 AND id = ?2",
                params![project, id],
                |row| row.get(0),
            )
            .optional()
            .map_err(failed)?
            .flatten();
        sealed
            .map(|sealed| {
                serde_json::from_slice(&key.open(&sealed)?)
                    .map_err(|_| Error::internal("The saved output is damaged."))
            })
            .transpose()
    }

    /// Forgets the output of all runs of a project, or with `all` the runs themselves.
    pub(crate) fn clear_runs(&self, project: &str, all: bool) -> Result<()> {
        let statement = if all {
            "DELETE FROM runs WHERE project = ?1"
        } else {
            "UPDATE runs SET output = NULL WHERE project = ?1"
        };
        self.lock().execute(statement, [project]).map_err(failed)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_output_is_forgotten_but_the_run_stays() {
        let history = History::in_memory().unwrap();
        let key = BlobKey::from_secret(&BlobKey::generate().unwrap()).unwrap();
        let mut run = Run {
            id: 0,
            project: "p".into(),
            server: "s".into(),
            kind: RunKind::Deploy,
            title: "Deploy".into(),
            user: "u".into(),
            time: 1,
            millis: 2,
            state: RunState::Failed,
            before: Some("a".into()),
            after: None,
            steps: vec![RunStep {
                name: "Pull".into(),
                state: RunState::Failed,
                millis: 1,
                exit: Some(1),
                message: None,
            }],
            has_output: true,
        };
        for number in 0..4 {
            run.title = format!("Deploy {number}");
            run.id = history
                .add_run(&key, &run, &[format!("said {number}")], 2)
                .unwrap();
        }
        let runs = history.runs("p", 10).unwrap();
        assert_eq!(runs[0], run);
        let with: Vec<bool> = runs.iter().map(|run| run.has_output).collect();
        assert_eq!(with, [true, true, false, false]);
        assert_eq!(
            history.run_output(&key, "p", run.id).unwrap().unwrap(),
            ["said 3"]
        );
        assert!(history.run_output(&key, "other", run.id).unwrap().is_none());
        assert_eq!(history.last_runs().unwrap(), [run]);
        history.clear_runs("p", true).unwrap();
        assert!(history.runs("p", 10).unwrap().is_empty());
    }
}
