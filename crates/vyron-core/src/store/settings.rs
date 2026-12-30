//! The user's preferences.

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// What `git pull` does by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PullMode {
    /// Refuse when the branches have diverged.
    #[default]
    FastForward,
    Rebase,
}

/// How often VYRON asks before acting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confirmations {
    /// Ask before destructive actions; production servers need the name typed.
    #[default]
    Standard,
    /// Need the name typed on every server.
    Strict,
}

/// What an alert watches. All but the last are percentages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Metric {
    Cpu,
    Memory,
    Swap,
    /// Processors that wait for disks.
    Waiting,
    Disk,
    Inodes,
    /// Programs the kernel stopped because memory ran out.
    Killed,
}

impl Metric {
    pub(crate) fn is_slow(self) -> bool {
        matches!(self, Self::Disk | Self::Inodes)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlertRule {
    pub metric: Metric,
    pub on: bool,
    /// Percent from which it is a warning.
    pub warn: u8,
    pub critical: u8,
    /// Below this it is well again; lower than `warn`, or it would come and go.
    pub clear: u8,
    /// How long it has to last. Three samples are always needed, except for disks.
    pub seconds: u16,
}

fn default_alerts() -> Vec<AlertRule> {
    let rule = |metric, on, warn, critical, clear| AlertRule {
        metric,
        on,
        warn,
        critical,
        clear,
        seconds: 0,
    };
    vec![
        rule(Metric::Cpu, true, 90, 98, 80),
        rule(Metric::Memory, true, 90, 97, 85),
        rule(Metric::Swap, false, 80, 95, 70),
        rule(Metric::Waiting, false, 40, 70, 25),
        rule(Metric::Disk, true, 90, 97, 88),
        rule(Metric::Inodes, true, 90, 97, 88),
        rule(Metric::Killed, true, 1, 1, 0),
    ]
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Name of an installed font; the bundled one is used when it is missing.
    pub terminal_font: String,
    pub terminal_font_size: u16,
    /// Lines kept per terminal.
    pub scrollback: u32,
    /// Show pasted text with several lines before it is sent.
    pub paste_preview: bool,
    /// Tell when a terminal in the background rings.
    pub bell_notifications: bool,
    /// Name the server in notifications of the system, which others may see.
    pub notification_names: bool,
    pub editor_font_size: u16,
    pub editor_word_wrap: bool,
    /// Seconds between samples while the Overview is visible.
    pub metrics_interval: u16,
    /// Seconds between samples for the server cards and header.
    pub fleet_interval: u16,
    pub alerts: Vec<AlertRule>,
    pub pull_mode: PullMode,
    /// Ask the git host who a new token belongs to.
    pub check_git_accounts: bool,
    /// Runs per project whose output is kept.
    pub keep_run_output: u16,
    pub use_trash: bool,
    pub confirmations: Confirmations,
    /// Minutes without input before the app locks. 0 switches it off.
    pub auto_lock_minutes: u16,
    pub lock_on_sleep: bool,
    /// Compare checksums after each transfer.
    pub verify_transfers: bool,
    /// Names that folder transfers leave out; `*` and `?` stand for any characters.
    pub transfer_exclude: Vec<String>,
    /// Show the first steps.
    pub tour: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            terminal_font: "JetBrains Mono".to_owned(),
            terminal_font_size: 13,
            scrollback: 10_000,
            paste_preview: true,
            bell_notifications: false,
            notification_names: true,
            editor_font_size: 13,
            editor_word_wrap: false,
            metrics_interval: 2,
            fleet_interval: 15,
            alerts: default_alerts(),
            pull_mode: PullMode::default(),
            check_git_accounts: true,
            keep_run_output: 50,
            use_trash: true,
            confirmations: Confirmations::default(),
            auto_lock_minutes: 15,
            lock_on_sleep: true,
            verify_transfers: false,
            transfer_exclude: ["node_modules", ".git", "vendor", ".DS_Store"]
                .map(str::to_owned)
                .to_vec(),
            tour: true,
        }
    }
}

impl Settings {
    /// Rejects values that would make the app unusable or overload a server.
    ///
    /// # Errors
    /// Names the first setting that is out of range.
    pub fn validate(&self) -> Result<()> {
        // The name ends up in a style rule, so only characters of real font names are allowed.
        let font = &self.terminal_font;
        let allowed = |c: char| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.');
        if font.trim().is_empty() || font.chars().count() > 100 || !font.chars().all(allowed) {
            return Err(Error::invalid_input(
                "Terminal font must be the name of one font.",
            ));
        }
        if self
            .transfer_exclude
            .iter()
            .any(|name| name.trim().is_empty() || name.contains(['/', '\0']))
        {
            return Err(Error::invalid_input(
                "Names to leave out must not be empty or contain a slash.",
            ));
        }
        for rule in &self.alerts {
            let order =
                rule.clear < rule.warn && rule.warn <= rule.critical && rule.critical <= 100;
            if !order || rule.seconds > 3600 {
                return Err(Error::invalid_input(
                    "An alert needs: ends below < warning ≤ critical ≤ 100 percent.",
                ));
            }
        }
        let ranges = [
            (
                "Terminal font size",
                u32::from(self.terminal_font_size),
                8,
                32,
            ),
            ("Scrollback", self.scrollback, 500, 200_000),
            ("Editor font size", u32::from(self.editor_font_size), 8, 32),
            ("Metrics interval", u32::from(self.metrics_interval), 1, 60),
            ("Fleet interval", u32::from(self.fleet_interval), 10, 300),
            ("Runs with output", u32::from(self.keep_run_output), 1, 500),
            ("Auto-lock", u32::from(self.auto_lock_minutes), 0, 1440),
        ];
        for (name, value, low, high) in ranges {
            if !(low..=high).contains(&value) {
                return Err(Error::invalid_input(format!(
                    "{name} must be between {low} and {high}."
                )));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Settings;

    #[test]
    fn defaults_are_valid_and_extremes_are_not() {
        Settings::default().validate().unwrap();
        let bad = Settings {
            metrics_interval: 0,
            ..Settings::default()
        };
        assert!(
            bad.validate()
                .unwrap_err()
                .message
                .contains("Metrics interval")
        );
        for font in ["", " ", "a; color: red", "a\", serif"] {
            let bad = Settings {
                terminal_font: font.to_owned(),
                ..Settings::default()
            };
            assert!(bad.validate().is_err(), "{font:?}");
        }
    }
}
