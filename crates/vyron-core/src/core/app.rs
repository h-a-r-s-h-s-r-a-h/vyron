//! Requests that are not about one connected server: what is saved, and the activity log.

use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{Value, json as object};
use uuid::Uuid;

use super::session::resolve;
use super::{Core, Event, json, sshconfig, take};
use crate::error::{Error, ErrorCode, Result};
use crate::secret::Secret;
use crate::ssh::read_key;
use crate::store::{
    Auth, Data, GitAccount, GitAuth, Identity, Login, Project, Server, Snippet, Sudo, TrustedKey,
    check_username, hide, restore,
};
use crate::transfer::Choice;

/// Larger files are not private keys.
const MAX_KEY_FILE: u64 = 256 * 1024;

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(super) enum Request {
    /// Saved servers and logins without their secrets, and the state of each connection.
    Overview,
    /// Adds a server (empty `id`) or changes one. `key_file` is read into its private key.
    SaveServer {
        server: Value,
        key_file: Option<PathBuf>,
    },
    DuplicateServer {
        id: String,
    },
    DeleteServer {
        id: String,
    },
    /// All ids in the new order.
    ReorderServers {
        ids: Vec<String>,
    },
    SaveIdentity {
        identity: Value,
        key_file: Option<PathBuf>,
    },
    DeleteIdentity {
        id: String,
    },
    /// The user accepted this host key; replaces an older one.
    TrustKey {
        host: String,
        port: u16,
        key: String,
    },
    /// Without answers the question is cancelled.
    Answer {
        id: u64,
        answers: Option<Vec<Secret>>,
    },
    PreviewSshConfig,
    ImportSshConfig {
        aliases: Vec<String>,
    },
    /// Adds or changes a git account. With `check` the host is asked who it belongs to.
    SaveGitAccount {
        account: Value,
        key_file: Option<PathBuf>,
        check: bool,
    },
    DeleteGitAccount {
        id: String,
    },
    /// Adds or changes a project.
    SaveProject {
        project: Box<Project>,
    },
    DeleteProject {
        id: String,
    },
    /// Adds or changes a snippet.
    SaveSnippet {
        snippet: Snippet,
    },
    DeleteSnippet {
        id: String,
    },
    Activity {
        server: Option<String>,
        text: String,
        before: Option<i64>,
    },
    ClearActivity,
    Transfers,
    CancelTransfer {
        id: u64,
    },
    /// Forgets the transfers that are over.
    ClearTransfers,
    /// What to do with a file that is already there; `all` answers the rest of the transfer.
    Resolve {
        id: u64,
        choice: Choice,
        all: bool,
    },
}

fn new_id() -> String {
    Uuid::new_v4().to_string()
}

fn missing(what: &str) -> Error {
    Error::new(
        ErrorCode::NotFound,
        format!("This {what} no longer exists."),
    )
}

fn read_key_file(path: &Path) -> Result<Secret> {
    let failed = |error: std::io::Error| {
        Error::new(ErrorCode::LocalIo, "The key file could not be read.")
            .with_detail(error.to_string())
    };
    if std::fs::metadata(path).map_err(failed)?.len() > MAX_KEY_FILE {
        return Err(Error::invalid_input("This file is too large for a key."));
    }
    std::fs::read_to_string(path)
        .map(Secret::new)
        .map_err(failed)
}

/// Puts a key file into the edited object, so that it is saved like a pasted key.
fn with_key_file(mut edited: Value, pointer: &str, key_file: Option<&Path>) -> Result<Value> {
    if let (Some(path), Some(auth)) = (key_file, edited.pointer_mut(pointer))
        && let Some(auth) = auth.as_object_mut()
    {
        let key = read_key_file(path)?;
        auth.insert("private_key".into(), Value::from(key.expose()));
    }
    Ok(edited)
}

fn check_auth(auth: &Auth) -> Result<()> {
    match auth {
        Auth::Key {
            private_key,
            passphrase,
        } => match read_key(private_key, passphrase.as_ref()) {
            // An unsaved passphrase is asked for when connecting.
            Err(_) if passphrase.is_none() && crate::ssh::needs_passphrase(private_key) => Ok(()),
            result => result.map(|_| ()),
        },
        _ => Ok(()),
    }
}

/// The user name of a login, also when it is a shared one.
fn username(data: &Data, login: &Login) -> Option<String> {
    match login {
        Login::Own { username, .. } => Some(username.clone()),
        Login::Identity { id } => data
            .identities
            .iter()
            .find(|identity| identity.id == *id)
            .map(|identity| identity.username.clone()),
    }
}

fn home() -> Result<PathBuf> {
    std::env::home_dir()
        .ok_or_else(|| Error::new(ErrorCode::NotFound, "Your home folder could not be found."))
}

