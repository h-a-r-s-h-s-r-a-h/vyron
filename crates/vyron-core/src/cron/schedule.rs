//! Reading the schedule of a cron job, saying it in words, and finding its next runs.

use crate::calendar::{MONTHS, date_from_days, days_from_date};

const DAYS: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];
const DAY_NAMES: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
/// 29 February on a certain day of the week can be 28 years away; nobody waits for that.
const SEARCH_DAYS: i64 = 366 * 9;

/// One of the five fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Field {
    /// Bit `n` is set when the value `n` fits.
    values: u64,
    /// Written as `*` or `*/n`: cron treats the two fields for days differently then.
    star: bool,
    /// `n` of `*/n`.
    step: Option<u32>,
}

impl Field {
    fn has(&self, value: i64) -> bool {
        self.values & (1 << value) != 0
    }

    fn list(&self) -> Vec<usize> {
        (0..64).filter(|n| self.values & (1 << n) != 0).collect()
    }

    fn is_any(&self) -> bool {
        self.star && self.step.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Schedule {
    AtBoot,
    Times {
        minute: Field,
        hour: Field,
        day: Field,
        month: Field,
        weekday: Field,
    },
}

/// A moment as the clock of the server shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Moment {
    pub days: i64,
    pub minute: i64,
}

impl Moment {
    /// Reads `2026-12-30 10:05`.
    pub(super) fn parse(text: &str) -> Option<Self> {
        let (date, time) = text.trim().split_once(' ')?;
        let mut date = date.splitn(3, '-').map(|part| part.parse::<i64>().ok());
        let (hour, minute) = time.split_once(':')?;
        let (year, month, day) = (date.next()??, date.next()??, date.next()??);
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return None;
        }
        Some(Self {
            days: days_from_date(year, month, day),
            minute: hour.parse::<i64>().ok()? * 60 + minute.parse::<i64>().ok()?,
        })
    }

    fn weekday(self) -> i64 {
        (self.days + 4).rem_euclid(7)
    }

    fn text(self) -> String {
        let (year, month, day) = date_from_days(self.days);
        let name = DAYS[usize::try_from(self.weekday()).unwrap_or(0)];
        let (hour, minute) = (self.minute / 60, self.minute % 60);
        format!(
            "{}{} {year}-{month:02}-{day:02} {hour:02}:{minute:02}",
            name[..1].to_uppercase(),
            &name[1..]
        )
    }
}

fn field(text: &str, what: &str, from: u32, to: u32, names: &[&str]) -> Result<Field, String> {
    let wrong = || format!("“{text}” does not fit for the {what}. Allowed: {from} to {to}.");
    let value = |word: &str| -> Result<u32, String> {
        let lower = word.to_ascii_lowercase();
        if let Some(position) = names.iter().position(|name| *name == lower) {
            return Ok(u32::try_from(position).unwrap_or(0) + from);
        }
        // `+5` would be a number for Rust.
        if !word.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(wrong());
        }
        word.parse()
            .ok()
            .filter(|number| (from..=to).contains(number))
            .ok_or_else(wrong)
    };
    let mut found = Field {
        values: 0,
        star: text.starts_with('*'),
        step: None,
    };
    for part in text.split(',') {
        let (range, step) = match part.split_once('/') {
            Some((range, step)) => {
                let step = step.parse().ok().filter(|step| (1..=to).contains(step));
                (range, Some(step.ok_or_else(wrong)?))
            }
            None => (part, None),
        };
        let (first, last) = if range == "*" {
            (from, to)
        } else if let Some((first, last)) = range.split_once('-') {
            (value(first)?, value(last)?)
        } else {
            let first = value(range)?;
            // `5/10` counts on to the end.
            (first, if step.is_some() { to } else { first })
        };
        if first > last {
            return Err(wrong());
        }
        for value in (first..=last).step_by(step.unwrap_or(1) as usize) {
            found.values |= 1 << value;
        }
        if text == part && range == "*" {
            found.step = step.filter(|step| *step > 1);
        }
    }
    Ok(found)
}

