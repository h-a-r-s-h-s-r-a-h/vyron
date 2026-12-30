//! Times when a server was overloaded, with what ran then, encrypted: command lines may hold
//! passwords.

use rusqlite::{OptionalExtension as _, Row, params};
use serde::{Deserialize, Serialize};

use super::runs::{parsed, word};
use super::{BlobKey, History, failed};
use crate::error::{Error, Result};
use crate::store::Metric;

const KEEP: u32 = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Warn,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Spike {
    pub id: i64,
    pub server: String,
    pub metric: Metric,
    /// The path of the disk.
    pub subject: String,
    pub level: Level,
    /// Seconds since 1970.
    pub time: i64,
    /// How long it lasted: nothing while it goes on, -1 when VYRON was closed before the end.
    pub seconds: Option<i64>,
    /// Percent, or the number of programs.
    pub peak: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SpikeProcess {
    pub pid: u32,
    pub user: String,
    pub cpu: f64,
    pub memory: f64,
    pub command: String,
}

/// What was going on when a spike began.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SpikeDetail {
    pub processes: Vec<SpikeProcess>,
    pub log: String,
}

fn read(row: &Row<'_>) -> rusqlite::Result<Spike> {
    Ok(Spike {
        id: row.get(0)?,
        server: row.get(1)?,
        metric: parsed(row, 2)?,
        subject: row.get(3)?,
        level: parsed(row, 4)?,
        time: row.get(5)?,
        seconds: row.get(6)?,
        peak: row.get(7)?,
    })
}

impl History {
    /// Stores a new spike and returns its number.
    pub(crate) fn add_spike(&self, spike: &Spike) -> Result<i64> {
        let connection = self.lock();
        connection
            .execute(
                "INSERT INTO spikes (server, metric, subject, level, time, seconds, peak)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    spike.server,
                    word(spike.metric)?,
                    spike.subject,
                    word(spike.level)?,
                    spike.time,
                    spike.seconds,
                    spike.peak
                ],
            )
            .map_err(failed)?;
        let id = connection.last_insert_rowid();
        connection
            .execute(
                "DELETE FROM spikes WHERE server = ?1 AND id NOT IN
                 (SELECT id FROM spikes WHERE server = ?1 ORDER BY id DESC LIMIT ?2)",
                params![spike.server, KEEP],
            )
            .map_err(failed)?;
        Ok(id)
    }

    pub(crate) fn change_spike(&self, spike: &Spike) -> Result<()> {
        self.lock()
            .execute(
                "UPDATE spikes SET level = ?2, seconds = ?3, peak = ?4 WHERE id = ?1",
                params![spike.id, word(spike.level)?, spike.seconds, spike.peak],
            )
            .map_err(failed)?;
        Ok(())
    }

    pub(crate) fn describe_spike(
        &self,
        key: &BlobKey,
        id: i64,
        detail: &SpikeDetail,
    ) -> Result<()> {
        let text = serde_json::to_vec(detail)
            .map_err(|_| Error::internal("The spike could not be written."))?;
        self.lock()
            .execute(
                "UPDATE spikes SET detail = ?2 WHERE id = ?1",
                params![id, key.seal(&text)?],
            )
            .map_err(failed)?;
        Ok(())
    }

    /// What goes on now, on all servers.
    pub(crate) fn open_spikes(&self) -> Result<Vec<Spike>> {
        self.lock()
            .prepare_cached(
                "SELECT id, server, metric, subject, level, time, seconds, peak FROM spikes
                 WHERE seconds IS NULL ORDER BY id DESC",
            )
            .and_then(|mut statement| statement.query_map([], read).and_then(Iterator::collect))
            .map_err(failed)
    }

    /// Newest first.
    pub(crate) fn spikes(&self, server: &str, limit: u32) -> Result<Vec<Spike>> {
        self.lock()
            .prepare_cached(
                "SELECT id, server, metric, subject, level, time, seconds, peak FROM spikes
                 WHERE server = ?1 ORDER BY id DESC LIMIT ?2",
            )
            .and_then(|mut statement| {
                statement
                    .query_map(params![server, limit], read)
                    .and_then(Iterator::collect)
            })
            .map_err(failed)
    }

    pub(crate) fn spike_detail(
        &self,
        key: &BlobKey,
        server: &str,
        id: i64,
    ) -> Result<Option<SpikeDetail>> {
        let sealed: Option<Vec<u8>> = self
            .lock()
            .query_row(
                "SELECT detail FROM spikes WHERE server = ?1 AND id = ?2",
                params![server, id],
                |row| row.get(0),
            )
            .optional()
            .map_err(failed)?
            .flatten();
        sealed
            .map(|sealed| {
                serde_json::from_slice(&key.open(&sealed)?)
                    .map_err(|_| Error::internal("This saved spike could not be read."))
            })
            .transpose()
    }

    pub(crate) fn clear_spikes(&self, server: &str) -> Result<()> {
        self.lock()
            .execute("DELETE FROM spikes WHERE server = ?1", [server])
            .map_err(failed)?;
        Ok(())
    }
}
