//! Saved commands that belong to no project.

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// A value that differs from server to server, used in snippets as `{{name}}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Variable {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snippet {
    pub id: String,
    pub name: String,
    pub script: String,
    #[serde(default)]
    pub description: String,
    /// Only for this server; without one for all.
    #[serde(default)]
    pub server: Option<String>,
    /// Where it runs; empty for the home folder.
    #[serde(default)]
    pub folder: String,
    /// Runs through sudo.
    #[serde(default)]
    pub root: bool,
}

/// Letters, digits, `_` and `-`, beginning with a letter.
pub(crate) fn is_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
}

impl Snippet {
    /// # Errors
    /// Names the first field that is not usable.
    pub fn validate(&self) -> Result<()> {
        if self.name.trim().is_empty() {
            return Err(Error::invalid_input("Give the snippet a name."));
        }
        if self.script.trim().is_empty() {
            return Err(Error::invalid_input("Enter the command."));
        }
        if self.script.contains('\0') || self.folder.contains('\0') {
            return Err(Error::invalid_input("A value contains a NUL character."));
        }
        crate::snippets::check(&self.script)
    }
}