/// `a, b and c`
fn listed(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// Values that follow each other become `a to c`.
fn ranges(values: &[usize], name: impl Fn(usize) -> String) -> String {
    let mut words: Vec<String> = Vec::new();
    let mut index = 0;
    while index < values.len() {
        let mut end = index;
        while end + 1 < values.len() && values[end + 1] == values[end] + 1 {
            end += 1;
        }
        if end - index >= 2 {
            words.push(format!("{} to {}", name(values[index]), name(values[end])));
        } else {
            words.extend(values[index..=end].iter().map(|value| name(*value)));
        }
        index = end + 1;
    }
    listed(&words)
}

fn ordinal(day: usize) -> String {
    let ending = match (day % 10, day % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{day}{ending}")
}

impl Schedule {
    /// Reads five fields or a word like `@daily`.
    ///
    /// # Errors
    /// Says which field is wrong.
    pub(super) fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        let text = match text.to_ascii_lowercase().as_str() {
            "@reboot" => return Ok(Self::AtBoot),
            "@yearly" | "@annually" => "0 0 1 1 *",
            "@monthly" => "0 0 1 * *",
            "@weekly" => "0 0 * * 0",
            "@daily" | "@midnight" => "0 0 * * *",
            "@hourly" => "0 * * * *",
            word if word.starts_with('@') => {
                return Err(format!("Cron does not know “{word}”."));
            }
            _ => text,
        };
        let fields: Vec<&str> = text.split_whitespace().collect();
        let [minute, hour, day, month, weekday] = fields[..] else {
            return Err(
                "A schedule has five fields: minute, hour, day, month and day of the week."
                    .to_owned(),
            );
        };
        let mut weekday = field(weekday, "day of the week", 0, 7, &DAYS)?;
        // Sunday is 0 and 7.
        if weekday.values & (1 << 7) != 0 {
            weekday.values = weekday.values & !(1 << 7) | 1;
        }
        Ok(Self::Times {
            minute: field(minute, "minute", 0, 59, &[])?,
            hour: field(hour, "hour", 0, 23, &[])?,
            day: field(day, "day of the month", 1, 31, &[])?,
            month: field(month, "month", 1, 12, &MONTHS)?,
            weekday,
        })
    }

    pub(super) fn words(&self) -> String {
        let Self::Times {
            minute,
            hour,
            day,
            month,
            weekday,
        } = self
        else {
            return "When the server starts".to_owned();
        };
        let (minutes, hours) = (minute.list(), hour.list());
        let two = |value: usize| format!("{value:02}");
        let at_minutes = || {
            let word = if minutes.len() == 1 {
                "minute"
            } else {
                "minutes"
            };
            format!(
                "at {word} {}",
                ranges(&minutes, |minute| minute.to_string())
            )
        };
        // A short list of times reads better than two lists.
        let times = minutes.len() * hours.len();
        let time = if times <= 4 && !minute.star && !hour.star {
            let times: Vec<String> = hours
                .iter()
                .flat_map(|hour| minutes.iter().map(move |minute| (hour, minute)))
                .map(|(hour, minute)| format!("{hour:02}:{minute:02}"))
                .collect();
            format!("at {}", listed(&times))
        } else {
            let part = match (minute.is_any(), minute.step) {
                (true, _) => "every minute".to_owned(),
                (_, Some(step)) => format!("every {step} minutes"),
                _ => at_minutes(),
            };
            match (hour.is_any(), hour.step) {
                (true, _) if part.starts_with("at") => format!("every hour {part}"),
                (true, _) => part,
                (_, Some(step)) => format!("{part}, every {step} hours"),
                _ => format!(
                    "{part}, in the {} {}",
                    if hours.len() == 1 { "hour" } else { "hours" },
                    ranges(&hours, two)
                ),
            }
        };
        let on_days = format!("on the {} of the month", ranges(&day.list(), ordinal));
        let on_weekdays = format!(
            "on {}",
            ranges(&weekday.list(), |day| DAY_NAMES[day % 7].to_owned())
        );
        let days = match (day.is_any(), weekday.is_any()) {
            (true, true) => String::new(),
            (false, true) => match day.step {
                Some(step) => format!("every {step} days, counted from the 1st of the month"),
                None => on_days,
            },
            (true, false) => on_weekdays,
            // Cron takes either of them, unless one begins with a star.
            (false, false) if day.star || weekday.star => {
                format!(
                    "{on_weekdays}, if it is {}",
                    on_days.trim_start_matches("on ")
                )
            }
            (false, false) => format!("{on_days} and also {on_weekdays}"),
        };
        let months = if month.is_any() {
            String::new()
        } else {
            format!(
                "in {}",
                ranges(&month.list(), |month| MONTH_NAMES[(month - 1) % 12]
                    .to_owned())
            )
        };
        let mut words = time;
        if days.is_empty() && words.starts_with("at") && words.contains(':') {
            words = format!("every day {words}");
        }
        for part in [days, months] {
            if !part.is_empty() {
                words = format!("{words}, {part}");
            }
        }
        words[..1].to_uppercase() + &words[1..]
    }

    fn fits(&self, moment: Moment) -> Option<(&Field, &Field)> {
        let Self::Times {
            minute,
            hour,
            day,
            month,
            weekday,
        } = self
        else {
            return None;
        };
        let (_, month_now, day_now) = date_from_days(moment.days);
        let (by_day, by_weekday) = (day.has(day_now), weekday.has(moment.weekday()));
        let fits = if day.star || weekday.star {
            by_day && by_weekday
        } else {
            by_day || by_weekday
        };
        (month.has(month_now) && fits).then_some((hour, minute))
    }

    /// The next runs after `now`. Days on which the clock is changed are not treated specially.
    pub(super) fn next(&self, now: Moment, count: usize) -> Vec<String> {
        let mut found = Vec::new();
        for days in now.days..now.days + SEARCH_DAYS {
            let Some((hour, minute)) = self.fits(Moment { days, minute: 0 }) else {
                continue;
            };
            for time in 0..24 * 60 {
                if (days > now.days || time > now.minute)
                    && hour.has(time / 60)
                    && minute.has(time % 60)
                {
                    found.push(Moment { days, minute: time }.text());
                    if found.len() >= count {
                        return found;
                    }
                }
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> String {
        Schedule::parse(text).unwrap().words()
    }

    #[test]
    fn schedules_in_words() {
        for (schedule, said) in [
            ("* * * * *", "Every minute"),
            ("*/5 * * * *", "Every 5 minutes"),
            ("17 * * * *", "Every hour at minute 17"),
            ("0,30 * * * *", "Every hour at minutes 0 and 30"),
            ("0 3 * * *", "Every day at 03:00"),
            ("30 6,18 * * *", "Every day at 06:30 and 18:30"),
            ("0 */6 * * *", "At minute 0, every 6 hours"),
            (
                "*/10 8-17 * * 1-5",
                "Every 10 minutes, in the hours 08 to 17, on Monday to Friday",
            ),
            ("47 6 * * 7", "At 06:47, on Sunday"),
            ("52 6 1 * *", "At 06:52, on the 1st of the month"),
            (
                "0 0 1,15 * 5",
                "At 00:00, on the 1st and 15th of the month and also on Friday",
            ),
            (
                "0 0 */2 * mon",
                "At 00:00, on Monday, if it is the 1st, 3rd",
            ),
            (
                "0 0 1 jan *",
                "At 00:00, on the 1st of the month, in January",
            ),
            ("@reboot", "When the server starts"),
            ("@weekly", "At 00:00, on Sunday"),
        ] {
            assert!(
                words(schedule).starts_with(said),
                "{schedule}: {}",
                words(schedule)
            );
        }
    }

    #[test]
    fn next_runs() {
        let now = Moment::parse("2026-12-30 10:05").unwrap();
        let next = |text: &str| Schedule::parse(text).unwrap().next(now, 2);
        assert_eq!(
            next("5 10 * * *"),
            ["Thu 2026-12-31 10:05", "Fri 2027-01-01 10:05"]
        );
        assert_eq!(
            next("*/5 * * * *"),
            ["Wed 2026-12-30 10:10", "Wed 2026-12-30 10:15"]
        );
        assert_eq!(
            next("0 0 29 2 *"),
            ["Tue 2028-02-29 00:00", "Sun 2032-02-29 00:00"]
        );
        // Either the 1st or a Friday.
        assert_eq!(
            next("0 0 2 * 5"),
            ["Fri 2027-01-01 00:00", "Sat 2027-01-02 00:00"]
        );
        assert_eq!(next("0 0 31 2 *"), [""; 0]);
        assert_eq!(next("@reboot"), [""; 0]);
    }

    #[test]
    fn mistakes_are_named() {
        for wrong in [
            "* * * *",
            "60 * * * *",
            "* 24 * * *",
            "* * 0 * *",
            "* * * 13 *",
            "* * * * 8",
            "5-1 * * * *",
            "*/0 * * * *",
            "a * * * *",
            "+5 * * * *",
            "@often",
            "",
            "1, * * * *",
            "99999999999 * * * *",
        ] {
            assert!(Schedule::parse(wrong).is_err(), "{wrong}");
        }
    }
}
