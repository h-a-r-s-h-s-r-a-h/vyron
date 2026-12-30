//! The running app without its windows: the vault, the connections, the history.
//!
//! The desktop shell passes every request to [`Core::call`] as an area, a server and a JSON
//! object. The core reads it into a typed request, refuses it when the vault is locked or the
//! server is read-only, and answers with JSON. That one entrance is why no action can forget
//! those checks.

mod app;
mod job;
mod local;
mod session;
mod sshconfig;
mod stream;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokio::sync::oneshot;

use crate::error::{Error, ErrorCode, Result};
use crate::history::{BlobKey, History, Run, Spike};
use crate::redact::Redactor;
use crate::secret::Secret;
use crate::ssh::{Probe, Prompt};
use crate::store::{Data, Server};
use crate::transfer::{self, Transfers};
use crate::vault::{IdleLock, KeyStore, Status as VaultStatus, Vault};

pub use crate::databases::AdminerWindow;
pub use job::Job;
pub(crate) use job::failure;
pub(crate) use session::resolve;
pub use session::{Session, State, Status};
pub(crate) use stream::Command;
pub use stream::{End, StreamMessage};

/// How long a question to the user stays open.
const QUESTION_TIMEOUT: Duration = Duration::from_secs(300);

/// What the interface is told without having asked.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    /// A connection changed its state.
    Status { server: String, status: Status },
    /// The tools of a server are known.
    Probe { server: String, probe: Probe },
    /// Something has to be asked; answered with the request `answer`.
    Question {
        id: u64,
        server: String,
        title: String,
        prompts: Vec<Prompt>,
    },
    /// A question that no longer needs an answer.
    QuestionClosed { id: u64 },
    /// The saved servers or logins changed.
    ServersChanged,
    /// Progress of an upload or download.
    Transfer { transfer: transfer::View },
    /// A file is already there; answered with the request `resolve`.
    Conflict { conflict: transfer::Conflict },
    /// A run of a project started, went on or ended.
    Run { run: Run },
    /// A server is overloaded, or no longer.
    Spike { spike: Spike },
    /// Tunnels of a server started or ended.
    Tunnels { server: String },
    /// One that should start by itself did not.
    TunnelFailed {
        server: String,
        name: String,
        error: Error,
    },
    /// An Adminer ended; its window has to go.
    AdminerClosed { id: u64 },
    /// A conflict that no longer needs an answer.
    ConflictClosed { id: u64 },
}

type Listener = Box<dyn Fn(Event) + Send + Sync>;

pub(crate) struct Inner {
    vault: Mutex<Vault>,
    idle: Mutex<IdleLock>,
    history: History,
    sessions: Mutex<HashMap<String, Arc<Session>>>,
    questions: Mutex<HashMap<u64, oneshot::Sender<Option<Vec<Secret>>>>>,
    next_id: AtomicU64,
    pub(crate) transfers: Transfers,
    streams: Mutex<HashMap<u64, stream::Stream>>,
    /// What runs for each project.
    pub(crate) runs: Mutex<HashMap<String, Run>>,
    /// Kept while the vault is locked, because running commands still write to the log.
    redactor: Mutex<Redactor>,
    listener: Listener,
}

#[derive(Clone)]
pub struct Core(pub(crate) Arc<Inner>);

impl std::fmt::Debug for Core {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Core").finish_non_exhaustive()
    }
}

/// A request of one area. Every variant says whether it changes the server.
pub(crate) trait Request: DeserializeOwned {
    /// Requests that change something are refused on read-only servers.
    fn changes(&self) -> bool;
    fn handle(self, session: &Arc<Session>) -> impl Future<Output = Result<Value>> + Send;
}

// A panic elsewhere must not make the app unusable; the guarded values are always whole.
pub(crate) fn take<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Turns an answer into JSON.
pub(crate) fn json(value: impl Serialize) -> Result<Value> {
    serde_json::to_value(value).map_err(|_| Error::internal("The answer could not be written."))
}

/// Reads a request. The parser's text is left out: it can quote a value, and that may be secret.
pub(crate) fn read<T: DeserializeOwned>(request: Value) -> Result<T> {
    serde_json::from_value(request)
        .map_err(|_| Error::invalid_input("VYRON did not understand this request."))
}

