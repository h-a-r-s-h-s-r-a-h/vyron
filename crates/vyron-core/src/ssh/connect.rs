//! Opening a connection and checking who answers.

use std::borrow::Cow;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use russh::client::{self, ChannelOpenHandle, Handle, Msg, Session};
use russh::keys::ssh_key::{Algorithm, HashAlg};
use russh::keys::{PublicKey, PublicKeyOrCertificate};
use russh::{Channel, ChannelMsg, Disconnect, Preferred, cipher, kex, mac};
use russh_sftp::client::SftpSession;
use serde::Serialize;
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_util::sync::{CancellationToken, DropGuard};
use zeroize::Zeroizing;

use super::auth::{Questions, log_in};
use super::exec::Elevation;
use super::forward::{Doors, Visitor};
use crate::error::{Error, ErrorCode, Result};
use crate::store::{Auth, TrustedKey};

const TCP_TIMEOUT: Duration = Duration::from_secs(15);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(20);

/// Everything needed to connect, with saved logins and jump hosts already looked up.
#[derive(Debug, Clone)]
pub struct Target {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth: Auth,
    pub keepalive: Duration,
    pub legacy_algorithms: bool,
    /// Connect to this one first and go through it.
    pub jump: Option<Box<Target>>,
}

/// How far a connection attempt came.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    #[default]
    Lookup,
    Tcp,
    KeyExchange,
    HostKey,
    Login,
    Connected,
}

/// What happened, for the diagnostics the user can copy. Never contains a secret.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Report {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub stage: Stage,
    pub tried: Vec<&'static str>,
    /// Login methods the server still accepts.
    pub accepted_methods: Vec<String>,
    /// What the server offered when no algorithm fits.
    pub offered_algorithms: Vec<String>,
}

/// The host key a server showed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HostKey {
    pub host: String,
    pub port: u16,
    pub algorithm: String,
    /// `SHA256:…`, as `ssh` prints it.
    pub fingerprint: String,
    /// One line in OpenSSH format; becomes a [`TrustedKey`] when the user accepts.
    pub key: String,
    /// The fingerprint trusted until now, when it differs.
    pub trusted_fingerprint: Option<String>,
}

#[derive(Debug)]
pub enum ConnectFailure {
    /// The user has to decide about the host key. Nothing was sent to the server.
    HostKey(Box<HostKey>),
    Other(Error),
}

impl From<Error> for ConnectFailure {
    fn from(error: Error) -> Self {
        Self::Other(error)
    }
}

/// Receives the events of one connection.
pub(super) struct Client {
    host: String,
    port: u16,
    trusted: Option<PublicKey>,
    /// Filled when the key is not the trusted one.
    problem: Arc<Mutex<Option<HostKey>>>,
    doors: Doors,
    /// Dropped together with the connection, which is how the end is noticed.
    _closed: DropGuard,
}

fn fingerprint(key: &PublicKey) -> String {
    key.fingerprint(HashAlg::Sha256).to_string()
}

impl client::Handler for Client {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        shown: &PublicKeyOrCertificate,
    ) -> std::result::Result<bool, Self::Error> {
        let PublicKeyOrCertificate::PublicKey { key, .. } = shown else {
            return Ok(false); // certificates are never requested
        };
        if self
            .trusted
            .as_ref()
            .is_some_and(|trusted| trusted.key_data() == key.key_data())
        {
            return Ok(true);
        }
        let mut plain = key.clone();
        plain.set_comment("");
        *self.problem.lock().unwrap_or_else(PoisonError::into_inner) = Some(HostKey {
            host: self.host.clone(),
            port: self.port,
            algorithm: key.algorithm().to_string(),
            fingerprint: fingerprint(key),
            key: plain.to_openssh().map_err(|_| russh::Error::UnknownKey)?,
            trusted_fingerprint: self.trusted.as_ref().map(fingerprint),
        });
        Ok(false)
    }

    async fn server_channel_open_forwarded_tcpip(
        &mut self,
        channel: Channel<Msg>,
        _: &str,
        port: u32,
        _: &str,
        _: u32,
        reply: ChannelOpenHandle,
        _: &mut Session,
    ) -> std::result::Result<(), Self::Error> {
        self.doors.arrived(port, Visitor::new(channel, reply));
        Ok(())
    }
}

/// A logged-in connection. Dropping it closes it.
pub struct Connection {
    pub(super) handle: Handle<Client>,
    pub(super) doors: Doors,
    closed: CancellationToken,
    /// The jump host has to stay connected as long as this one.
    via: Option<Box<Connection>>,
}

impl std::fmt::Debug for Connection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Connection")
            .field("closed", &self.closed.is_cancelled())
            .finish_non_exhaustive()
    }
}

const SFTP_MARKER: &str = "vyron-sftp-starts";

/// Starts the file service as root. Contains nothing of the user, so it may be an argument.
const ROOT_SFTP: &str = r#"sh -c 'export LC_ALL=C
for s in /usr/lib/openssh/sftp-server /usr/libexec/openssh/sftp-server /usr/lib/ssh/sftp-server /usr/libexec/sftp-server; do
  [ -x "$s" ] && exec sudo -S -p "" sh -c "while IFS= read -r l && [ \"\$l\" != vyron-sftp-starts ]; do :; done; echo ready; exec $s"
