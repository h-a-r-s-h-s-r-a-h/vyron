//! `history.sqlite`: what VYRON did. Holds no secret in clear text: commands are redacted before
//! they come here, and larger content is encrypted by the caller.

mod blob;
mod runs;
mod spikes;

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, params};
use serde::Serialize;

use crate::error::{Error, ErrorCode, Result};

pub(crate) use blob::BlobKey;
pub use runs::{Run, RunKind, RunState, RunStep};
pub use spikes::{Level, Spike, SpikeDetail, SpikeProcess};

/// Each entry brings the file one version further. Never change one that was released.
const MIGRATIONS: &[&str] = &[
    "CREATE TABLE activity (
        id INTEGER PRIMARY KEY, time INTEGER NOT NULL, server TEXT NOT NULL, name TEXT NOT NULL,
        action TEXT NOT NULL, command TEXT NOT NULL, exit INTEGER, millis INTEGER NOT NULL);
    CREATE INDEX activity_time ON activity (time);",
    "CREATE TABLE file_versions (
        id INTEGER PRIMARY KEY, server TEXT NOT NULL, path TEXT NOT NULL, time INTEGER NOT NULL,
        size INTEGER NOT NULL, content BLOB NOT NULL);
    CREATE INDEX file_versions_path ON file_versions (server, path);",
    "CREATE TABLE runs (
        id INTEGER PRIMARY KEY, project TEXT NOT NULL, server TEXT NOT NULL, kind TEXT NOT NULL,
        title TEXT NOT NULL, user TEXT NOT NULL, time INTEGER NOT NULL, millis INTEGER NOT NULL,
        state TEXT NOT NULL, before_commit TEXT, after_commit TEXT, steps TEXT NOT NULL, output BLOB);
    CREATE INDEX runs_project ON runs (project, id);",
    "CREATE TABLE spikes (
        id INTEGER PRIMARY KEY, server TEXT NOT NULL, metric TEXT NOT NULL, subject TEXT NOT NULL,
        level TEXT NOT NULL, time INTEGER NOT NULL, seconds INTEGER, peak REAL NOT NULL, detail BLOB);
    CREATE INDEX spikes_server ON spikes (server, id);",
];

/// Older activity is removed at the start.
const KEEP_ACTIVITY_ROWS: i64 = 50_000;

#[derive(Debug)]
pub struct History(Mutex<Connection>);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Activity {
    pub id: i64,
    /// Seconds since 1970.
    pub time: i64,
    pub server: String,
    /// Name of the server at that time.
    pub name: String,
    pub action: String,
    pub command: String,
    /// Nothing when the action did not finish.
    pub exit: Option<i32>,
    pub millis: i64,
}

/// Seconds since 1970.
#[must_use]
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| i64::try_from(elapsed.as_secs()).unwrap_or(0))
}

#[allow(clippy::needless_pass_by_value, reason = "used as a map_err function")]
pub(crate) fn failed(error: rusqlite::Error) -> Error {
    Error::new(ErrorCode::LocalIo, "The history file could not be used.")
        .with_detail(error.to_string())
}

impl History {
    /// # Errors
    /// When the file cannot be opened or was written by a newer version.
    pub fn open(folder: &Path) -> Result<Self> {
        std::fs::create_dir_all(folder).map_err(|error| {
            Error::new(ErrorCode::LocalIo, "The data folder could not be created.")
                .with_detail(error.to_string())
        })?;
        let path = folder.join("history.sqlite");
        let connection = Connection::open(&path).map_err(failed)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
        Self::prepare(connection)
    }