impl super::Core {
    fn overview(&self) -> Result<Value> {
        let (servers, identities, accounts, choices, projects, snippets) =
            self.data(|data| {
                Ok::<_, Error>((
                    hide(&data.servers)?,
                    hide(&data.identities)?,
                    hide(&data.git_accounts)?,
                    json(&data.git_choices)?,
                    json(&data.projects)?,
                    json(&data.snippets)?,
                ))
            })??;
        let mut states = serde_json::Map::new();
        for (id, session) in take(&self.0.sessions).iter() {
            states.insert(id.clone(), json(session.status())?);
        }
        Ok(object!({
            "servers": servers,
            "identities": identities,
            "git_accounts": accounts,
            "git_choices": choices,
            "projects": projects,
            "snippets": snippets,
            "last_runs": self.history().last_runs().unwrap_or_default(),
            "states": states,
            "spikes": self.history().open_spikes().unwrap_or_default(),
        }))
    }

    fn save_server(&self, edited: Value, key_file: Option<&Path>) -> Result<String> {
        let edited = with_key_file(edited, "/login/auth", key_file)?;
        let id = edited["id"].as_str().unwrap_or_default().to_owned();
        let id = self.update(|data| {
            let position = data.servers.iter().position(|server| server.id == id);
            if position.is_none() && !id.is_empty() {
                return Err(missing("server"));
            }
            let saved = position.map(|position| &data.servers[position]);
            let mut server: Server = restore(edited, saved)?;
            server.name = server.name.trim().to_owned();
            server.host = server.host.trim().to_owned();
            server.validate()?;
            if let Login::Own { auth, .. } = &server.login {
                check_auth(auth)?;
            }
            if let Some(position) = position {
                data.servers[position] = server.clone();
            } else {
                server.id = new_id();
                data.servers.push(server.clone());
            }
            // Finds circles of jump hosts and logins that no longer exist.
            resolve(data, &server, 0)?;
            Ok(server.id)
        })?;
        self.emit(Event::ServersChanged);
        Ok(id)
    }

    async fn delete_server(&self, id: &str) -> Result<()> {
        self.data(|data| {
            let users: Vec<&str> = data
                .servers
                .iter()
                .filter(|server| server.jump.as_deref() == Some(id))
                .map(|server| server.name.as_str())
                .collect();
            in_use("server", "Other servers connect through it", &users)
        })??;
        let session = take(&self.0.sessions).remove(id);
        if let Some(session) = session {
            session.disconnect().await;
        }
        self.update(|data| {
            data.servers.retain(|server| server.id != id);
            data.git_choices.retain(|choice| choice.server != id);
            data.tunnels.retain(|tunnel| tunnel.server != id);
            data.databases.retain(|database| database.server != id);
            data.snippets
                .retain(|snippet| snippet.server.as_deref() != Some(id));
            data.leftovers.retain(|leftover| leftover.server != id);
            let _ = self.history().clear_spikes(id);
            for project in data.projects.extract_if(.., |project| project.server == id) {
                let _ = self.history().clear_runs(&project.id, true);
            }
            Ok(())
        })?;
        self.emit(Event::ServersChanged);
        Ok(())
    }

    fn save_identity(&self, edited: Value, key_file: Option<&Path>) -> Result<String> {
        let edited = with_key_file(edited, "/auth", key_file)?;
        let id = edited["id"].as_str().unwrap_or_default().to_owned();
        let id = self.update(|data| {
            let position = data.identities.iter().position(|saved| saved.id == id);
            let saved = position.map(|position| &data.identities[position]);
            let mut identity: Identity = restore(edited, saved)?;
            if identity.label.trim().is_empty() {
                return Err(Error::invalid_input("Give the login a name."));
            }
            check_username(&identity.username)?;
            check_auth(&identity.auth)?;
            if let Some(position) = position {
                data.identities[position] = identity.clone();
            } else {
                identity.id = new_id();
                data.identities.push(identity.clone());
            }
            Ok(identity.id)
        })?;
        self.emit(Event::ServersChanged);
        Ok(id)
    }

    async fn save_git_account(
        &self,
        edited: Value,
        key_file: Option<&Path>,
        check: bool,
    ) -> Result<String> {
        let edited = with_key_file(edited, "/auth", key_file)?;
        let id = edited["id"].as_str().unwrap_or_default().to_owned();
        let saved = self.data(|data| data.git_accounts.iter().find(|a| a.id == id).cloned())?;
        let mut account: GitAccount = restore(edited, saved.as_ref())?;
        account.validate()?;
        if let GitAuth::Key {
            private_key,
            passphrase,
        } = &account.auth
        {
            read_key(private_key, passphrase.as_ref())?;
        }
        if saved.is_none_or(|saved| saved.auth != account.auth || saved.host != account.host) {
            (account.login, account.avatar) = (None, None);
        }
        let allowed = self.data(|data| data.settings.check_git_accounts)?;
        if check && allowed && matches!(account.auth, GitAuth::Token { .. }) {
            let owner = crate::git::owner(&account).await?;
            if account.username.is_empty() {
                account.username.clone_from(&owner.login);
            }
            (account.login, account.avatar) = (Some(owner.login), owner.avatar);
        }
        let id = self.update(|data| {
            if let Some(old) = data
                .git_accounts
                .iter_mut()
                .find(|old| old.id == account.id)
            {
                *old = account.clone();
            } else {
                account.id = new_id();
                data.git_accounts.push(account.clone());
            }
            Ok(account.id)
        })?;
        self.emit(Event::ServersChanged);
        Ok(id)
    }

