//! Decides when to lock: after a time without input, or after the computer slept.

use std::time::{Duration, SystemTime};

use crate::store::Settings;

/// How often [`IdleLock::tick`] should be called.
pub const TICK: Duration = Duration::from_secs(5);
/// A gap this long between two ticks means the computer was asleep.
const SLEEP_GAP: Duration = Duration::from_secs(30);

/// Uses the wall clock, because the steady clock stands still during sleep on some systems.
#[derive(Debug)]
pub struct IdleLock {
    last_input: SystemTime,
    last_tick: SystemTime,
}

impl IdleLock {
    #[must_use]
    pub fn new(now: SystemTime) -> Self {
        Self {
            last_input: now,
            last_tick: now,
        }
    }

    /// The user did something.
    pub fn input(&mut self, now: SystemTime) {
        self.last_input = now;
    }

    /// Returns whether the vault should be locked now.
    pub fn tick(&mut self, now: SystemTime, settings: &Settings) -> bool {
        let since = |then: SystemTime| now.duration_since(then).unwrap_or_default();
        let slept = since(self.last_tick) > SLEEP_GAP;
        let limit = Duration::from_secs(u64::from(settings.auto_lock_minutes) * 60);
        let idle = !limit.is_zero() && since(self.last_input) >= limit;
        self.last_tick = now;
        idle || (slept && settings.lock_on_sleep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(auto_lock_minutes: u16, lock_on_sleep: bool) -> Settings {
        Settings {
            auto_lock_minutes,
            lock_on_sleep,
            ..Settings::default()
        }
    }

    /// Ticks normally for `seconds`; returns the second at which it locked.
    fn run(
        lock: &mut IdleLock,
        start: SystemTime,
        seconds: u64,
        settings: &Settings,
    ) -> Option<u64> {
        (1..=seconds / 5)
            .map(|n| n * 5)
            .find(|at| lock.tick(start + Duration::from_secs(*at), settings))
    }

    #[test]
    fn locks_after_the_chosen_time_and_input_restarts_it() {
        let start = SystemTime::now();
        let mut lock = IdleLock::new(start);
        assert_eq!(run(&mut lock, start, 600, &settings(1, true)), Some(60));
        let mut lock = IdleLock::new(start);
        lock.input(start + Duration::from_secs(40));
        assert_eq!(run(&mut lock, start, 600, &settings(1, true)), Some(100));
    }

    #[test]
    fn zero_minutes_never_locks() {
        let start = SystemTime::now();
        assert_eq!(
            run(
                &mut IdleLock::new(start),
                start,
                100_000,
                &settings(0, true)
            ),
            None
        );
    }

    #[test]
    fn locks_after_sleep_only_when_wanted() {
        let start = SystemTime::now();
        let woke = start + Duration::from_secs(3600);
        assert!(IdleLock::new(start).tick(woke, &settings(0, true)));
        assert!(!IdleLock::new(start).tick(woke, &settings(0, false)));
    }

    #[test]
    fn a_clock_set_back_does_not_lock_or_panic() {
        let start = SystemTime::now();
        let earlier = start - Duration::from_secs(3600);
        assert!(!IdleLock::new(start).tick(earlier, &settings(1, true)));
    }
}