done
echo "no sftp-server" >&2; exit 1'"#;

/// Waits until the root file service speaks. The error is what the server said instead.
async fn until_ready(
    channel: &mut russh::Channel<russh::client::Msg>,
) -> std::result::Result<(), String> {
    let mut said = String::new();
    while let Some(message) = channel.wait().await {
        match message {
            ChannelMsg::Data { .. } => return Ok(()),
            ChannelMsg::ExtendedData { data, .. } => {
                said.push_str(&String::from_utf8_lossy(&data));
                // It would ask again and wait.
                if said.contains("try again") {
                    let _ = channel.close().await;
                    return Err(said);
                }
            }
            _ => {}
        }
    }
    Err(said)
}

impl Connection {
    /// Resolves when the connection has ended, for whatever reason.
    pub async fn closed(&self) {
        self.closed.cancelled().await;
    }

    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.closed.is_cancelled() || self.handle.is_closed()
    }

    /// Opens the file service of the server, as this user or as root.
    ///
    /// # Errors
    /// When the server has none, or `SudoRefused`.
    pub(crate) async fn sftp(&self, elevation: &Elevation) -> Result<SftpSession> {
        let missing = |error: String| {
            Error::new(
                ErrorCode::Remote,
                "This server offers no file access (SFTP).",
            )
            .with_hint("Enable the sftp subsystem in the SSH settings of the server.")
            .with_detail(error)
        };
        let lost = |error: russh::Error| missing(error.to_string());
        let mut channel = self.handle.channel_open_session().await.map_err(lost)?;
        let password = match elevation {
            Elevation::None => {
                channel
                    .request_subsystem(true, "sftp")
                    .await
                    .map_err(lost)?;
                None
            }
            Elevation::Sudo => Some(""),
            Elevation::SudoPassword(password) => Some(password.expose()),
        };
        if let Some(password) = password {
            channel.exec(true, ROOT_SFTP).await.map_err(lost)?;
            // sudo may not want the password; the marker shows where the protocol begins.
            let greeting = Zeroizing::new(format!("{password}\n{SFTP_MARKER}\n"));
            channel.data(greeting.as_bytes()).await.map_err(lost)?;
            let ready = tokio::time::timeout(Duration::from_secs(20), until_ready(&mut channel));
            match ready.await {
                Ok(Ok(())) => {}
                Ok(Err(said)) if said.contains("no sftp-server") => return Err(missing(said)),
                Ok(Err(said)) => {
                    return Err(
                        Error::new(ErrorCode::SudoRefused, "sudo did not accept this.")
                            .with_hint("Check the sudo password, and that this user may use sudo.")
                            .with_detail(said),
                    );
                }
                Err(_) => {
                    return Err(Error::new(ErrorCode::Timeout, "The server took too long."));
                }
            }
        }
        let config = russh_sftp::client::Config {
            max_concurrent_reads: 64,
            max_concurrent_writes: 16,
            max_write_packet_len: 131_072,
            // The default of 10 seconds breaks healthy transfers on slow lines.
            request_timeout_secs: 120,
            ..Default::default()
        };
        SftpSession::new_with_config(channel.into_stream(), config)
            .await
            .map_err(|error| missing(error.to_string()))
    }

    /// Says goodbye to the server.
    pub async fn disconnect(&self) {
        let _ = self
            .handle
            .disconnect(Disconnect::ByApplication, "", "en")
            .await;
        if let Some(via) = &self.via {
            Box::pin(via.disconnect()).await;
        }
    }
}

/// Algorithms offered to the server. The library also accepts host keys signed with SHA-1;
/// VYRON does that only for servers marked as old.
fn algorithms(legacy: bool, trusted: Option<&PublicKey>) -> Preferred {
    let mut offered = Preferred::default();
    let mut keys = offered.key.to_vec();
    if legacy {
        offered.kex = [&*offered.kex, &[kex::DH_G14_SHA1, kex::DH_G1_SHA1]]
            .concat()
            .into();
        offered.cipher = [
            &*offered.cipher,
            &[cipher::AES_256_CBC, cipher::AES_128_CBC],
        ]
        .concat()
        .into();
        offered.mac = [&*offered.mac, &[mac::HMAC_SHA1_ETM, mac::HMAC_SHA1]]
            .concat()
            .into();
    } else {
        keys.retain(|key| !matches!(key, Algorithm::Rsa { hash: None }));
    }
    // A server has several host keys. Ask for the one we know first, or a server whose key
    // did not change would look as if it had.
    if let Some(trusted) = trusted.map(PublicKey::algorithm) {
        let rsa = |key: &Algorithm| matches!(key, Algorithm::Rsa { .. });
        keys.sort_by_key(|key| !(*key == trusted || (rsa(key) && rsa(&trusted))));
    }
    offered.key = Cow::Owned(keys);
    offered
}

