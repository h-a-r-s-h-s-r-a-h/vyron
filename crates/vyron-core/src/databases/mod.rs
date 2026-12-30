//! Databases: finding them, looking at them with Adminer, backups.
//!
//! Passwords reach a server only inside a script on standard input, and a program only through
//! its environment.

mod adminer;
mod read;
mod signin;
mod work;

use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json as object};
use uuid::Uuid;

pub use adminer::AdminerWindow;
pub(crate) use adminer::{Adminer, clean_up, stop_all, stop_all_soon};
pub(crate) use work::{Open, Worker};

use crate::core::{Session, json};
use crate::docker::Place;
use crate::error::{Error, ErrorCode, Result};
use crate::store::{Database, DatabaseLogin, hide, restore};

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum Request {
    /// What was found, what is saved, and which windows are open.
    List {
        /// Also look at containers.
        containers: bool,
        #[serde(flatten)]
        place: Place,
    },
    /// Remembers how to log in to a database.
    Save {
        database: Value,
    },
    Forget {
        id: String,
    },
    /// Version, connections, databases and their sizes.
    Info {
        database: Value,
        #[serde(flatten)]
        place: Place,
    },
    /// Starts Adminer for it. Returns the id and the title of its window.
    Open {
        database: Value,
        #[serde(flatten)]
        place: Place,
    },
    Close {
        id: u64,
    },
}

/// A database as the interface sends it: secrets that did not change are put back.
fn known(session: &Session, database: Value) -> Result<Database> {
    let database = restored(session, database)?;
    database.validate()?;
    Ok(database)
}

/// Like [`known`], also without a login: the one of the server may fit.
fn known_to_adminer(session: &Session, database: Value) -> Result<Database> {
    let mut database = restored(session, database)?;
    if matches!(&database.login, DatabaseLogin::Password { username, .. } if username.is_empty()) {
        database.login = DatabaseLogin::System;
    }
    database.validate()?;
    Ok(database)
}

fn restored(session: &Session, database: Value) -> Result<Database> {
    let id = database["id"].as_str().unwrap_or_default().to_owned();
    let mut database: Database = session.core.data(|data| {
        let saved = data.databases.iter().find(|saved| saved.id == id);
        restore(database, saved)
    })??;
    database.server = session.id();
    Ok(database)
}

impl crate::core::Request for Request {
    fn changes(&self) -> bool {
        // Whoever looks with Adminer can also change.
        matches!(self, Self::Open { .. })
    }

    async fn handle(self, session: &Arc<Session>) -> Result<Value> {
        match self {
            Self::List { containers, place } => {
                let (found, refused) = read::find(session, place, containers).await?;
                let id = session.id();
                let saved = session.core.data(|data| {
                    data.databases
                        .iter()
                        .filter(|database| database.server == id)
                        .map(hide)
                        .collect::<Result<Vec<_>>>()
                })??;
                json(object!({
                    "found": found,
                    "refused": refused,
                    "saved": saved,
                    "open": adminer::list(session),
                }))
            }
            Self::Save { database } => {
                let mut database = known(session, database)?;
                let id = session.core.update(|data| {
                    if database.id.is_empty() {
                        database.id = Uuid::new_v4().to_string();
                        data.databases.push(database.clone());
                    } else {
                        let old = data.databases.iter_mut().find(|old| old.id == database.id);
                        *old.ok_or_else(|| {
                            Error::new(ErrorCode::NotFound, "This database is no longer saved.")
                        })? = database.clone();
                    }
                    Ok(database.id)
                })?;
                json(id)
            }
            Self::Forget { id } => {
                session.core.update(|data| {
                    data.databases.retain(|database| database.id != id);
                    Ok(())
                })?;
                json(())
            }
            Self::Info { database, place } => {
                let database = known(session, database)?;
                json(work::info(session, &database, place).await?)
            }
            Self::Open { database, place } => {
                let database = known_to_adminer(session, database)?;
                json(adminer::open(session, &database, place).await?)
            }
            Self::Close { id } => {
                adminer::close(session, id).await;
                json(())
            }
        }
    }
}
