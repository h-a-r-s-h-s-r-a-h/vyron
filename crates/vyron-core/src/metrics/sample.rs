//! Turns two readings into numbers for people, and keeps the last half hour.

use std::collections::{BTreeMap, VecDeque};

use serde::Serialize;

use super::read::{Mount, Raid, Reading, Slow, is_virtual_card};

/// Half an hour at one sample per second.
const MAX_POINTS: usize = 1800;
const MAX_AGE: i64 = 30 * 60;
/// Counters change in steps, so a shorter time gives no rate worth showing.
const SHORTEST: f64 = 0.2;
/// Disk sizes kept for the forecast: one per minute for six hours.
const MAX_SIZES: usize = 360;
/// A forecast from less time than this is only noise.
const FORECAST_FROM: f64 = 600.0;
/// Further ahead than this it says nothing.
const FORECAST_TO: f64 = 24.0 * 14.0;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Cpu {
    /// Percent of all processors together.
    pub total: f64,
    pub user: f64,
    pub system: f64,
    pub waiting: f64,
    pub steal: f64,
    pub interrupts: f64,
    pub cores: Vec<f64>,
    pub running: u32,
    pub blocked: u32,
}

/// Bytes.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Memory {
    pub total: f64,
    pub used: f64,
    pub cached: f64,
    pub available: f64,
    pub percent: f64,
    pub swap_total: f64,
    pub swap_used: f64,
    pub swap_percent: f64,
    /// Per second.
    pub swap_in: f64,
    pub swap_out: f64,
    pub dirty: f64,
    pub committed: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DiskRate {
    pub name: String,
    pub read: f64,
    pub written: f64,
    pub busy: f64,
    /// Milliseconds per operation.
    pub wait: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CardRate {
    pub name: String,
    pub received: f64,
    pub sent: f64,
    /// Since the start of the server.
    pub errors: f64,
    pub drops: f64,
    /// Counted in the total; traffic of containers passes through another card too.
    pub counted: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Limit {
    pub used: f64,
    pub max: f64,
}

/// Everything the Overview shows.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Sample {
    /// Seconds since 1970, by the clock of this computer.
    pub time: i64,
    pub uptime: f64,
    pub cpu: Cpu,
    pub load: [f64; 3],
    pub memory: Memory,
    pub read: f64,
    pub written: f64,
    pub received: f64,
    pub sent: f64,
    pub disks: Vec<DiskRate>,
    pub cards: Vec<CardRate>,
    pub mounts: Vec<Mount>,
    pub pressure: Option<[f64; 3]>,
    /// Programs the kernel stopped because memory ran out, since the start of the server.
    pub killed: f64,
    pub open_files: Option<Limit>,
    pub processes: Option<Limit>,
    pub connections: Option<Limit>,
    /// Percent of the segments sent.
    pub resent: f64,
    /// Connections dropped because a program did not accept them in time, per second.
    pub refused: f64,
    pub zombies: u32,
    pub stuck: u32,
    pub raids: Vec<Raid>,
}

/// One point of the charts.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Point {
    pub time: i64,
    pub cpu: f64,
    pub memory: f64,
    pub read: f64,
    pub written: f64,
    pub received: f64,
    pub sent: f64,
}

#[derive(Debug, Default)]
struct Sizes(VecDeque<(f64, f64)>);

impl Sizes {
    /// Adds a size and says when the disk is full if it goes on like this.
    fn forecast(&mut self, uptime: f64, used: f64, available: f64) -> Option<f64> {
        if self.0.back().is_none_or(|(last, _)| uptime - last >= 60.0) {
            self.0.push_back((uptime, used));
            if self.0.len() > MAX_SIZES {
                self.0.pop_front();
            }
        }
        let (since, before) = *self.0.front()?;
        let (time, growth) = (uptime - since, used - before);
        if time < FORECAST_FROM || growth <= 0.0 {
            return None;
        }
        let hours = available / (growth / time) / 3600.0;
        (hours <= FORECAST_TO).then_some(hours)
    }
}

/// What is remembered between two readings of one server.
#[derive(Debug, Default)]
pub(super) struct Series {
    last: Option<Reading>,
    slow: Slow,
    sizes: BTreeMap<String, Sizes>,
    pub sample: Option<Sample>,
    pub points: VecDeque<Point>,
}

