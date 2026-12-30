//! Live values of a server: read by one script per tick, compared in here.

mod alerts;
mod facts;
mod read;
mod sample;

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::Value;

use crate::core::{Event, Session, json, take};
use crate::error::{Error, ErrorCode, Result};
use crate::history::{SpikeDetail, SpikeProcess, now};
use crate::processes;
use crate::ssh::Script;
use crate::store::Metric;
use alerts::{Alerts, Change};
use read::Reading;
use sample::Series;

pub(crate) use read::{Mount, number, sections};

/// Disks and states of programs are read this often.
const SLOW: Duration = Duration::from_secs(10);
/// Between the two readings the first sample needs.
const FIRST: Duration = Duration::from_millis(500);
/// Rates over a longer pause than this would hide what happens now.
const COLD: Duration = Duration::from_secs(90);
/// Spikes shown at once.
const SHOWN: u32 = 100;
/// Programs saved with a spike.
const TOP: usize = 5;

#[derive(Debug, Default)]
struct Inner {
    series: Series,
    alerts: Alerts,
    /// When the values and the slow values were read last.
    read: Option<Instant>,
    slow: Option<Instant>,
}

/// What a session remembers about its values.
#[derive(Debug, Default)]
pub(crate) struct State {
    /// One reading at a time.
    turn: tokio::sync::Mutex<()>,
    inner: std::sync::Mutex<Inner>,
}

async fn read(session: &Session) -> Result<Reading> {
    let slow = take(&session.metrics.inner)
        .slow
        .is_none_or(|last| last.elapsed() >= SLOW);
    let script = Script::new(include_str!("tick.sh"));
    let script = if slow {
        script.text(include_str!("slow.sh"))
    } else {
        script.text("true\n")
    };
    let text = session
        .job("Read live values", script)
        .repeated()
        .limit(20)
        .text()
        .await?;
    let mut inner = take(&session.metrics.inner);
    inner.read = Some(Instant::now());
    if slow {
        inner.slow = Some(Instant::now());
    }
    Reading::parse(&text).ok_or_else(|| {
        Error::new(
            ErrorCode::NotSupported,
            "This server does not offer live values.",
        )
        .with_hint("They come from /proc, which only Linux has.")
    })
}

/// The values of now.
async fn sample(session: &Arc<Session>) -> Result<Option<sample::Sample>> {
    let _turn = session.metrics.turn.lock().await;
    let warm = {
        let mut inner = take(&session.metrics.inner);
        if inner.read.is_none_or(|last| last.elapsed() > COLD) {
            inner.series.cool();
        }
        inner.series.is_warm()
    };
    if !warm {
        let reading = read(session).await?;
        take(&session.metrics.inner).series.add(reading, now());
        tokio::time::sleep(FIRST).await;
    }
    let reading = read(session).await?;
    let rules = session.core.data(|data| data.settings.alerts.clone())?;
    let (sample, changes) = {
        let mut inner = take(&session.metrics.inner);
        let Some(sample) = inner.series.add(reading, now()) else {
            // Asked again too soon, or the server was restarted.
            return Ok(inner.series.sample.clone());
        };
        let changes = inner.alerts.check(&session.id(), &sample, &rules);
        (sample, changes)
    };
    for change in changes {
        handle(session, change);
    }
    Ok(Some(sample))
}

/// Writes a change down and tells the interface. A history that cannot be written stops nothing.
fn handle(session: &Arc<Session>, change: Change) {
    let core = &session.core;
    match change {
        Change::Started(mut spike) => {
            spike.id = core.history().add_spike(&spike).unwrap_or(0);
            take(&session.metrics.inner).alerts.saved(&spike);
            core.emit(Event::Spike {
                spike: spike.clone(),
            });
            let session = session.clone();
            tokio::spawn(async move {
                let detail = look_around(&session, spike.metric).await;
                if let Ok(key) = session.core.blob_key() {
                    let _ = session
                        .core
                        .history()
                        .describe_spike(&key, spike.id, &detail);
                }
            });
        }
        Change::Worse(spike) | Change::Ended(spike) => {
            let _ = core.history().change_spike(&spike);
            core.emit(Event::Spike { spike });
        }
    }
}

/// What runs and what the system complains about at this moment.
async fn look_around(session: &Session, metric: Metric) -> SpikeDetail {
    let script = if metric == Metric::Killed {
        Script::new(
            "{ journalctl -q -k --no-pager -o short-iso -n 2000 2>/dev/null || dmesg 2>/dev/null; } \
             | grep -i 'killed process' | tail -n 5",
        )
    } else {
        Script::new(
            "if command -v journalctl >/dev/null 2>&1; then
  journalctl -q --no-pager -o short-iso -p warning --since '-3min' -n 20 2>/dev/null
else dmesg 2>/dev/null | tail -n 20; fi",
        )
    };
    let job = session
        .job("Look at an overloaded server", script)
        .limit(15)
        .output();
    let (log, programs) = tokio::join!(job, processes::list(session));
    let mut programs = programs.unwrap_or_default();
    let weight = |process: &processes::Process| match metric {
        Metric::Memory | Metric::Swap | Metric::Killed => process.memory,
        _ => process.cpu,
    };
    programs.sort_by(|a, b| weight(b).total_cmp(&weight(a)));
    programs.truncate(TOP);
    SpikeDetail {
        processes: programs
            .into_iter()
            .map(|process| SpikeProcess {
                pid: process.pid,
                command: session.core.redact(&process.command),
                user: process.user,
                cpu: process.cpu,
                memory: process.memory,
            })
            .collect(),
        log: log.map_or_else(
            |_| String::new(),
            |output| session.core.redact(&String::from_utf8_lossy(&output.out)),
        ),
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum Request {
    /// Reads the values of now.
    Sample,
    /// The last half hour, without asking the server.
    History,
    /// What changes rarely: addresses, users, updates, failed services.
    Facts,
    Spikes,
    Spike {
        id: i64,
    },
    ClearSpikes,
}

impl crate::core::Request for Request {
    fn changes(&self) -> bool {
        false
    }

    async fn handle(self, session: &Arc<Session>) -> Result<Value> {
        let history = session.core.history();
        match self {
            Self::Sample => json(sample(session).await?),
            Self::History => {
                let inner = take(&session.metrics.inner);
                json(serde_json::json!({
                    "points": inner.series.points,
                    "sample": inner.series.sample,
                }))
            }
            Self::Facts => json(facts::load(session).await?),
            Self::Spikes => json(history.spikes(&session.id(), SHOWN)?),
            Self::Spike { id } => {
                json(history.spike_detail(&session.core.blob_key()?, &session.id(), id)?)
            }
            Self::ClearSpikes => json(history.clear_spikes(&session.id())?),
        }
    }
}

#[cfg(test)]
mod tests;
