//! Adminer: started on the server for one window, reachable only through its tunnel, and
//! stopped with the window.

use std::sync::Arc;
use std::time::Duration;

use reqwest::Url;
use serde::Serialize;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::signin::{self, Pass};
use crate::core::{Core, Event, Session, take};
use crate::docker::Place;
use crate::error::{Error, ErrorCode, Result};
use crate::ssh::Script;
use crate::store::{Database, DatabaseLogin, Engine, Leftover, Sudo};
use crate::tunnels::{Passage, passage};

const VERSION: &str = "6.3.4";
const IMAGE: &str = "adminer:6.3.4";
const SOURCE: &str = "https://github.com/vrana/adminer/releases/download/v6.3.4/adminer-6.3.4.php";
const SUM: &str = "97c850d110c9b3207ccdea5f83c6314f2e4faacff2607e9d9d143ac89a826b70";
/// Nobody used it for this long.
const IDLE: Duration = Duration::from_secs(30 * 60);
/// The script ends with this when the port is taken.
const PORT_TAKEN: i32 = 98;

pub(crate) struct Adminer {
    id: u64,
    title: String,
    pass: Pass,
    leftover: Leftover,
    stop: CancellationToken,
    /// Locking happens on a thread that has none.
    runtime: tokio::runtime::Handle,
}

/// What the interface knows of a window. Its address stays in the core.
#[derive(Debug, Clone, Serialize)]
pub(super) struct Window {
    id: u64,
    title: String,
}

impl Adminer {
    fn window(&self) -> Window {
        Window {
            id: self.id,
            title: self.title.clone(),
        }
    }
}

pub(super) fn list(session: &Session) -> Vec<Window> {
    take(&session.adminers)
        .iter()
        .map(Adminer::window)
        .collect()
}

/// A port that is probably free; the script checks.
fn some_port() -> Result<u16> {
    let mut bytes = [0; 2];
    getrandom::fill(&mut bytes).map_err(|_| Error::internal("No random numbers."))?;
    Ok(20_000 + u16::from_le_bytes(bytes) % 12_000)
}

/// Defines what the scripts expect.
fn preamble(place: Place, container: bool, port: u16) -> Result<Script> {
    place
        .script("")
        .set("way", if container { "docker" } else { "php" })?
        .set("hex", format!("{port:04X}"))
        .map(|script| script.text("port=").number(port).text("\n"))
}

async fn launch(
    session: &Session,
    database: &Database,
    place: Place,
    container: bool,
) -> Result<Leftover> {
    for _ in 0..5 {
        let port = some_port()?;
        let leftover = Leftover {
            server: session.id(),
            port,
            container: container.then(|| format!("vyron-adminer-{port}")),
            podman: place.podman,
            root: container && place.root,
        };
        remember(session, &leftover, true)?;
        let engine = match database.engine {
            Engine::Postgres => "postgres",
            _ => "mysql",
        };
        let script = preamble(place, container, port)?
            .set("image", IMAGE)?
            .set("version", VERSION)?
            .set("source", SOURCE)?
            .set("file_sum", SUM)?
            .set("engine_name", engine)?
            .text(include_str!("adminer.sh"));
        let action = "Start Adminer";
        let result = session
            .job(action, script)
            .root(leftover.root)
            // The first time its image has to be fetched.
            .limit(300)
            .output()
            .await;
        match result {
            Ok(output) if output.exit.is_success() => return Ok(leftover),
            Ok(output) => {
                remember(session, &leftover, false)?;
                if output.exit != crate::ssh::Exit::Code(PORT_TAKEN) {
                    return Err(crate::core::failure(action, &output));
                }
            }
            Err(error) => {
                // It may have started all the same.
                end(session, &leftover).await;
                return Err(error);
            }
        }
    }
    Err(Error::new(
        ErrorCode::Remote,
        "No free port was found on the server.",
    ))
}

/// Keeps a list of what was started, so that it can be stopped after a crash.
fn remember(session: &Session, leftover: &Leftover, running: bool) -> Result<()> {
    session.core.update(|data| {
        data.leftovers.retain(|other| other != leftover);
        if running {
            data.leftovers.push(leftover.clone());
        }
        Ok(())
    })
}

