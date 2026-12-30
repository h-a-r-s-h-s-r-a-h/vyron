//! The connection of one saved server: opened on demand, kept alive, repaired by itself.

use std::collections::{HashMap, HashSet};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use russh_sftp::client::SftpSession;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::{Notify, OnceCell, watch};
use tokio::time::sleep;
use tokio_util::sync::CancellationToken;

use super::{Core, Event, Job, json, take};
use crate::error::{Error, ErrorCode, Result};
use crate::files::{Names, load_names};
use crate::secret::Secret;
use crate::ssh::{
    ConnectFailure, Connection, Elevation, HostKey, Probe, Prompt, Questions, Report, Script,
    Target, connect,
};
use crate::store::{Auth, Data, Login, Server, Sudo, TrustedKey};
use crate::{databases, metrics, processes, tunnels};

/// Seconds between attempts to repair a lost connection; the last one repeats.
const BACKOFF: [u64; 5] = [1, 2, 5, 10, 30];
/// More jump hosts than this are a loop.
const MAX_JUMPS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    #[default]
    Disconnected,
    Connecting,
    Connected,
    Reconnecting,
    Failed,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Status {
    pub state: State,
    pub error: Option<Error>,
    /// The key the user has to decide about.
    pub host_key: Option<HostKey>,
    /// Seconds until the next attempt.
    pub retry_in: Option<u64>,
}

/// What exists only while a connection is up.
pub(crate) struct Live {
    pub connection: Arc<Connection>,
    probe: OnceCell<Probe>,
    sftp: OnceCell<Arc<SftpSession>>,
    root_sftp: OnceCell<Arc<SftpSession>>,
    names: OnceCell<Arc<Names>>,
    logged: Mutex<HashSet<String>>,
}

impl std::fmt::Debug for Live {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Live").finish_non_exhaustive()
    }
}

impl Live {
    pub(super) fn first_time(&self, action: &str) -> bool {
        take(&self.logged).insert(action.to_owned())
    }
}

/// Where to connect, looked up in the vault. Kept while connected, because a connection has to
/// be repaired also while the vault is locked.
type Resolved = (Target, Vec<TrustedKey>);

pub struct Session {
    pub(crate) core: Core,
    server: Mutex<Server>,
    status: Mutex<Status>,
    report: Mutex<Report>,
    live: Mutex<Option<Arc<Live>>>,
    /// Stops the task that keeps the connection.
    running: Mutex<Option<CancellationToken>>,
    retry: Notify,
    target: Mutex<Option<Resolved>>,
    sudo_password: Mutex<Option<Secret>>,
    /// Login passwords that are not saved, by the text that asked for them.
    typed: Mutex<HashMap<String, Secret>>,
    pub(crate) metrics: metrics::State,
    pub(crate) processes: Mutex<processes::Times>,
    pub(crate) tunnels: Mutex<HashMap<String, tunnels::Running>>,
    pub(crate) adminers: Mutex<Vec<databases::Adminer>>,
    changes: watch::Sender<State>,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("server", &self.id())
            .field("state", &self.status().state)
            .finish_non_exhaustive()
    }
}

struct AskUser<'a>(&'a Session);

impl Questions for AskUser<'_> {
    fn ask<'a>(
        &'a self,
        title: &'a str,
        prompts: &'a [Prompt],
    ) -> Pin<Box<dyn Future<Output = Option<Vec<Secret>>> + Send + 'a>> {
        Box::pin(async move { self.0.core.ask(&self.0.id(), title, prompts).await })
    }

    /// Asks once and remembers while connected, or every repair would ask again.
    fn missing<'a>(
        &'a self,
        text: &'a str,
    ) -> Pin<Box<dyn Future<Output = Option<Secret>> + Send + 'a>> {
        Box::pin(async move {
            if let Some(answer) = take(&self.0.typed).get(text) {
                return Some(answer.clone());
            }
            let prompt = Prompt {
                text: text.to_owned(),
                echo: false,
            };
            let answer = self.ask(&self.0.server().name, &[prompt]).await?.pop()?;
            take(&self.0.core.0.redactor).add(&answer);
            take(&self.0.typed).insert(text.to_owned(), answer.clone());
            Some(answer)
        })
    }
}