    fn save_project(&self, mut project: Project) -> Result<String> {
        project.validate()?;
        self.server(&project.server)?;
        let id = self.update(|data| {
            // An account that was deleted meanwhile is simply forgotten.
            if !data
                .git_accounts
                .iter()
                .any(|a| Some(&a.id) == project.account.as_ref())
            {
                project.account = None;
            }
            if project.id.is_empty() {
                project.id = new_id();
                data.projects.push(project.clone());
            } else {
                let old = data.projects.iter_mut().find(|old| old.id == project.id);
                *old.ok_or_else(|| missing("project"))? = project.clone();
            }
            Ok(project.id)
        })?;
        self.emit(Event::ServersChanged);
        Ok(id)
    }

    fn save_snippet(&self, mut snippet: Snippet) -> Result<String> {
        snippet.validate()?;
        let id = self.update(|data| {
            if snippet.id.is_empty() {
                snippet.id = new_id();
                data.snippets.push(snippet.clone());
            } else {
                let old = data.snippets.iter_mut().find(|old| old.id == snippet.id);
                *old.ok_or_else(|| missing("snippet"))? = snippet.clone();
            }
            Ok(snippet.id)
        })?;
        self.emit(Event::ServersChanged);
        Ok(id)
    }

    fn import_ssh_config(&self, aliases: &[String]) -> Result<usize> {
        let home = home()?;
        let mut entries = sshconfig::load(&home)?;
        entries.retain(|entry| aliases.contains(&entry.alias));
        let mut servers = Vec::new();
        for entry in &entries {
            check_username(&entry.user)?;
            let default_keys =
                ["id_ed25519", "id_ecdsa", "id_rsa"].map(|n| home.join(".ssh").join(n));
            let key_file = entry
                .key_file
                .iter()
                .chain(&default_keys)
                .find_map(|path| read_key_file(path).ok());
            let auth = match key_file {
                Some(private_key) => Auth::Key {
                    private_key,
                    passphrase: None,
                },
                None => Auth::Password { password: None },
            };
            let server = Server {
                id: new_id(),
                name: entry.alias.clone(),
                host: entry.host.clone(),
                port: entry.port,
                login: Login::Own {
                    username: entry.user.clone(),
                    auth,
                },
                group: String::new(),
                tags: Vec::new(),
                color: String::new(),
                production: false,
                read_only: false,
                start_folder: String::new(),
                jump: None,
                sudo: Sudo::Ask,
                shell: String::new(),
                terminal_command: String::new(),
                container_command: String::new(),
                mute_alerts: false,
                keepalive_seconds: 15,
                legacy_algorithms: false,
                notes: String::new(),
                bookmarks: Vec::new(),
                variables: Vec::new(),
            };
            server.validate()?;
            servers.push(server);
        }
        let count = self.update(|data| {
            sshconfig::mark_duplicates(&mut entries, &data.servers, |login| username(data, login));
            let mut added = Vec::new();
            for (entry, server) in entries.iter().zip(servers) {
                if entry.duplicate != Some(sshconfig::Duplicate::Same) {
                    added.push((server.id.clone(), entry.jump.clone()));
                    data.servers.push(server);
                }
            }
            for (id, jump) in &added {
                // `user@host:port` names no saved server; only names of the file are followed.
                let via = data
                    .servers
                    .iter()
                    .find(|server| Some(&server.name) == jump.as_ref() && server.id != *id)
                    .map(|server| server.id.clone());
                if let Some(server) = data.servers.iter_mut().find(|server| server.id == *id) {
                    server.jump = via;
                }
            }
            Ok(added.len())
        })?;
        self.emit(Event::ServersChanged);
        Ok(count)
    }
}

fn in_use(what: &str, why: &str, users: &[&str]) -> Result<()> {
    if users.is_empty() {
        return Ok(());
    }
    Err(
        Error::invalid_input(format!("This {what} is in use and was not deleted."))
            .with_hint(format!("{why}: {}.", users.join(", "))),
    )
}

