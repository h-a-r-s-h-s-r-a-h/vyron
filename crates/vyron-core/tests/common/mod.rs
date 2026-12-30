//! A running core for integration tests: vault in a temporary folder, key in memory, events in
//! a list, questions answered by a table.
#![allow(dead_code, reason = "each test program uses a part of it")]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use vyron_core::core::{Core, End, Event, State, StreamMessage};
use vyron_core::error::{Error, Result};
use vyron_core::vault::KeyStore;
use vyron_testkit::{Account, SshServer};
use zeroize::Zeroizing;

struct Forgetful;

impl KeyStore for Forgetful {
    fn load(&self) -> Result<Option<Zeroizing<[u8; 32]>>> {
        Ok(None)
    }
    fn save(&self, _: &Zeroizing<[u8; 32]>) -> Result<()> {
        Ok(())
    }
    fn delete(&self) -> Result<()> {
        Ok(())
    }
}

pub struct App {
    pub core: Core,
    pub folder: tempfile::TempDir,
    pub events: Arc<Mutex<Vec<Event>>>,
}

impl App {
    pub fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let events = Arc::new(Mutex::new(Vec::new()));
        let list = events.clone();
        let core = Core::new(
            folder.path().to_owned(),
            Box::new(Forgetful),
            move |event| {
                list.lock().unwrap().push(event);
            },
        )
        .unwrap();
        core.vault().create(None).unwrap();
        Self {
            core,
            folder,
            events,
        }
    }

    pub async fn app(&self, request: Value) -> Result<Value> {
        self.core.call("app", None, request).await
    }

    pub async fn on(&self, server: &str, area: &str, request: Value) -> Result<Value> {
        self.core.call(area, Some(server), request).await
    }

    /// Like [`Self::on`], for requests that must work.
    pub async fn ok(&self, server: &str, area: &str, request: Value) -> Value {
        let text = request.to_string();
        self.on(server, area, request)
            .await
            .unwrap_or_else(|error| panic!("{text}: {error:?}"))
    }

    /// Saves a rig server. `extra` overrides fields.
    pub async fn save(&self, server: &SshServer, account: Account, extra: Value) -> String {
        let mut fields = json!({
            "id": "", "name": "rig", "host": server.host(), "port": server.port(),
            "login": { "kind": "own", "username": account.name,
                       "auth": { "kind": "password", "password": account.password } },
            "sudo": { "kind": "saved", "password": account.password },
        });
        for (name, value) in extra.as_object().unwrap() {
            fields[name] = value.clone();
        }
        let id = self
            .app(json!({ "do": "save_server", "server": fields }))
            .await
            .unwrap();
        id.as_str().unwrap().to_owned()
    }

    pub fn state(&self, server: &str) -> State {
        self.core.session(server).unwrap().status().state
    }

    pub async fn wait_for(&self, server: &str, state: State) {
        let until = Instant::now() + Duration::from_secs(40);
        while self.state(server) != state {
            assert!(
                Instant::now() < until,
                "still {:?}",
                self.core.session(server).unwrap().status()
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// Accepts the host key and connects, as the user would.
    pub async fn connect(&self, server: &str) {
        self.ok(server, "server", json!({ "do": "connect" })).await;
        let until = Instant::now() + Duration::from_secs(40);
        loop {
            let status = self.core.session(server).unwrap().status();
            match (status.state, status.host_key) {
                (State::Connected, _) => return,
                (State::Failed, Some(key)) => {
                    self.app(json!({ "do": "trust_key", "host": key.host, "port": key.port, "key": key.key }))
                        .await
                        .unwrap();
                    self.ok(server, "server", json!({ "do": "connect" })).await;
                }
                (State::Failed, None) => panic!("{:?}", status.error),
                _ => {}
            }
            assert!(Instant::now() < until, "connecting takes too long");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    /// Saves and connects.
    pub async fn open(&self, server: &SshServer, account: Account) -> String {
        let id = self.save(server, account, json!({})).await;
        self.connect(&id).await;
        id
    }

    /// Opens a stream and collects what it says.
    pub fn watch(&self, server: &str, request: Value) -> Result<Watched> {
        let text = Arc::new(Mutex::new(Vec::new()));
        let end = Arc::new(Mutex::new(None));
        let (to_text, to_end) = (text.clone(), end.clone());
        let id = self
            .core
            .open_stream(server, request, move |message| match message {
                StreamMessage::Output(bytes) => to_text.lock().unwrap().extend(bytes),
                StreamMessage::End(end) => *to_end.lock().unwrap() = Some(end),
            })?;
        Ok(Watched { id, text, end })
    }

    /// Waits for the next question and answers it.
    pub async fn answer(&self, text: &str) -> String {
        let until = Instant::now() + Duration::from_secs(20);
        let (id, title) = loop {
            let found = self
                .events
                .lock()
                .unwrap()
                .iter()
                .find_map(|event| match event {
                    Event::Question { id, prompts, .. } => Some((*id, prompts[0].text.clone())),
                    _ => None,
                });
            if let Some(found) = found {
                break found;
            }
            assert!(Instant::now() < until, "no question came");
            tokio::time::sleep(Duration::from_millis(10)).await;
        };
        self.events.lock().unwrap().clear();
        self.app(json!({ "do": "answer", "id": id, "answers": [text] }))
            .await
            .unwrap();
        title
    }
}

/// A run that is watched.
pub struct Watched {
    pub id: u64,
    text: Arc<Mutex<Vec<u8>>>,
    end: Arc<Mutex<Option<End>>>,
}

impl Watched {
    pub fn said(&self) -> String {
        String::from_utf8_lossy(&self.text.lock().unwrap()).into_owned()
    }

    pub async fn wait_for(&self, text: &str) {
        let until = Instant::now() + Duration::from_secs(20);
        while !self.said().contains(text) {
            assert!(Instant::now() < until, "no {text} in {}", self.said());
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    pub async fn over(&self) -> End {
        let until = Instant::now() + Duration::from_secs(60);
        loop {
            if let Some(end) = self.end.lock().unwrap().clone() {
                return end;
            }
            assert!(Instant::now() < until, "still running: {}", self.said());
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
}

pub fn code(result: Result<Value>) -> String {
    result.map_or_else(
        |error: Error| error.code.to_string(),
        |value| value.to_string(),
    )
}
