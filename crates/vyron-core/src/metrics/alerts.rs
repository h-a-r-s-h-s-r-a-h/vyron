//! Notices when a value stays too high, and when it is well again.

use std::collections::BTreeMap;

use super::sample::Sample;
use crate::history::{Level, Spike};
use crate::store::{AlertRule, Metric};

/// One sample above the limit can be anything; three are a spike.
const SAMPLES: u32 = 3;

/// What was over its limit, and since when.
#[derive(Debug, Clone)]
struct Watch {
    since: i64,
    samples: u32,
    peak: f64,
    /// The entry in the history, once there is one.
    open: Option<Spike>,
}

#[derive(Debug, Default)]
pub(super) struct Alerts {
    watched: BTreeMap<(Metric, String), Watch>,
    killed: Option<f64>,
}

/// What happened to a spike.
#[derive(Debug, PartialEq)]
pub(super) enum Change {
    Started(Spike),
    Worse(Spike),
    Ended(Spike),
}

/// The values of a sample that a rule can watch, with what they belong to.
fn values(sample: &Sample, metric: Metric) -> Vec<(String, f64)> {
    let whole = |value| vec![(String::new(), value)];
    let mounts = |value: fn(&super::Mount) -> f64| {
        let value = |mount: &super::Mount| (mount.path.clone(), value(mount));
        sample.mounts.iter().map(value).collect()
    };
    match metric {
        Metric::Cpu => whole(sample.cpu.total),
        Metric::Memory => whole(sample.memory.percent),
        Metric::Swap => whole(sample.memory.swap_percent),
        Metric::Waiting => whole(sample.cpu.waiting),
        Metric::Disk => mounts(|mount| mount.percent),
        Metric::Inodes => mounts(|mount| {
            if mount.inodes > 0.0 {
                mount.inodes_used / mount.inodes * 100.0
            } else {
                0.0
            }
        }),
        Metric::Killed => Vec::new(),
    }
}

impl Alerts {
    pub(super) fn check(
        &mut self,
        server: &str,
        sample: &Sample,
        rules: &[AlertRule],
    ) -> Vec<Change> {
        let mut changes = Vec::new();
        let new = |metric, subject: &str, level, time, peak| Spike {
            id: 0,
            server: server.to_owned(),
            metric,
            subject: subject.to_owned(),
            level,
            time,
            seconds: None,
            peak,
        };
        for rule in rules {
            for (subject, value) in values(sample, rule.metric) {
                let key = (rule.metric, subject.clone());
                let level = match value {
                    value if value >= f64::from(rule.critical) => Some(Level::Critical),
                    value if value >= f64::from(rule.warn) => Some(Level::Warn),
                    _ => None,
                };
                let level = level.filter(|_| rule.on);
                if level.is_none() && !self.watched.contains_key(&key) {
                    continue;
                }
                let watch = self.watched.entry(key.clone()).or_insert(Watch {
                    since: sample.time,
                    samples: 0,
                    peak: value,
                    open: None,
                });
                watch.peak = watch.peak.max(value);
                watch.samples += 1;
                let lasted = sample.time - watch.since;
                if let Some(open) = &mut watch.open {
                    if !rule.on || value < f64::from(rule.clear) {
                        let mut spike = open.clone();
                        (spike.seconds, spike.peak) = (Some(lasted), watch.peak);
                        self.watched.remove(&key);
                        changes.push(Change::Ended(spike));
                    } else if level == Some(Level::Critical) && open.level == Level::Warn {
                        (open.level, open.peak) = (Level::Critical, watch.peak);
                        changes.push(Change::Worse(open.clone()));
                    }
                } else if let Some(level) = level {
                    // Disks change slowly; one look is enough.
                    let enough = watch.samples >= SAMPLES || rule.metric.is_slow();
                    if enough && lasted >= i64::from(rule.seconds) {
                        let spike = new(rule.metric, &subject, level, watch.since, watch.peak);
                        watch.open = Some(spike.clone());
                        changes.push(Change::Started(spike));
                    }
                } else {
                    self.watched.remove(&key);
                }
            }
        }
        // The kernel stopping a program is a moment, not a state.
        if let Some(before) = self.killed.replace(sample.killed)
            && sample.killed > before
            && rules
                .iter()
                .any(|rule| rule.metric == Metric::Killed && rule.on)
        {
            let mut spike = new(
                Metric::Killed,
                "",
                Level::Critical,
                sample.time,
                sample.killed - before,
            );
            spike.seconds = Some(0);
            changes.push(Change::Started(spike));
        }
        changes
    }