    /// A history that is forgotten at the end, for when the file cannot be used.
    ///
    /// # Errors
    /// When there is no memory for it.
    pub fn in_memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory().map_err(failed)?)
    }

    fn prepare(connection: Connection) -> Result<Self> {
        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(failed)?;
        let version = usize::try_from(version).unwrap_or(0);
        if version > MIGRATIONS.len() {
            return Err(Error::new(
                ErrorCode::LocalIo,
                "The history was written by a newer version of VYRON.",
            ));
        }
        for (index, migration) in MIGRATIONS.iter().enumerate().skip(version) {
            connection
                .execute_batch(&format!(
                    "BEGIN; {migration} PRAGMA user_version = {}; COMMIT;",
                    index + 1
                ))
                .map_err(failed)?;
        }
        connection
            .execute(
                "DELETE FROM activity WHERE id <= (SELECT max(id) FROM activity) - ?1",
                [KEEP_ACTIVITY_ROWS],
            )
            .map_err(failed)?;
        // Nobody saw how these ended.
        connection
            .execute("UPDATE spikes SET seconds = -1 WHERE seconds IS NULL", [])
            .map_err(failed)?;
        Ok(Self(Mutex::new(connection)))
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// # Errors
    /// When the file cannot be written.
    pub fn add_activity(&self, entry: &Activity) -> Result<()> {
        self.lock()
            .execute(
                "INSERT INTO activity (time, server, name, action, command, exit, millis)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    entry.time,
                    entry.server,
                    entry.name,
                    entry.action,
                    entry.command,
                    entry.exit,
                    entry.millis
                ],
            )
            .map_err(failed)?;
        Ok(())
    }

    /// Newest first. `before` is the id of the last entry already shown.
    ///
    /// # Errors
    /// When the file cannot be read.
    pub fn activity(
        &self,
        server: Option<&str>,
        text: &str,
        before: Option<i64>,
        limit: u32,
    ) -> Result<Vec<Activity>> {
        let connection = self.lock();
        let mut statement = connection
            .prepare_cached(
                "SELECT id, time, server, name, action, command, exit, millis FROM activity
                 WHERE (?1 IS NULL OR server = ?1) AND (?2 IS NULL OR id < ?2)
                   AND (instr(lower(action), lower(?3)) OR instr(lower(command), lower(?3))
                        OR instr(lower(name), lower(?3)))
                 ORDER BY id DESC LIMIT ?4",
            )
            .map_err(failed)?;
        statement
            .query_map(params![server, before, text, limit], |row| {
                Ok(Activity {
                    id: row.get(0)?,
                    time: row.get(1)?,
                    server: row.get(2)?,
                    name: row.get(3)?,
                    action: row.get(4)?,
                    command: row.get(5)?,
                    exit: row.get(6)?,
                    millis: row.get(7)?,
                })
            })
            .and_then(Iterator::collect)
            .map_err(failed)
    }

    /// # Errors
    /// When the file cannot be written.
    pub fn clear_activity(&self) -> Result<()> {
        self.lock()
            .execute("DELETE FROM activity", [])
            .map_err(failed)?;
        Ok(())
    }
}

/// How many earlier versions of a file are kept.
const KEEP_VERSIONS: i64 = 20;

/// An earlier version of a file, without its content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileVersion {
    pub id: i64,
    pub time: i64,
    pub size: i64,
}

impl History {
    /// Keeps a version of a file, encrypted, and forgets the oldest ones.
    pub(crate) fn add_version(
        &self,
        key: &BlobKey,
        server: &str,
        path: &str,
        content: &[u8],
    ) -> Result<()> {
        let sealed = key.seal(content)?;
        let connection = self.lock();
        connection
            .execute(
                "INSERT INTO file_versions (server, path, time, size, content)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    server,
                    path,
                    now(),
                    i64::try_from(content.len()).unwrap_or(i64::MAX),
                    sealed
                ],
            )
            .and_then(|_| {
                connection.execute(
                    "DELETE FROM file_versions WHERE server = ?1 AND path = ?2 AND id NOT IN
                     (SELECT id FROM file_versions WHERE server = ?1 AND path = ?2
                      ORDER BY id DESC LIMIT ?3)",
                    params![server, path, KEEP_VERSIONS],
                )
            })
            .map_err(failed)?;
        Ok(())
    }

    pub(crate) fn versions(&self, server: &str, path: &str) -> Result<Vec<FileVersion>> {
        self.lock()
            .prepare_cached(
                "SELECT id, time, size FROM file_versions WHERE server = ?1 AND path = ?2
                 ORDER BY id DESC",
            )
            .and_then(|mut statement| {
                statement
                    .query_map(params![server, path], |row| {
                        Ok(FileVersion {
                            id: row.get(0)?,
                            time: row.get(1)?,
                            size: row.get(2)?,
                        })
                    })
                    .and_then(Iterator::collect)
            })
            .map_err(failed)
    }

    pub(crate) fn version(&self, key: &BlobKey, server: &str, id: i64) -> Result<Vec<u8>> {
        let sealed: Vec<u8> = self
            .lock()
            .query_row(
                "SELECT content FROM file_versions WHERE server = ?1 AND id = ?2",
                params![server, id],
                |row| row.get(0),
            )
            .map_err(failed)?;
        key.open(&sealed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(action: &str, command: &str) -> Activity {
        Activity {
            id: 0,
            time: 1,
            server: "a".into(),
            name: "web".into(),
            action: action.into(),
            command: command.into(),
            exit: Some(0),
            millis: 3,
        }
    }

    #[test]
    fn activity_is_found_by_text_and_read_in_pages() {
        let folder = tempfile::tempdir().unwrap();
        let history = History::open(folder.path()).unwrap();
        for number in 0..5 {
            history
                .add_activity(&entry("Pull", &format!("git pull 100%_{number}")))
                .unwrap();
        }
        let first = history.activity(None, "", None, 2).unwrap();
        assert_eq!(first.len(), 2);
        let second = history.activity(None, "", Some(first[1].id), 10).unwrap();
        assert_eq!(second.len(), 3);
        // The characters that are special in a LIKE pattern are ordinary here.
        assert_eq!(history.activity(None, "%_3", None, 9).unwrap().len(), 1);
        assert!(history.activity(Some("b"), "", None, 9).unwrap().is_empty());
        drop(history);
        assert_eq!(
            History::open(folder.path())
                .unwrap()
                .activity(None, "PULL", None, 9)
                .unwrap()
                .len(),
            5
        );
    }
}