impl Core {
    /// `listener` receives the events; it must not block.
    ///
    /// # Errors
    /// When not even a history in memory can be created.
    pub fn new(
        folder: PathBuf,
        keys: Box<dyn KeyStore>,
        listener: impl Fn(Event) + Send + Sync + 'static,
    ) -> Result<Self> {
        // A broken history file must not keep the user away from the servers.
        let history = History::open(&folder).or_else(|_| History::in_memory())?;
        Ok(Self(Arc::new(Inner {
            vault: Mutex::new(Vault::new(folder, keys)),
            idle: Mutex::new(IdleLock::new(SystemTime::now())),
            history,
            sessions: Mutex::default(),
            questions: Mutex::default(),
            next_id: AtomicU64::new(1),
            transfers: Transfers::default(),
            streams: Mutex::default(),
            runs: Mutex::default(),
            redactor: Mutex::default(),
            listener: Box::new(listener),
        })))
    }

    /// Direct access for the actions of the vault itself. Key derivation takes a moment.
    pub fn vault(&self) -> MutexGuard<'_, Vault> {
        take(&self.0.vault)
    }

    #[must_use]
    pub fn history(&self) -> &History {
        &self.0.history
    }

    pub(crate) fn emit(&self, event: Event) {
        (self.0.listener)(event);
    }

    pub(crate) fn next_id(&self) -> u64 {
        self.0.next_id.fetch_add(1, Ordering::Relaxed)
    }

    /// Reads from the open vault.
    pub(crate) fn data<T>(&self, read: impl FnOnce(&Data) -> T) -> Result<T> {
        self.vault().data().map(read)
    }

    /// Changes the vault and what depends on it.
    pub(crate) fn update<T>(&self, change: impl FnOnce(&mut Data) -> Result<T>) -> Result<T> {
        let result = self.vault().update(change)?;
        self.refresh_secrets();
        Ok(result)
    }

    /// Encrypts content of the history. Created when it is first needed.
    pub(crate) fn blob_key(&self) -> Result<BlobKey> {
        if let Some(key) = self.data(|data| data.history_key.clone())? {
            return BlobKey::from_secret(&key);
        }
        let key = BlobKey::generate()?;
        self.update(|data| {
            data.history_key = Some(key.clone());
            Ok(())
        })?;
        BlobKey::from_secret(&key)
    }

    /// Learns the secrets of the vault, so that they can be removed from logs.
    fn refresh_secrets(&self) {
        if let Ok(redactor) = self.data(Redactor::from_data) {
            *take(&self.0.redactor) = redactor;
        }
    }

    /// Removes known secrets.
    #[must_use]
    pub fn redact(&self, text: &str) -> String {
        take(&self.0.redactor).clean(text)
    }

    /// The user did something; restarts the clock of the auto-lock.
    pub fn input(&self) {
        take(&self.0.idle).input(SystemTime::now());
    }

    /// Locks when it is time to. Returns whether it did.
    #[must_use]
    pub fn tick(&self) -> bool {
        let settings = {
            let vault = self.vault();
            vault
                .data()
                .ok()
                .filter(|_| vault.has_app_lock())
                .map(|data| data.settings.clone())
        };
        // The clock also runs while there is nothing to lock, or unlocking would look like
        // waking up.
        let due = take(&self.0.idle).tick(SystemTime::now(), &settings.clone().unwrap_or_default());
        if due && settings.is_some() {
            self.lock();
            return matches!(self.vault().status(), Ok(VaultStatus::Locked));
        }
        false
    }

    /// Locks the vault and forgets passwords that were only typed. Connections stay open, so
    /// that a running deploy is not cut off; nobody can use them while the vault is locked.
    pub fn lock(&self) {
        self.vault().lock();
        for session in self.sessions() {
            // Nobody should use them while VYRON is locked.
            crate::databases::stop_all_soon(&session);
            session.forget_sudo_password();
        }
    }

    /// Asks the user. `None` when nobody answered.
    pub(crate) async fn ask(
        &self,
        server: &str,
        title: &str,
        prompts: &[Prompt],
    ) -> Option<Vec<Secret>> {
        let id = self.next_id();
        let (send, receive) = oneshot::channel();
        take(&self.0.questions).insert(id, send);
        // Also runs when the login is cancelled while the question is open.
        let _close = CloseQuestion(self, id);
        self.emit(Event::Question {
            id,
            server: server.to_owned(),
            title: title.to_owned(),
            prompts: prompts.to_vec(),
        });
        tokio::time::timeout(QUESTION_TIMEOUT, receive)
            .await
            .ok()?
            .ok()?
    }

    /// The live state of a saved server.
    ///
    /// # Errors
    /// `NotFound`, or `VaultLocked`.
    pub fn session(&self, server: &str) -> Result<Arc<Session>> {
        let saved = self.server(server)?;
        let mut sessions = take(&self.0.sessions);
        let session = sessions
            .entry(server.to_owned())
            .or_insert_with(|| Arc::new(Session::new(self.clone(), saved.clone())));
        session.set_server(saved);
        Ok(session.clone())
    }

    /// A saved server.
    pub(crate) fn server(&self, id: &str) -> Result<Server> {
        self.data(|data| data.servers.iter().find(|server| server.id == id).cloned())?
            .ok_or_else(|| Error::new(ErrorCode::NotFound, "This server no longer exists."))
    }

    /// Answers one request of the interface.
    ///
    /// # Errors
    /// `VaultLocked`, `ServerReadOnly`, `InvalidInput`, or what the action itself reports.
    pub async fn call(&self, area: &str, server: Option<&str>, request: Value) -> Result<Value> {
        // What the interface asks by itself must not keep the app unlocked.
        let by_itself = area == "metrics"
            || (area == "processes" && matches!(request["do"].as_str(), Some("list" | "ports")))
            || (area == "services" && request["do"] == "list")
            || (area == "tunnels" && request["do"] == "list")
            || (area == "docker" && matches!(request["do"].as_str(), Some("list" | "stats")));
        if !by_itself {
            self.input();
        }
        if area == "app" {
            return read::<app::Request>(request)?.handle(self).await;
        }
        let session = self.session(server.unwrap_or_default())?;
        match area {
            "server" => dispatch::<session::Request>(&session, request).await,
            "disks" => dispatch::<crate::disks::Request>(&session, request).await,
            "host" => dispatch::<crate::host::Request>(&session, request).await,
            "network" => dispatch::<crate::network::Request>(&session, request).await,
            "security" => dispatch::<crate::security::Request>(&session, request).await,
            "sync" => dispatch::<crate::sync::Request>(&session, request).await,
            "users" => dispatch::<crate::users::Request>(&session, request).await,
            "cron" => dispatch::<crate::cron::Request>(&session, request).await,
            "firewall" => dispatch::<crate::firewall::Request>(&session, request).await,
            "packages" => dispatch::<crate::packages::Request>(&session, request).await,
            "snippets" => dispatch::<crate::snippets::Request>(&session, request).await,
            "web" => dispatch::<crate::web::Request>(&session, request).await,
            "services" => dispatch::<crate::services::Request>(&session, request).await,
            "logs" => dispatch::<crate::logs::Request>(&session, request).await,
            "databases" => dispatch::<crate::databases::Request>(&session, request).await,
            "tunnels" => dispatch::<crate::tunnels::Request>(&session, request).await,
            "docker" => dispatch::<crate::docker::Request>(&session, request).await,
            "files" => dispatch::<crate::files::Request>(&session, request).await,
            "metrics" => dispatch::<crate::metrics::Request>(&session, request).await,
            "processes" => dispatch::<crate::processes::Request>(&session, request).await,
            "projects" => dispatch::<crate::projects::Request>(&session, request).await,
            "git" => dispatch::<crate::git::Request>(&session, request).await,
            "transfers" => dispatch::<crate::transfer::Request>(&session, request).await,
            "terminals" => dispatch::<stream::Request>(&session, request).await,
            _ => Err(Error::invalid_input("VYRON has no such area.")),
        }
    }

    pub(crate) fn sessions(&self) -> Vec<Arc<Session>> {
        take(&self.0.sessions).values().cloned().collect()
    }

    /// Ends every connection, for when the app closes.
    pub async fn shut_down(&self) {
        // At once, because the time for it is short.
        let mut all = tokio::task::JoinSet::new();
        for session in self.sessions() {
            all.spawn(async move { session.disconnect().await });
        }
        all.join_all().await;
    }
}

struct CloseQuestion<'a>(&'a Core, u64);

impl Drop for CloseQuestion<'_> {
    fn drop(&mut self) {
        take(&self.0.0.questions).remove(&self.1);
        self.0.emit(Event::QuestionClosed { id: self.1 });
    }
}

async fn dispatch<R: Request>(session: &Arc<Session>, request: Value) -> Result<Value> {
    let request: R = read(request)?;
    if request.changes() {
        session.check_writable()?;
    }
    request.handle(session).await
}
