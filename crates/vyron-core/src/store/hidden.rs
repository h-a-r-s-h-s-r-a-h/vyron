//! Saved things as the interface sees them: every secret is replaced by `true`.
//!
//! When the interface sends the object back, `true` means "keep what is saved". That way a
//! secret never has to leave the core to be left unchanged.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::error::{Error, Result};

/// Every field that holds a [`crate::secret::Secret`]. A test checks that none is missing.
const SECRET_FIELDS: [&str; 5] = [
    "password",
    "private_key",
    "passphrase",
    "token",
    "history_key",
];

fn is_secret(name: &str) -> bool {
    SECRET_FIELDS.contains(&name)
}

fn hide_value(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            for (name, field) in fields.iter_mut() {
                if is_secret(name) {
                    *field = if field.is_null() {
                        Value::Null
                    } else {
                        Value::Bool(true)
                    };
                } else {
                    hide_value(field);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(hide_value),
        _ => {}
    }
}

fn restore_value(value: &mut Value, saved: Option<&Value>) {
    let Value::Object(fields) = value else {
        return;
    };
    for (name, field) in fields.iter_mut() {
        let saved = saved.and_then(|saved| saved.get(name));
        if !is_secret(name) {
            restore_value(field, saved);
        } else if *field == Value::Bool(true) {
            *field = saved.cloned().unwrap_or(Value::Null);
        } else if field.as_str() == Some("") {
            *field = Value::Null;
        }
    }
}

/// The object without its secrets.
pub(crate) fn hide(saved: &impl Serialize) -> Result<Value> {
    let mut value = serde_json::to_value(saved)
        .map_err(|_| Error::internal("The saved data could not be read."))?;
    hide_value(&mut value);
    Ok(value)
}

/// The object from the interface, with the unchanged secrets of `saved` put back.
pub(crate) fn restore<T: Serialize + DeserializeOwned>(
    mut edited: Value,
    saved: Option<&T>,
) -> Result<T> {
    let saved = saved.and_then(|saved| serde_json::to_value(saved).ok());
    restore_value(&mut edited, saved.as_ref());
    serde_json::from_value(edited).map_err(|_| {
        Error::invalid_input("Something is missing.")
            .with_hint("Fill in the login, for example the private key.")
    })
}
