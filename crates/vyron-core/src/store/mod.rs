//! What the vault contains, and how older versions of it are brought up to date.

mod git;
mod hidden;
mod project;
mod server;
mod settings;
mod snippet;
mod tunnel;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Error, ErrorCode, Result};
use crate::secret::Secret;

pub use git::{GitAccount, GitAuth, GitChoice};
pub(crate) use hidden::{hide, restore};
pub use project::{Command, Health, Project, Step, Work};
pub use server::{Auth, Identity, Login, Server, Sudo, TrustedKey};
pub(crate) use server::{check_host, check_username};
pub use settings::{AlertRule, Confirmations, Metric, PullMode, Settings};
pub(crate) use snippet::is_name;
pub use snippet::{Snippet, Variable};
pub use tunnel::{Database, DatabaseLogin, Engine, Leftover, Route, Tunnel};

/// Version of the content written by this build. Raise it together with a new
/// entry in [`MIGRATIONS`].
pub const SCHEMA: u32 = 1;

/// Everything the user saves.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Data {
    pub schema: u32,
    #[serde(default)]
    pub settings: Settings,
    /// In the order the user chose.
    #[serde(default)]
    pub servers: Vec<Server>,
    #[serde(default)]
    pub identities: Vec<Identity>,
    #[serde(default)]
    pub trusted_keys: Vec<TrustedKey>,
    #[serde(default)]
    pub git_accounts: Vec<GitAccount>,
    #[serde(default)]
    pub git_choices: Vec<GitChoice>,
    #[serde(default)]
    pub projects: Vec<Project>,
    #[serde(default)]
    pub snippets: Vec<Snippet>,
    #[serde(default)]
    pub tunnels: Vec<Tunnel>,
    #[serde(default)]
    pub databases: Vec<Database>,
    #[serde(default)]
    pub leftovers: Vec<Leftover>,
    /// Encrypts content in `history.sqlite`. Created when it is first needed.
    #[serde(default)]
    pub history_key: Option<Secret>,
}

impl Default for Data {
    fn default() -> Self {
        Self {
            schema: SCHEMA,
            settings: Settings::default(),
            servers: Vec::new(),
            identities: Vec::new(),
            trusted_keys: Vec::new(),
            git_accounts: Vec::new(),
            git_choices: Vec::new(),
            projects: Vec::new(),
            snippets: Vec::new(),
            tunnels: Vec::new(),
            databases: Vec::new(),
            leftovers: Vec::new(),
            history_key: None,
        }
    }
}

type Migration = fn(&mut Value);

/// `MIGRATIONS[n]` turns schema `n + 1` into schema `n + 2`.
const MIGRATIONS: &[Migration] = &[];

impl Data {
    /// Reads vault content of any known schema.
    pub(crate) fn from_json(bytes: &[u8]) -> Result<Self> {
        let value = serde_json::from_slice(bytes).map_err(unreadable)?;
        Self::from_value(value, MIGRATIONS)
    }

    fn from_value(mut value: Value, migrations: &[Migration]) -> Result<Self> {
        let newest = u64::try_from(migrations.len())
            .unwrap_or(u64::MAX)
            .saturating_add(1);
        let found = value.get("schema").and_then(Value::as_u64).unwrap_or(0);
        if found == 0 {
            return Err(Error::new(
                ErrorCode::VaultCorrupt,
                "The vault content has no version.",
            ));
        }
        if found > newest {
            return Err(Error::new(
                ErrorCode::InvalidInput,
                "This vault was written by a newer version of VYRON.",
            )
            .with_hint("Update VYRON, then open it again. Nothing was changed."));
        }
        let first = usize::try_from(found - 1).unwrap_or(usize::MAX);
        for migrate in migrations.iter().skip(first) {
            migrate(&mut value);
        }
        if let Some(object) = value.as_object_mut() {
            object.insert("schema".to_owned(), Value::from(newest));
        }
        serde_json::from_value(value).map_err(unreadable)
    }
}

// The parser's own message can quote a value, so only its position is kept.
#[allow(clippy::needless_pass_by_value, reason = "used as a map_err function")]
fn unreadable(error: serde_json::Error) -> Error {
    Error::new(
        ErrorCode::VaultCorrupt,
        "The vault content could not be read.",
    )
    .with_detail(format!("line {}, column {}", error.line(), error.column()))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn constants_agree() {
        assert_eq!(usize::try_from(SCHEMA).unwrap(), MIGRATIONS.len() + 1);
    }

    #[test]
    fn missing_fields_get_their_defaults() {
        let data =
            Data::from_json(br#"{"schema":1,"settings":{"terminal_font_size":18}}"#).unwrap();
        assert_eq!(data.settings.terminal_font_size, 18);
        assert_eq!(data.settings.scrollback, Settings::default().scrollback);
    }

    #[test]
    fn older_content_runs_through_each_migration_in_order() {
        let steps: &[Migration] = &[
            |value| value["settings"]["scrollback"] = json!(2000),
            |value| {
                let doubled = value["settings"]["scrollback"].as_u64().unwrap_or(0) * 2;
                value["settings"]["scrollback"] = json!(doubled);
            },
        ];
        let from_first = Data::from_value(json!({"schema": 1, "settings": {}}), steps).unwrap();
        assert_eq!(
            (from_first.schema, from_first.settings.scrollback),
            (3, 4000)
        );
        let from_second =
            Data::from_value(json!({"schema": 2, "settings": {"scrollback": 700}}), steps).unwrap();
        assert_eq!(from_second.settings.scrollback, 1400);
    }

    #[test]
    fn content_from_a_newer_version_is_refused() {
        let error = Data::from_json(br#"{"schema":99}"#).unwrap_err();
        assert!(error.message.contains("newer version"));
    }

    #[test]
    fn parse_errors_never_quote_the_content() {
        let error = Data::from_json(br#"{"schema":1,"settings":"hunter2"}"#).unwrap_err();
        assert!(!format!("{error:?}").contains("hunter2"));
    }
}