fn not_connected() -> Error {
    Error::new(ErrorCode::Disconnected, "This server is not connected.")
        .with_hint("Connect to it and try again.")
}

/// Whether trying again could help. A refused login repeated by itself would lock the account.
fn worth_repeating(error: &Error) -> bool {
    matches!(
        error.code,
        ErrorCode::Unreachable | ErrorCode::Disconnected | ErrorCode::Timeout
    )
}

/// Looks up the login and the jump hosts of a server.
pub(crate) fn resolve(data: &Data, server: &Server, depth: usize) -> Result<Target> {
    if depth > MAX_JUMPS {
        return Err(Error::invalid_input("The jump hosts form a circle.")
            .with_hint("Edit the server and choose another jump host."));
    }
    let (username, auth) = match &server.login {
        Login::Own { username, auth } => (username, auth),
        Login::Identity { id } => data
            .identities
            .iter()
            .find(|identity| identity.id == *id)
            .map(|identity| (&identity.username, &identity.auth))
            .ok_or_else(|| Error::new(ErrorCode::NotFound, "The saved login no longer exists."))?,
    };
    let jump = match &server.jump {
        None => None,
        Some(id) => {
            let via = data
                .servers
                .iter()
                .find(|server| server.id == *id)
                .ok_or_else(|| {
                    Error::new(ErrorCode::NotFound, "The jump host no longer exists.")
                })?;
            Some(Box::new(resolve(data, via, depth + 1)?))
        }
    };
    Ok(Target {
        host: server.host.clone(),
        port: server.port,
        username: username.clone(),
        auth: auth.clone(),
        keepalive: Duration::from_secs(server.keepalive_seconds.into()),
        legacy_algorithms: server.legacy_algorithms,
        jump,
    })
}

impl Session {
    pub(super) fn new(core: Core, server: Server) -> Self {
        Self {
            core,
            server: Mutex::new(server),
            status: Mutex::default(),
            report: Mutex::default(),
            live: Mutex::default(),
            running: Mutex::default(),
            retry: Notify::new(),
            target: Mutex::default(),
            sudo_password: Mutex::default(),
            typed: Mutex::default(),
            metrics: metrics::State::default(),
            processes: Mutex::default(),
            tunnels: Mutex::default(),
            adminers: Mutex::default(),
            changes: watch::Sender::default(),
        }
    }

    #[must_use]
    pub fn id(&self) -> String {
        take(&self.server).id.clone()
    }

    #[must_use]
    pub fn server(&self) -> Server {
        take(&self.server).clone()
    }

    pub(super) fn set_server(&self, server: Server) {
        *take(&self.server) = server;
    }

    #[must_use]
    pub fn status(&self) -> Status {
        take(&self.status).clone()
    }

    pub(crate) fn check_writable(&self) -> Result<()> {
        if self.server().read_only {
            return Err(Error::new(
                ErrorCode::ServerReadOnly,
                "This server is locked against changes.",
            )
            .with_hint("Switch off \"Read-only\" in the settings of the server first."));
        }
        Ok(())
    }

    fn set_status(&self, status: Status) {
        *take(&self.status) = status.clone();
        self.changes.send_replace(status.state);
        self.core.emit(Event::Status {
            server: self.id(),
            status,
        });
    }

    fn set_state(&self, state: State) {
        self.set_status(Status {
            state,
            ..Status::default()
        });
    }

    /// Tells whoever waits for the connection.
    pub(crate) fn watch_state(&self) -> watch::Receiver<State> {
        self.changes.subscribe()
    }

    /// The open connection.
    pub(crate) fn live(&self) -> Result<Arc<Live>> {
        take(&self.live)
            .as_ref()
            .filter(|live| !live.connection.is_closed())
            .cloned()
            .ok_or_else(not_connected)
    }

    /// Prepares a command. `action` is what the activity log calls it.
    pub fn job<'a>(&'a self, action: &'a str, script: Script) -> Job<'a> {
        Job::new(self, action, script)
    }