/// Stops one on the server.
async fn end(session: &Session, leftover: &Leftover) {
    let place = Place {
        podman: leftover.podman,
        root: leftover.root,
    };
    let Ok(script) = preamble(place, leftover.container.is_some(), leftover.port) else {
        return;
    };
    let ended = session
        .job("Stop Adminer", script.text(include_str!("end.sh")))
        .root(leftover.root)
        .limit(30)
        .done()
        .await;
    if ended.is_ok() {
        // While VYRON is locked it stays on the list, and the next connection looks again.
        let _ = remember(session, leftover, false);
    }
}

/// The login page for a database. Never with the password.
fn address(port: u16, database: &Database) -> Result<String> {
    let kind = match database.engine {
        Engine::Postgres => "pgsql",
        _ => "server",
    };
    let place = format!("{}:{}", database.host, database.port);
    let mut url = Url::parse(&format!("http://127.0.0.1:{port}/"))
        .map_err(|_| Error::internal("The address could not be built."))?;
    url.query_pairs_mut().append_pair(kind, &place);
    Ok(url.into())
}

/// Remembers that the login of the server fits, so that the sizes and backups work too.
fn save(session: &Session, database: &Database, key: &signin::Key) -> Result<()> {
    if !database.id.is_empty() {
        return Ok(());
    }
    let known = Database {
        id: Uuid::new_v4().to_string(),
        login: DatabaseLogin::Password {
            username: key.username.clone(),
            password: Some(key.password.clone()),
        },
        ..database.clone()
    };
    session.core.update(|data| {
        data.databases.push(known);
        Ok(())
    })
}

pub(super) async fn open(
    session: &Arc<Session>,
    database: &Database,
    place: Place,
) -> Result<Window> {
    if !matches!(database.engine, Engine::Mysql | Engine::Postgres) {
        return Err(Error::new(
            ErrorCode::NotSupported,
            "Adminer does not open this kind of database.",
        )
        .with_hint("Use a tunnel and a program of your own."));
    }
    if database.host.is_empty() {
        return Err(Error::new(
            ErrorCode::NotSupported,
            "This container has no address that the server can reach.",
        ));
    }
    let keys = signin::keys(session, database, place).await?;
    if keys.is_empty() {
        return Err(signin::refused());
    }
    let probe = session.probe().await?;
    let engine = if place.podman { "podman" } else { "docker" };
    let (container, php) = (probe.has(engine), probe.has("php"));
    let leftover = match (container, php) {
        (false, false) => {
            return Err(Error::new(
                ErrorCode::NotSupported,
                "Adminer needs Docker or PHP on the server, and there is neither.",
            )
            .with_hint("Open a tunnel and use a database program on this computer."));
        }
        (true, _) => match launch(session, database, place, true).await {
            Err(_) if php => launch(session, database, place, false).await?,
            result => result?,
        },
        (false, true) => launch(session, database, place, false).await?,
    };

    let stop = CancellationToken::new();
    let opened = async {
        let passage = passage(session, "127.0.0.1", leftover.port, &stop).await?;
        let url = address(passage.port, database)?;
        for key in &keys {
            if let Some(pass) = signin::sign_in(&url, database, key).await? {
                if key.of_server {
                    save(session, database, key)?;
                }
                return Ok::<_, Error>((passage, pass));
            }
        }
        Err(signin::refused())
    };
    let (passage, pass) = match opened.await {
        Ok(opened) => opened,
        Err(error) => {
            stop.cancel();
            end(session, &leftover).await;
            return Err(error);
        }
    };
    let adminer = Adminer {
        id: session.core.next_id(),
        title: format!("{} on {}", database.name, session.server().name),
        pass,
        leftover,
        stop: stop.clone(),
        runtime: tokio::runtime::Handle::current(),
    };
    let window = adminer.window();
    take(&session.adminers).push(adminer);
    let (session, id) = (session.clone(), window.id);
    tokio::spawn(async move {
        tokio::select! {
            () = unused(&passage) => close(&session, id).await,
            () = stop.cancelled() => {}
        }
    });
    Ok(window)
}

/// Whether it is time to stop it.
fn is_idle(since: Option<Duration>) -> bool {
    since.is_some_and(|idle| idle >= IDLE)
}

