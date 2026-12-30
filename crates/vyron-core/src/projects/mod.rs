//! Projects: their commands, deploys and history.

mod detect;
mod env;
mod health;
mod run;

use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json as object};

pub(crate) use run::{RunRequest, Runner};

use crate::core::{Session, json};
use crate::error::{Error, ErrorCode, Result};
use crate::files::RemotePath;
use crate::history::{Run, RunKind, RunState};
use crate::store::Project;

/// A project of this server.
fn find(session: &Session, id: &str) -> Result<Project> {
    let server = session.id();
    session
        .core
        .data(|data| {
            data.projects
                .iter()
                .find(|project| project.id == id && project.server == server)
                .cloned()
        })?
        .ok_or_else(|| Error::new(ErrorCode::NotFound, "This project no longer exists."))
}

/// The commit before the deploy that brought the current version, and that deploy.
/// `runs` is sorted from new to old.
fn rollback_target(runs: &[Run]) -> Option<(String, i64)> {
    let current = runs.iter().find_map(|run| run.after.as_ref())?;
    runs.iter()
        .filter(|run| run.kind == RunKind::Deploy && run.state == RunState::Done)
        .find(|run| run.after.as_ref() == Some(current) && run.before.as_ref() != Some(current))
        .and_then(|run| Some((run.before.clone()?, run.id)))
}

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum Request {
    /// Proposes projects for a folder.
    Detect {
        path: RemotePath,
    },
    /// The history, and the commit a rollback would go to.
    Runs {
        project: String,
    },
    RunOutput {
        project: String,
        id: i64,
    },
    ClearRuns {
        project: String,
    },
    CheckEnv {
        project: String,
    },
}

impl crate::core::Request for Request {
    fn changes(&self) -> bool {
        false
    }

    async fn handle(self, session: &Arc<Session>) -> Result<Value> {
        let core = &session.core;
        match self {
            Self::Detect { path } => json(detect::detect(session, &path).await?),
            Self::Runs { project } => {
                let runs = core.history().runs(&find(session, &project)?.id, 200)?;
                let target = rollback_target(&runs).map(|(commit, _)| commit);
                Ok(object!({ "runs": json(runs)?, "rollback": target }))
            }
            Self::RunOutput { project, id } => {
                let project = find(session, &project)?;
                let key = core.blob_key()?;
                json(core.history().run_output(&key, &project.id, id)?)
            }
            Self::ClearRuns { project } => {
                let project = find(session, &project)?;
                json(core.history().clear_runs(&project.id, false)?)
            }
            Self::CheckEnv { project } => {
                json(env::check(session, &find(session, &project)?).await?)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(id: i64, kind: RunKind, state: RunState, before: &str, after: &str) -> Run {
        Run {
            id,
            project: "p".into(),
            server: "s".into(),
            kind,
            title: String::new(),
            user: String::new(),
            time: 0,
            millis: 0,
            state,
            before: Some(before.into()),
            after: Some(after.into()),
            steps: Vec::new(),
            has_output: false,
        }
    }

    #[test]
    fn rolling_back_goes_one_version_further_each_time() {
        use RunKind::{Deploy, Rollback};
        use RunState::{Done, Failed};
        let mut runs = vec![
            run(3, Deploy, Done, "c", "c"),
            run(2, Deploy, Done, "b", "c"),
            run(1, Deploy, Done, "a", "b"),
        ];
        assert_eq!(rollback_target(&runs), Some(("b".into(), 2)));
        runs.insert(0, run(4, Rollback, Done, "c", "b"));
        assert_eq!(rollback_target(&runs), Some(("a".into(), 1)));
        runs.insert(0, run(5, Rollback, Done, "b", "a"));
        assert_eq!(rollback_target(&runs), None);
        // A failed deploy that already pulled: back to before the last good one needs a good one.
        assert_eq!(rollback_target(&[run(1, Deploy, Failed, "a", "b")]), None);
    }
}