    /// What the server is and has.
    pub(crate) async fn probe(&self) -> Result<Probe> {
        let live = self.live()?;
        live.probe
            .get_or_try_init(|| async {
                let text = self
                    .job("Look at the server", Probe::script())
                    .limit(30)
                    .text()
                    .await?;
                Ok(Probe::parse(&text))
            })
            .await
            .cloned()
    }

    /// The file service of this connection; the one for root is opened when first needed.
    pub(crate) async fn sftp(&self, root: bool) -> Result<Arc<SftpSession>> {
        let live = self.live()?;
        let cell = if root { &live.root_sftp } else { &live.sftp };
        let result = cell
            .get_or_try_init(|| async {
                let elevation = if root {
                    self.elevation().await?
                } else {
                    Elevation::None
                };
                live.connection.sftp(&elevation).await.map(Arc::new)
            })
            .await
            .cloned();
        if matches!(&result, Err(error) if error.code == ErrorCode::SudoRefused) {
            self.forget_sudo_password();
        }
        result
    }

    /// Names of users and groups, read once per connection.
    pub(crate) async fn names(&self) -> Result<Arc<Names>> {
        let live = self.live()?;
        live.names
            .get_or_try_init(|| async { load_names(self).await.map(Arc::new) })
            .await
            .cloned()
    }

    pub(super) fn forget_sudo_password(&self) {
        *take(&self.sudo_password) = None;
    }