fn percent(part: f64, whole: f64) -> f64 {
    if whole > 0.0 {
        (part / whole * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    }
}

/// Shares of the time between two readings.
fn cpu(before: &[f64; 8], after: &[f64; 8]) -> [f64; 8] {
    let mut spent = [0.0; 8];
    for (index, value) in spent.iter_mut().enumerate() {
        *value = (after[index] - before[index]).max(0.0);
    }
    let all: f64 = spent.iter().sum();
    spent.map(|time| percent(time, all))
}

const IDLE: usize = 3;
const WAITING: usize = 4;

fn busy(shares: &[f64; 8]) -> f64 {
    let shares: f64 = shares
        .iter()
        .enumerate()
        .filter(|(index, _)| ![IDLE, WAITING].contains(index))
        .map(|(_, share)| share)
        .sum();
    shares.clamp(0.0, 100.0)
}

impl Series {
    /// Whether the last reading is recent enough to compute rates from.
    pub(super) fn is_warm(&self) -> bool {
        self.last.is_some()
    }

    /// Forgets the last reading; the points stay.
    pub(super) fn cool(&mut self) {
        self.last = None;
    }

    /// Adds a reading. The first one after a start or a restart of the server only prepares.
    pub(super) fn add(&mut self, mut reading: Reading, time: i64) -> Option<Sample> {
        if let Some(slow) = reading.slow.take() {
            self.slow = slow;
            for mount in &mut self.slow.mounts {
                let sizes = self.sizes.entry(mount.path.clone()).or_default();
                mount.hours_left = sizes.forecast(reading.uptime, mount.used, mount.available);
            }
        }
        if let Some(last) = &self.last
            && (0.0..SHORTEST).contains(&(reading.uptime - last.uptime))
        {
            return None;
        }
        let before = self.last.replace(reading.clone())?;
        let seconds = reading.uptime - before.uptime;
        if seconds <= 0.0 {
            self.sizes.clear();
            self.sample = None;
            return None;
        }
        let sample = self.compare(&before, &reading, seconds, time);
        self.points.push_back(Point {
            time,
            cpu: sample.cpu.total,
            memory: sample.memory.percent,
            read: sample.read,
            written: sample.written,
            received: sample.received,
            sent: sample.sent,
        });
        while self.points.len() > MAX_POINTS
            || self
                .points
                .front()
                .is_some_and(|point| point.time < time - MAX_AGE)
        {
            self.points.pop_front();
        }
        self.sample = Some(sample.clone());
        Some(sample)
    }

    fn compare(&self, before: &Reading, now: &Reading, seconds: f64, time: i64) -> Sample {
        let page = self.slow.page;
        let rate = |before: f64, after: f64| (after - before).max(0.0) / seconds;
        let shares: Vec<[f64; 8]> = before
            .cpu
            .iter()
            .zip(&now.cpu)
            .map(|(before, after)| cpu(before, after))
            .collect();
        let all = shares.first().copied().unwrap_or_default();
        let kernel = |name: &str| {
            let of = |reading: &Reading| reading.kernel.get(name).copied().unwrap_or(0.0);
            rate(of(before), of(now))
        };
        let tcp = |name: &str| {
            let of = |reading: &Reading| reading.tcp.get(name).copied().unwrap_or(0.0);
            rate(of(before), of(now))
        };
        let (total, available) = (now.memory("MemTotal"), now.available());
        let (swap, swap_free) = (now.memory("SwapTotal"), now.memory("SwapFree"));
        let disks: Vec<DiskRate> = now
            .disks
            .iter()
            .filter_map(|(name, after)| {
                let before = before.disks.get(name)?;
                let operations = after.operations - before.operations;
                Some(DiskRate {
                    name: name.clone(),
                    read: rate(before.read, after.read),
                    written: rate(before.written, after.written),
                    busy: (rate(before.busy, after.busy) / 10.0).min(100.0),
                    wait: if operations > 0.0 {
                        (after.waited - before.waited).max(0.0) / operations
                    } else {
                        0.0
                    },
                })
            })
            .collect();
        let real = now.cards.keys().any(|name| !is_virtual_card(name));
        let cards: Vec<CardRate> = now
            .cards
            .iter()
            .filter_map(|(name, after)| {
                let before = before.cards.get(name)?;
                Some(CardRate {
                    name: name.clone(),
                    received: rate(before.received, after.received),
                    sent: rate(before.sent, after.sent),
                    errors: after.errors,
                    drops: after.drops,
                    counted: !real || !is_virtual_card(name),
                })
            })
            .collect();
        let limit = |(used, max): (f64, f64)| (max > 0.0).then_some(Limit { used, max });
        let counted = || cards.iter().filter(|card| card.counted);
        Sample {
            time,
            uptime: now.uptime,
            cpu: Cpu {
                total: busy(&all),
                user: all[0] + all[1],
                system: all[2],
                waiting: all[WAITING],
                steal: all[7],
                interrupts: all[5] + all[6],
                cores: shares.iter().skip(1).map(busy).collect(),
                running: now.running,
                blocked: now.blocked,
            },
            load: now.load,
            memory: Memory {
                total,
                used: total - available,
                cached: now.memory("Cached") + now.memory("Buffers") + now.memory("SReclaimable"),
                available,
                percent: percent(total - available, total),
                swap_total: swap,
                swap_used: swap - swap_free,
                swap_percent: percent(swap - swap_free, swap),
                swap_in: kernel("pswpin") * page,
                swap_out: kernel("pswpout") * page,
                dirty: now.memory("Dirty"),
                committed: now.memory("Committed_AS"),
            },
            read: disks.iter().map(|disk| disk.read).sum(),
            written: disks.iter().map(|disk| disk.written).sum(),
            received: counted().map(|card| card.received).sum(),
            sent: counted().map(|card| card.sent).sum(),
            pressure: now.pressure,
            killed: now.kernel.get("oom_kill").copied().unwrap_or(0.0),
            // Without a limit the kernel reports the largest number there is.
            open_files: now
                .open_files
                .filter(|(_, max)| *max < 1e15)
                .and_then(limit),
            processes: now
                .max_processes
                .and_then(|max| limit((now.processes, max))),
            connections: now.connections.and_then(limit),
            resent: percent(tcp("RetransSegs"), tcp("OutSegs")),
            refused: tcp("ListenDrops"),
            mounts: self.slow.mounts.clone(),
            zombies: self.slow.zombies,
            stuck: self.slow.stuck,
            raids: now.raids.clone(),
            disks,
            cards,
        }
    }
}