impl Request {
    pub(super) async fn handle(self, core: &Core) -> Result<Value> {
        match self {
            Self::Overview => {
                core.refresh_secrets();
                core.overview()
            }
            Self::SaveServer { server, key_file } => {
                json(core.save_server(server, key_file.as_deref())?)
            }
            Self::DuplicateServer { id } => {
                let new = new_id();
                core.update(|data| {
                    let position = data
                        .servers
                        .iter()
                        .position(|server| server.id == id)
                        .ok_or_else(|| missing("server"))?;
                    let mut copy = data.servers[position].clone();
                    copy.id.clone_from(&new);
                    copy.name = format!("{} copy", copy.name);
                    data.servers.insert(position + 1, copy);
                    Ok(())
                })?;
                core.emit(Event::ServersChanged);
                json(new)
            }
            Self::DeleteServer { id } => json(core.delete_server(&id).await?),
            Self::ReorderServers { ids } => {
                core.update(|data| {
                    let place = |server: &Server| ids.iter().position(|id| *id == server.id);
                    data.servers
                        .sort_by_key(|server| place(server).unwrap_or(usize::MAX));
                    Ok(())
                })?;
                core.emit(Event::ServersChanged);
                json(())
            }
            Self::SaveIdentity { identity, key_file } => {
                json(core.save_identity(identity, key_file.as_deref())?)
            }
            Self::DeleteIdentity { id } => {
                core.update(|data| {
                    let users: Vec<&str> = data
                        .servers
                        .iter()
                        .filter(
                            |server| matches!(&server.login, Login::Identity { id: used } if *used == id),
                        )
                        .map(|server| server.name.as_str())
                        .collect();
                    in_use("login", "Used by", &users)?;
                    data.identities.retain(|identity| identity.id != id);
                    Ok(())
                })?;
                core.emit(Event::ServersChanged);
                json(())
            }
            Self::TrustKey { host, port, key } => {
                russh::keys::PublicKey::from_openssh(&key)
                    .map_err(|_| Error::invalid_input("This is not a host key."))?;
                core.update(|data| {
                    data.trusted_keys
                        .retain(|old| old.port != port || !old.host.eq_ignore_ascii_case(&host));
                    data.trusted_keys.push(TrustedKey { host, port, key });
                    Ok(())
                })
                .and_then(json)
            }
            Self::Answer { id, answers } => {
                if let Some(question) = take(&core.0.questions).remove(&id) {
                    let _ = question.send(answers);
                }
                json(())
            }
            Self::PreviewSshConfig => {
                let mut entries = sshconfig::load(&home()?)?;
                core.data(|data| {
                    sshconfig::mark_duplicates(&mut entries, &data.servers, |login| {
                        username(data, login)
                    });
                })?;
                json(entries)
            }
            Self::ImportSshConfig { aliases } => json(core.import_ssh_config(&aliases)?),
            Self::SaveGitAccount {
                account,
                key_file,
                check,
            } => json(
                core.save_git_account(account, key_file.as_deref(), check)
                    .await?,
            ),
            Self::DeleteGitAccount { id } => {
                core.update(|data| {
                    data.git_accounts.retain(|account| account.id != id);
                    data.git_choices
                        .retain(|choice| choice.account.as_deref() != Some(id.as_str()));
                    for project in &mut data.projects {
                        if project.account.as_deref() == Some(id.as_str()) {
                            project.account = None;
                        }
                    }
                    Ok(())
                })?;
                core.emit(Event::ServersChanged);
                json(())
            }
            Self::SaveProject { project } => json(core.save_project(*project)?),
            Self::SaveSnippet { snippet } => json(core.save_snippet(snippet)?),
            Self::DeleteSnippet { id } => {
                core.update(|data| {
                    data.snippets.retain(|snippet| snippet.id != id);
                    Ok(())
                })?;
                core.emit(Event::ServersChanged);
                json(())
            }
            Self::DeleteProject { id } => {
                core.update(|data| {
                    data.projects.retain(|project| project.id != id);
                    Ok(())
                })?;
                core.history().clear_runs(&id, true)?;
                core.emit(Event::ServersChanged);
                json(())
            }
            Self::Activity {
                server,
                text,
                before,
            } => {
                core.data(|_| ())?;
                json(
                    core.history()
                        .activity(server.as_deref(), &text, before, 100)?,
                )
            }
            Self::ClearActivity => {
                core.data(|_| ())?;
                json(core.history().clear_activity()?)
            }
            Self::Transfers => {
                core.data(|_| ())?;
                json(core.transfers())
            }
            Self::CancelTransfer { id } => {
                core.data(|_| ())?;
                json(core.cancel_transfer(id)?)
            }
            Self::ClearTransfers => {
                core.data(|_| ())?;
                core.clear_transfers();
                json(())
            }
            Self::Resolve { id, choice, all } => {
                core.data(|_| ())?;
                core.resolve_conflict(id, choice, all);
                json(())
            }
        }
    }
}