async fn unused(passage: &Passage) {
    while !is_idle(passage.counts.idle_since().map(|since| since.elapsed())) {
        tokio::time::sleep(Duration::from_secs(30)).await;
    }
}

/// Stops one, on both sides.
pub(super) async fn close(session: &Session, id: u64) {
    let adminer = {
        let mut all = take(&session.adminers);
        let position = all.iter().position(|adminer| adminer.id == id);
        position.map(|position| all.remove(position))
    };
    if let Some(adminer) = adminer {
        finish(session, adminer).await;
    }
}

async fn finish(session: &Session, adminer: Adminer) {
    adminer.stop.cancel();
    session.core.emit(Event::AdminerClosed { id: adminer.id });
    end(session, &adminer.leftover).await;
}

/// Stops all of a server because VYRON was locked.
pub(crate) fn stop_all_soon(session: &Arc<Session>) {
    let runtime = take(&session.adminers)
        .first()
        .map(|adminer| adminer.runtime.clone());
    if let Some(runtime) = runtime {
        let session = session.clone();
        runtime.spawn(async move { stop_all(&session).await });
    }
}

/// Stops all of a server, before it is disconnected.
pub(crate) async fn stop_all(session: &Session) {
    let all = std::mem::take(&mut *take(&session.adminers));
    for adminer in all {
        finish(session, adminer).await;
    }
}

/// Stops what an earlier VYRON started here and could not stop.
pub(crate) async fn clean_up(session: &Session) {
    let id = session.id();
    let used: Vec<u16> = take(&session.adminers)
        .iter()
        .map(|adminer| adminer.leftover.port)
        .collect();
    let leftovers = session.core.data(|data| {
        data.leftovers
            .iter()
            .filter(|leftover| leftover.server == id && !used.contains(&leftover.port))
            .cloned()
            .collect::<Vec<_>>()
    });
    for leftover in leftovers.unwrap_or_default() {
        // Nobody should be asked for a password without having done something.
        if !leftover.root || session.server().sudo != Sudo::Ask {
            end(session, &leftover).await;
        }
    }
}

/// A window that is already logged in to its Adminer.
pub struct AdminerWindow {
    pub url: String,
    pub title: String,
    /// Names and values. They keep the login, so they belong into the window and nowhere else.
    pub cookies: Vec<(String, String)>,
}

impl std::fmt::Debug for AdminerWindow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminerWindow")
            .field("title", &self.title)
            .finish_non_exhaustive()
    }
}

impl Core {
    /// What the window of an Adminer needs.
    ///
    /// # Errors
    /// When it is no longer running, or VYRON is locked.
    pub fn adminer(&self, server: &str, id: u64) -> Result<AdminerWindow> {
        let session = self.session(server)?;
        take(&session.adminers)
            .iter()
            .find(|adminer| adminer.id == id)
            .map(|adminer| AdminerWindow {
                url: adminer.pass.url.clone(),
                title: adminer.title.clone(),
                cookies: adminer.pass.cookies.clone(),
            })
            .ok_or_else(|| Error::new(ErrorCode::NotFound, "This Adminer has ended."))
    }

    /// The window of an Adminer was closed.
    pub async fn adminer_closed(&self, id: u64) {
        for session in self.sessions() {
            close(&session, id).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secret::Secret;

    #[test]
    fn the_address_never_holds_the_password() {
        let database = Database {
            id: String::new(),
            server: String::new(),
            name: "db".into(),
            engine: Engine::Postgres,
            container: String::new(),
            host: "10.0.0.2".into(),
            port: 5432,
            login: DatabaseLogin::Password {
                username: "a&b".into(),
                password: Some(Secret::new("hunter22")),
            },
        };
        assert_eq!(
            address(4000, &database).unwrap(),
            "http://127.0.0.1:4000/?pgsql=10.0.0.2%3A5432"
        );
    }

    #[test]
    fn it_stops_after_half_an_hour_without_use() {
        assert!(!is_idle(None));
        assert!(!is_idle(Some(
            IDLE.checked_sub(Duration::from_secs(1)).unwrap()
        )));
        assert!(is_idle(Some(IDLE)));
    }
}