    /// Remembers under which number a spike was saved. It may have ended since.
    pub(super) fn saved(&mut self, spike: &Spike) {
        let key = (spike.metric, spike.subject.clone());
        if let Some(open) = self
            .watched
            .get_mut(&key)
            .and_then(|watch| watch.open.as_mut())
            && open.time == spike.time
        {
            open.id = spike.id;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Settings;

    fn at(time: i64, cpu: f64) -> Sample {
        let mut sample = Sample {
            time,
            ..Sample::default()
        };
        sample.cpu.total = cpu;
        sample
    }

    #[test]
    fn three_samples_make_a_spike_that_ends_below_the_clear_limit() {
        let rules = Settings::default().alerts;
        let mut alerts = Alerts::default();
        let mut check = |time, cpu| alerts.check("s", &at(time, cpu), &rules);
        assert!(check(0, 95.0).is_empty());
        assert!(check(2, 60.0).is_empty(), "one high sample is nothing");
        assert!(check(4, 91.0).is_empty());
        assert!(check(6, 95.0).is_empty());
        let [Change::Started(spike)] = &check(8, 92.0)[..] else {
            panic!("no spike")
        };
        assert_eq!(
            (spike.time, spike.peak, spike.level),
            (4, 95.0, Level::Warn)
        );
        assert!(matches!(&check(10, 99.0)[..], [Change::Worse(_)]));
        assert!(check(12, 85.0).is_empty(), "between the limits it goes on");
        let [Change::Ended(spike)] = &check(14, 20.0)[..] else {
            panic!("not over")
        };
        assert_eq!((spike.seconds, spike.peak), (Some(10), 99.0));
    }

    #[test]
    fn full_disks_and_killed_programs_are_told_at_once() {
        let rules = Settings::default().alerts;
        let mut alerts = Alerts::default();
        let mut sample = at(0, 1.0);
        assert!(alerts.check("s", &sample, &rules).is_empty());
        sample.mounts.push(super::super::Mount {
            path: "/data".into(),
            percent: 98.0,
            ..Default::default()
        });
        sample.killed = 2.0;
        let changes = alerts.check("s", &sample, &rules);
        let [Change::Started(disk), Change::Started(killed)] = &changes[..] else {
            panic!("{changes:?}")
        };
        assert_eq!(
            (disk.subject.as_str(), disk.level),
            ("/data", Level::Critical)
        );
        assert_eq!((killed.peak, killed.seconds), (2.0, Some(0)));
        assert!(
            alerts.check("s", &sample, &rules).is_empty(),
            "told only once"
        );
    }

    #[test]
    fn a_rule_can_be_off_or_need_time() {
        let mut rules = Settings::default().alerts;
        rules[0].seconds = 30;
        let mut alerts = Alerts::default();
        for time in 0..30 {
            assert!(alerts.check("s", &at(time, 95.0), &rules).is_empty());
        }
        assert_eq!(alerts.check("s", &at(30, 95.0), &rules).len(), 1);
        rules[0].on = false;
        assert!(matches!(
            &alerts.check("s", &at(31, 95.0), &rules)[..],
            [Change::Ended(_)]
        ));
        assert!(alerts.check("s", &at(32, 95.0), &rules).is_empty());
    }
}