    /// How to become root on this server. Boxed, because finding out runs a job itself.
    pub(crate) fn elevation(&self) -> Pin<Box<dyn Future<Output = Result<Elevation>> + Send + '_>> {
        Box::pin(self.find_elevation())
    }

    async fn find_elevation(&self) -> Result<Elevation> {
        if self.probe().await?.uid == 0 {
            return Ok(Elevation::None);
        }
        match self.server().sudo {
            Sudo::Passwordless => Ok(Elevation::Sudo),
            Sudo::Saved { password } => Ok(Elevation::SudoPassword(password)),
            Sudo::None => Err(Error::new(
                ErrorCode::SudoRefused,
                "This action needs sudo, which is switched off for this server.",
            )
            .with_hint("Edit the server and choose how sudo works there.")),
            Sudo::Ask => {
                if let Some(password) = take(&self.sudo_password).clone() {
                    return Ok(Elevation::SudoPassword(password));
                }
                let prompt = Prompt {
                    text: format!("sudo password on {}", self.server().name),
                    echo: false,
                };
                let password = self
                    .core
                    .ask(&self.id(), "This action needs sudo", &[prompt])
                    .await
                    .and_then(|mut answers| answers.pop())
                    .ok_or_else(|| Error::new(ErrorCode::Cancelled, "Cancelled."))?;
                take(&self.core.0.redactor).add(&password);
                *take(&self.sudo_password) = Some(password.clone());
                Ok(Elevation::SudoPassword(password))
            }
        }
    }

    /// Starts connecting; what happens then is told through events.
    ///
    /// # Errors
    /// When the login or a jump host of the server is missing.
    pub fn connect(self: &Arc<Self>) -> Result<()> {
        let mut running = take(&self.running);
        if running.is_some() {
            self.retry.notify_one();
            return Ok(());
        }
        let resolved = self.core.data(|data| {
            resolve(data, &self.server(), 0).map(|target| (target, data.trusted_keys.clone()))
        })??;
        *take(&self.target) = Some(resolved);
        let stop = CancellationToken::new();
        *running = Some(stop.clone());
        drop(running);
        self.set_state(State::Connecting);
        let session = self.clone();
        tokio::spawn(async move {
            let last = session.keep(&stop).await;
            if let Some(live) = take(&session.live).take() {
                tokio::spawn(async move { live.connection.disconnect().await });
            }
            // A newer task may already have taken over after a disconnect.
            if !stop.is_cancelled() {
                tunnels::stop_all(&session);
                databases::stop_all(&session).await;
                *take(&session.running) = None;
                *take(&session.target) = None;
                session.set_status(last);
            }
        });
        Ok(())
    }

    /// Ends the connection and forgets what was only typed.
    pub async fn disconnect(&self) {
        tunnels::stop_all(self);
        // Without a connection they stay noted, and the next one stops them.
        databases::stop_all(self).await;
        let stop = take(&self.running).take();
        if let Some(stop) = stop {
            stop.cancel();
        }
        let live = take(&self.live).take();
        self.forget_sudo_password();
        take(&self.typed).clear();
        *take(&self.target) = None;
        if let Some(live) = live {
            live.connection.disconnect().await;
        }
        if self.status().state != State::Disconnected {
            self.set_state(State::Disconnected);
        }
    }

    /// Connects and connects again until it is stopped or it makes no sense. Returns the final
    /// status.
    async fn keep(self: &Arc<Self>, stop: &CancellationToken) -> Status {
        let mut attempt = 0;
        let mut was_connected = false;
        loop {
            let result = tokio::select! {
                result = self.attempt() => result,
                () = stop.cancelled() => return Status::default(),
            };
            let error = match result {
                Ok(connection) => {
                    let first = !was_connected;
                    (attempt, was_connected) = (0, true);
                    let live = Arc::new(Live {
                        connection: Arc::new(connection),
                        probe: OnceCell::new(),
                        sftp: OnceCell::new(),
                        root_sftp: OnceCell::new(),
                        names: OnceCell::new(),
                        logged: Mutex::default(),
                    });
                    *take(&self.live) = Some(live.clone());
                    self.set_state(State::Connected);
                    let session = self.clone();
                    tokio::spawn(async move {
                        if let Ok(probe) = session.probe().await {
                            session.core.emit(Event::Probe {
                                server: session.id(),
                                probe,
                            });
                        }
                        if first {
                            databases::clean_up(&session).await;
                            tunnels::start_automatic(&session).await;
                        }
                    });
                    tokio::select! {
                        () = live.connection.closed() => {}
                        () = stop.cancelled() => return Status::default(),
                    }
                    *take(&self.live) = None;
                    Error::new(ErrorCode::Disconnected, "The connection was lost.")
                }
                Err(ConnectFailure::HostKey(key)) => {
                    let code = if key.trusted_fingerprint.is_some() {
                        ErrorCode::HostKeyChanged
                    } else {
                        ErrorCode::HostKeyUnknown
                    };
                    return Status {
                        state: State::Failed,
                        error: Some(Error::new(code, "The host key has to be checked.")),
                        host_key: Some(*key),
                        retry_in: None,
                    };
                }
                Err(ConnectFailure::Other(error)) => error,
            };
            if !was_connected || !worth_repeating(&error) {
                return Status {
                    state: State::Failed,
                    error: Some(error),
                    ..Status::default()
                };
            }
            let wait = BACKOFF[attempt.min(BACKOFF.len() - 1)];
            attempt += 1;
            self.set_status(Status {
                state: State::Reconnecting,
                error: Some(error),
                host_key: None,
                retry_in: Some(wait),
            });
            tokio::select! {
                () = sleep(Duration::from_secs(wait)) => {}
                () = self.retry.notified() => {}
                () = stop.cancelled() => return Status::default(),
            }
        }
    }

    async fn attempt(&self) -> std::result::Result<Connection, ConnectFailure> {
        let Some((target, trusted)) = take(&self.target).clone() else {
            return Err(not_connected().into());
        };
        let mut report = Report::default();
        let result = connect(&target, &trusted, &AskUser(self), &mut report).await;
        *take(&self.report) = report;
        if matches!(&result, Err(ConnectFailure::Other(error)) if error.code != ErrorCode::Unreachable)
        {
            take(&self.typed).clear();
        }
        result
    }

    /// Text about the last attempt that can be passed on. Holds no secret.
    fn diagnostics(&self, hide_host: bool) -> String {
        let report = take(&self.report).clone();
        let status = self.status();
        let list = |items: &[String]| {
            if items.is_empty() {
                "-".to_owned()
            } else {
                items.join(", ")
            }
        };
        let tried: Vec<String> = report.tried.iter().map(ToString::to_string).collect();
        let stage = serde_json::to_value(report.stage)
            .ok()
            .and_then(|stage| stage.as_str().map(str::to_owned))
            .unwrap_or_default();
        let mut lines = vec![
            format!("VYRON {} on {}", crate::VERSION, std::env::consts::OS),
            format!("Time: {} (seconds since 1970)", crate::history::now()),
            format!("Server: {}:{}", report.host, report.port),
            format!("User: {}", report.username),
            format!("Last stage reached: {stage}"),
            format!("Login methods tried: {}", list(&tried)),
            format!(
                "Login methods the server still accepts: {}",
                list(&report.accepted_methods)
            ),
            format!(
                "Algorithms offered by the server: {}",
                list(&report.offered_algorithms)
            ),
        ];
        if let Some(error) = status.error {
            lines.push(format!("Error: {} ({})", error.message, error.code));
            lines.extend(error.detail.map(|detail| format!("Detail: {detail}")));
        }
        let text = self.core.redact(&lines.join("\n"));
        if hide_host && !report.host.is_empty() {
            text.replace(&report.host, "[host]")
        } else {
            text
        }
    }

    /// Lets a new key log in, and returns the login that uses it.
    async fn install_key(&self) -> Result<Auth> {
        let (private_key, public_line) = crate::ssh::generate_key("vyron")?;
        let script = Script::new("umask 077\nmkdir -p ~/.ssh && cd ~/.ssh || exit 1\nkey=")
            .arg(&public_line)?
            // A last line without its end would swallow the new key.
            .text(
                "\n[ -s authorized_keys ] && [ -n \"$(tail -c 1 authorized_keys)\" ] && echo >> authorized_keys
grep -qxF -- \"$key\" authorized_keys 2>/dev/null || printf '%s\\n' \"$key\" >> authorized_keys || exit 1
chmod go-w ~ && chmod 700 ~/.ssh && chmod 600 authorized_keys
command -v restorecon >/dev/null 2>&1 && restorecon -R ~/.ssh >/dev/null 2>&1
true",
            );
        self.job("Install a login key", script).done().await?;
        Ok(Auth::Key {
            private_key,
            passphrase: None,
        })
    }

    /// Creates a key, installs it, proves that it works, and only then switches to it.
    async fn use_key(self: &Arc<Self>) -> Result<()> {
        let auth = self.install_key().await?;
        let (mut target, trusted) = self.core.data(|data| {
            resolve(data, &self.server(), 0).map(|target| (target, data.trusted_keys.clone()))
        })??;
        target.auth = auth.clone();
        let username = target.username.clone();
        match connect(&target, &trusted, &AskUser(self), &mut Report::default()).await {
            Ok(connection) => connection.disconnect().await,
            Err(_) => {
                return Err(Error::new(
                    ErrorCode::AuthFailed,
                    "The server does not accept the new key, so nothing was switched.",
                )
                .with_hint("Key logins may be disabled in the SSH settings of the server."));
            }
        }
        let id = self.id();
        self.core.update(|data| {
            if let Some(server) = data.servers.iter_mut().find(|server| server.id == id) {
                server.login = Login::Own { username, auth };
            }
            Ok(())
        })?;
        self.core.emit(Event::ServersChanged);
        Ok(())
    }
}

/// Requests about the connection itself.
#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(super) enum Request {
    Connect,
    Disconnect,
    Status,
    Probe,
    Diagnostics {
        hide_host: bool,
    },
    /// Creates a key pair, installs it and switches the server to it.
    UseKey,
}

impl super::Request for Request {
    fn changes(&self) -> bool {
        matches!(self, Self::UseKey)
    }

    async fn handle(self, session: &Arc<Session>) -> Result<Value> {
        match self {
            Self::Connect => session.connect().and_then(json),
            Self::Disconnect => {
                session.disconnect().await;
                json(())
            }
            Self::Status => json(session.status()),
            Self::Probe => json(session.probe().await?),
            Self::Diagnostics { hide_host } => json(session.diagnostics(hide_host)),
            Self::UseKey => json(session.use_key().await?),
        }
    }
}