/// Finds the trusted key of a host. Host names are compared without regard to case.
fn trusted_key(trusted: &[TrustedKey], host: &str, port: u16) -> Result<Option<PublicKey>> {
    trusted
        .iter()
        .find(|entry| entry.port == port && entry.host.eq_ignore_ascii_case(host))
        .map(|entry| {
            PublicKey::from_openssh(&entry.key)
                .map_err(|_| Error::internal("The saved host key of this server is damaged."))
        })
        .transpose()
}

fn unreachable(message: &str, detail: impl std::fmt::Display) -> Error {
    Error::new(ErrorCode::Unreachable, message)
        .with_hint("Check the host, the port, your network and the firewall of the server.")
        .with_detail(detail.to_string())
}

/// Connects and logs in. `report` is filled on the way and stays useful after a failure.
///
/// # Errors
/// [`ConnectFailure::HostKey`] when the host key is unknown or changed: ask the user, save
/// the key, and connect again.
pub async fn connect(
    target: &Target,
    trusted: &[TrustedKey],
    questions: &dyn Questions,
    report: &mut Report,
) -> std::result::Result<Connection, ConnectFailure> {
    let via = match &target.jump {
        Some(jump) => Some(Box::new(
            Box::pin(connect(jump, trusted, questions, report)).await?,
        )),
        None => None,
    };
    *report = Report {
        host: target.host.clone(),
        port: target.port,
        username: target.username.clone(),
        ..Report::default()
    };
    let known = trusted_key(trusted, &target.host, target.port)?;
    let mut config = client::Config::default();
    config.keepalive_interval = Some(target.keepalive);
    config.nodelay = true;
    config.preferred = algorithms(target.legacy_algorithms, known.as_ref());
    let config = Arc::new(config);

    let closed = CancellationToken::new();
    let problem = Arc::new(Mutex::new(None));
    let doors = Doors::default();
    let client = Client {
        host: target.host.clone(),
        port: target.port,
        trusted: known,
        problem: problem.clone(),
        doors: doors.clone(),
        _closed: closed.clone().drop_guard(),
    };

    let shaken = if let Some(via) = &via {
        report.stage = Stage::Tcp;
        let channel = timeout(
            TCP_TIMEOUT,
            via.handle.channel_open_direct_tcpip(
                target.host.clone(),
                u32::from(target.port),
                "127.0.0.1",
                0,
            ),
        )
        .await
        .map_err(|_| unreachable("The jump host could not reach the server in time.", ""))?
        .map_err(|error| unreachable("The jump host could not reach the server.", error))?;
        report.stage = Stage::KeyExchange;
        timeout(
            HANDSHAKE_TIMEOUT,
            client::connect_stream(config, channel.into_stream(), client),
        )
        .await
    } else {
        let stream = open_tcp(target, report).await?;
        report.stage = Stage::KeyExchange;
        timeout(
            HANDSHAKE_TIMEOUT,
            client::connect_stream(config, stream, client),
        )
        .await
    };
    let shaken = shaken.map_err(|_| {
        unreachable(
            "The server did not answer like an SSH server in time.",
            "key exchange",
        )
    })?;
    if let Some(key) = problem
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
    {
        report.stage = Stage::HostKey;
        return Err(ConnectFailure::HostKey(Box::new(key)));
    }
    let mut handle = shaken.map_err(|error| handshake_error(error, report))?;

    report.stage = Stage::Login;
    log_in(
        &mut handle,
        &target.username,
        &target.auth,
        questions,
        report,
    )
    .await?;
    report.stage = Stage::Connected;
    Ok(Connection {
        handle,
        doors,
        closed,
        via,
    })
}

async fn open_tcp(target: &Target, report: &mut Report) -> Result<TcpStream> {
    report.stage = Stage::Lookup;
    let addresses: Vec<_> = tokio::net::lookup_host((target.host.as_str(), target.port))
        .await
        .map_err(|error| unreachable("The host name could not be found.", error))?
        .collect();
    report.stage = Stage::Tcp;
    let stream = timeout(TCP_TIMEOUT, TcpStream::connect(addresses.as_slice()))
        .await
        .map_err(|_| unreachable("The server did not answer in time.", "TCP"))?
        .map_err(|error| unreachable("The server could not be reached.", error))?;
    let _ = stream.set_nodelay(true);
    Ok(stream)
}

fn handshake_error(error: russh::Error, report: &mut Report) -> Error {
    if let russh::Error::NoCommonAlgo { kind, theirs, .. } = error {
        report.offered_algorithms = theirs;
        return Error::new(
            ErrorCode::Unreachable,
            "The server only offers outdated encryption.",
        )
        .with_hint("Update the server, or allow legacy algorithms for this server.")
        .with_detail(format!(
            "{kind:?}: {}",
            report.offered_algorithms.join(", ")
        ));
    }
    Error::new(
        ErrorCode::Unreachable,
        "The server closed the connection before the login.",
    )
    .with_hint(
        "After failed logins, servers often block a computer for a while. \
             Wait a minute and try again. Also check that this is the SSH port.",
    )
    .with_detail(error.to_string())
}
