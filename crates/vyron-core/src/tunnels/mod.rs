//! Tunnels: ports of this computer that lead to the server's side, and the other way round.
//!
//! What listens on this computer listens on 127.0.0.1 only. A tunnel that is started stays
//! until it is stopped or the server is disconnected; while a lost connection is being
//! repaired it waits.

mod socks;

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::io::{AsyncRead, AsyncWrite, copy_bidirectional};
use tokio::net::{TcpListener, TcpStream};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::core::{Event, Session, State, json, take};
use crate::error::{Error, ErrorCode, Result};
use crate::store::{Route, Tunnel};

/// What is running.
pub(crate) struct Running {
    tunnel: Tunnel,
    /// The port that was opened, here or on the server.
    port: u16,
    saved: bool,
    counts: Arc<Counts>,
    stop: CancellationToken,
    /// Cancelled when the port on this computer is free again.
    closed: CancellationToken,
}

/// Shared with every connection through the tunnel.
pub(crate) struct Counts {
    open: AtomicUsize,
    total: AtomicU64,
    /// Why the last connection did not work.
    error: Mutex<Option<Error>>,
    used: Mutex<Instant>,
}

impl Counts {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            open: AtomicUsize::new(0),
            total: AtomicU64::new(0),
            error: Mutex::default(),
            used: Mutex::new(Instant::now()),
        })
    }

    /// Since when nobody uses the tunnel, or nothing while somebody does.
    pub fn idle_since(&self) -> Option<Instant> {
        (self.open.load(Ordering::Relaxed) == 0).then(|| *take(&self.used))
    }

    fn result(&self, result: Result<()>) {
        *take(&self.error) = result.err();
    }

    fn enter(self: &Arc<Self>) -> Open {
        self.open.fetch_add(1, Ordering::Relaxed);
        self.total.fetch_add(1, Ordering::Relaxed);
        Open(self.clone())
    }
}

/// One open connection; counted until it is dropped.
struct Open(Arc<Counts>);

impl Drop for Open {
    fn drop(&mut self) {
        *take(&self.0.used) = Instant::now();
        self.0.open.fetch_sub(1, Ordering::Relaxed);
    }
}

/// A tunnel as the interface sees it.
#[derive(Debug, Serialize)]
struct View {
    #[serde(flatten)]
    tunnel: Tunnel,
    saved: bool,
    running: Option<Live>,
}

#[derive(Debug, Serialize)]
struct Live {
    port: u16,
    /// The connection to the server is being repaired.
    waiting: bool,
    connections: usize,
    total: u64,
    error: Option<Error>,
}

async fn join(
    mut here: impl AsyncRead + AsyncWrite + Unpin,
    mut there: impl AsyncRead + AsyncWrite + Unpin,
    stop: &CancellationToken,
) {
    tokio::select! {
        // How a connection ends is the business of the two programs.
        _ = copy_bidirectional(&mut here, &mut there) => {}
        () = stop.cancelled() => {}
    }
}

async fn bind(port: u16) -> Result<TcpListener> {
    TcpListener::bind(("127.0.0.1", port))
        .await
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::AddrInUse => Error::new(
                ErrorCode::LocalIo,
                format!("Port {port} is already used on this computer."),
            )
            .with_hint("Choose another port, or 0 for any free one."),
            std::io::ErrorKind::PermissionDenied => Error::new(
                ErrorCode::LocalIo,
                format!("This computer does not let VYRON use port {port}."),
            )
            .with_hint("Choose a port above 1023, or 0 for any free one."),
            _ => Error::new(ErrorCode::LocalIo, "The port could not be opened.")
                .with_detail(error.to_string()),
        })
}

/// Where a connection wants to go: always the same place, or what it says itself.
#[derive(Clone)]
enum Target {
    Fixed(String, u16),
    Asked,
}

/// Accepts connections on this computer until it is stopped.
fn serve(
    session: Arc<Session>,
    listener: TcpListener,
    target: Target,
    counts: Arc<Counts>,
    stop: CancellationToken,
    closed: CancellationToken,
) {
    tokio::spawn(async move {
        // Variables are dropped in reverse, so the port is free before this says so.
        let _closed = closed.drop_guard();
        let listener = listener;
        loop {
            let accepted = tokio::select! {
                accepted = listener.accept() => accepted,
                () = stop.cancelled() => return,
            };
            let Ok((stream, _)) = accepted else {
                // Usually too many open files; they will be fewer in a moment.
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                continue;
            };
            let _ = stream.set_nodelay(true);
            let (session, target) = (session.clone(), target.clone());
            let (open, stop) = (counts.enter(), stop.clone());
            tokio::spawn(async move {
                let result = tokio::select! {
                    result = lead(&session, stream, target, &open, &stop) => result,
                    () = stop.cancelled() => Ok(()),
                };
                if result.is_err() {
                    open.0.result(result);
                }
            });
        }
    });
}

/// Leads one connection to its place behind the server.
async fn lead(
    session: &Session,
    mut stream: TcpStream,
    target: Target,
    open: &Open,
    stop: &CancellationToken,
) -> Result<()> {
    match target {
        Target::Fixed(host, port) => {
            let there = session.live()?.connection.open_tcp(&host, port).await?;
            open.0.result(Ok(()));
            join(stream, there, stop).await;
        }
        Target::Asked => {
            // Programs that speak something else are not worth a message.
            let Some((host, port)) = socks::read_target(&mut stream).await else {
                return Ok(());
            };
            let there = match session.live() {
                Ok(live) => live.connection.open_tcp(&host, port).await,
                Err(error) => Err(error),
            };
            let answered = socks::answer(&mut stream, there.is_ok()).await;
            // One page that cannot be reached is no fault of the proxy.
            if let (Ok(there), true) = (there, answered) {
                join(stream, there, stop).await;
            }
        }
    }
    Ok(())
}

/// Lets the server listen, again after every repair of the connection.
async fn serve_remote(
    session: Arc<Session>,
    (everywhere, port): (bool, u16),
    target: (String, u16),
    counts: Arc<Counts>,
    stop: CancellationToken,
    first: tokio::sync::oneshot::Sender<Result<()>>,
) {
    let mut first = Some(first);
    let mut state = session.watch_state();
    loop {
        let Ok(live) = session.live() else {
            tokio::select! {
                changed = state.changed() => if changed.is_err() { return },
                () = stop.cancelled() => return,
            }
            continue;
        };
        let mut visitors = match live.connection.listen(everywhere, port).await {
            Ok((_, visitors)) => {
                counts.result(Ok(()));
                if let Some(first) = first.take() {
                    let _ = first.send(Ok(()));
                }
                visitors
            }
            Err(error) => {
                if let Some(first) = first.take() {
                    let _ = first.send(Err(error));
                    return;
                }
                counts.result(Err(error));
                // The old connection may still hold the port for a while.
                tokio::select! {
                    () = tokio::time::sleep(std::time::Duration::from_secs(5)) => continue,
                    () = stop.cancelled() => return,
                }
            }
        };
        loop {
            let visitor = tokio::select! {
                visitor = visitors.recv() => visitor,
                () = live.connection.closed() => break,
                () = stop.cancelled() => {
                    live.connection.stop_listening(everywhere, port).await;
                    return;
                }
            };
            let Some(visitor) = visitor else { break };
            let (open, stop, target) = (counts.enter(), stop.clone(), target.clone());
            tokio::spawn(async move {
                match TcpStream::connect((target.0.as_str(), target.1)).await {
                    Ok(here) => {
                        open.0.result(Ok(()));
                        join(here, visitor.accept().await, &stop).await;
                    }
                    Err(error) => {
                        visitor.refuse().await;
                        open.0.result(Err(Error::new(
                            ErrorCode::Unreachable,
                            format!("Nothing answers at {}:{} here.", target.0, target.1),
                        )
                        .with_detail(error.to_string())));
                    }
                }
            });
        }
    }
}

/// A free port of this computer that leads to an address as the server sees it.
pub(crate) struct Passage {
    pub port: u16,
    pub counts: Arc<Counts>,
}

/// Opens one that is not in the list of tunnels; `stop` ends it.
pub(crate) async fn passage(
    session: &Arc<Session>,
    host: &str,
    port: u16,
    stop: &CancellationToken,
) -> Result<Passage> {
    let listener = bind(0).await?;
    let local = local_port(&listener)?;
    let counts = Counts::new();
    serve(
        session.clone(),
        listener,
        Target::Fixed(host.to_owned(), port),
        counts.clone(),
        stop.clone(),
        CancellationToken::new(),
    );
    Ok(Passage {
        port: local,
        counts,
    })
}

fn local_port(listener: &TcpListener) -> Result<u16> {
    listener
        .local_addr()
        .map(|address| address.port())
        .map_err(|_| Error::internal("The port could not be read."))
}

async fn start(session: &Arc<Session>, tunnel: Tunnel, saved: bool) -> Result<()> {
    tunnel.validate()?;
    session.live()?;
    if take(&session.tunnels).contains_key(&tunnel.id) {
        return Ok(());
    }
    let (counts, stop) = (Counts::new(), CancellationToken::new());
    let closed = CancellationToken::new();
    let port = match &tunnel.route {
        Route::Local {
            local_port: port, ..
        }
        | Route::Socks { local_port: port } => {
            let listener = bind(*port).await?;
            let port = local_port(&listener)?;
            let target = match &tunnel.route {
                Route::Local { host, port, .. } => Target::Fixed(host.clone(), *port),
                _ => Target::Asked,
            };
            serve(
                session.clone(),
                listener,
                target,
                counts.clone(),
                stop.clone(),
                closed.clone(),
            );
            port
        }
        Route::Remote {
            remote_port,
            everywhere,
            host,
            port,
        } => {
            // This opens something on the server.
            session.check_writable()?;
            let (first, started) = tokio::sync::oneshot::channel();
            tokio::spawn(serve_remote(
                session.clone(),
                (*everywhere, *remote_port),
                (host.clone(), *port),
                counts.clone(),
                stop.clone(),
                first,
            ));
            started
                .await
                .map_err(|_| Error::new(ErrorCode::Disconnected, "The connection was lost."))??;
            closed.cancel();
            *remote_port
        }
    };
    session.log(
        "Start a tunnel",
        &describe(&tunnel.route, port),
        None,
        Instant::now(),
    );
    let running = Running {
        tunnel,
        port,
        saved,
        counts,
        stop,
        closed,
    };
    let id = running.tunnel.id.clone();
    if let Some(other) = take(&session.tunnels).insert(id, running) {
        // Started twice at the same moment.
        other.stop.cancel();
    }
    changed(session);
    Ok(())
}

/// In the words of `ssh`.
fn describe(route: &Route, port: u16) -> String {
    match route {
        Route::Local {
            host, port: target, ..
        } => format!("# -L 127.0.0.1:{port}:{host}:{target}"),
        Route::Remote {
            everywhere,
            host,
            port: target,
            ..
        } => {
            let address = if *everywhere { "*" } else { "localhost" };
            format!("# -R {address}:{port}:{host}:{target}")
        }
        Route::Socks { .. } => format!("# -D 127.0.0.1:{port}"),
    }
}

fn changed(session: &Session) {
    session.core.emit(Event::Tunnels {
        server: session.id(),
    });
}

async fn stop(session: &Session, id: &str) {
    let running = take(&session.tunnels).remove(id);
    if let Some(running) = running {
        running.stop.cancel();
        running.closed.cancelled().await;
        changed(session);
    }
}

/// Ends all tunnels, because the server was disconnected.
pub(crate) fn stop_all(session: &Session) {
    let all = std::mem::take(&mut *take(&session.tunnels));
    if !all.is_empty() {
        all.values().for_each(|running| running.stop.cancel());
        changed(session);
    }
}

/// Starts what the user wants to have on every connection.
pub(crate) async fn start_automatic(session: &Arc<Session>) {
    let id = session.id();
    let wanted = session.core.data(|data| {
        data.tunnels
            .iter()
            .filter(|tunnel| tunnel.server == id && tunnel.auto_start)
            .cloned()
            .collect::<Vec<_>>()
    });
    for tunnel in wanted.unwrap_or_default() {
        let name = tunnel.name.clone();
        if let Err(error) = start(session, tunnel, true).await {
            session.core.emit(Event::TunnelFailed {
                server: id.clone(),
                name,
                error,
            });
        }
    }
}

fn list(session: &Session) -> Result<Vec<View>> {
    let id = session.id();
    let mut tunnels: Vec<(Tunnel, bool)> = session.core.data(|data| {
        data.tunnels
            .iter()
            .filter(|tunnel| tunnel.server == id)
            .map(|tunnel| (tunnel.clone(), true))
            .collect()
    })?;
    let waiting = session.status().state != State::Connected;
    let running = take(&session.tunnels);
    let mut others: Vec<_> = running.values().filter(|running| !running.saved).collect();
    others.sort_by_key(|running| running.port);
    tunnels.extend(others.iter().map(|running| (running.tunnel.clone(), false)));
    Ok(tunnels
        .into_iter()
        .map(|(tunnel, saved)| View {
            running: running.get(&tunnel.id).map(|running| Live {
                port: running.port,
                waiting,
                connections: running.counts.open.load(Ordering::Relaxed),
                total: running.counts.total.load(Ordering::Relaxed),
                error: take(&running.counts.error).clone(),
            }),
            tunnel,
            saved,
        })
        .collect())
}

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum Request {
    /// Saved ones, and those that are only running.
    List,
    /// Adds one (empty `id`) or changes one. A running one is stopped.
    Save {
        tunnel: Tunnel,
    },
    Delete {
        id: String,
    },
    Start {
        id: String,
    },
    Stop {
        id: String,
    },
    /// One that is not saved. Returns the port on this computer; the same place gets the same
    /// port again.
    Open {
        name: String,
        host: String,
        port: u16,
        #[serde(default)]
        web: bool,
    },
}

impl crate::core::Request for Request {
    /// Saving changes nothing on the server; `start` checks the kind that does.
    fn changes(&self) -> bool {
        false
    }

    async fn handle(self, session: &Arc<Session>) -> Result<Value> {
        let missing = || Error::new(ErrorCode::NotFound, "This tunnel no longer exists.");
        match self {
            Self::List => json(list(session)?),
            Self::Save { mut tunnel } => {
                tunnel.server = session.id();
                tunnel.validate()?;
                let id = session.core.update(|data| {
                    if tunnel.id.is_empty() {
                        tunnel.id = Uuid::new_v4().to_string();
                        data.tunnels.push(tunnel.clone());
                    } else {
                        let old = data.tunnels.iter_mut().find(|old| old.id == tunnel.id);
                        *old.ok_or_else(missing)? = tunnel.clone();
                    }
                    Ok(tunnel.id)
                })?;
                stop(session, &id).await;
                changed(session);
                json(id)
            }
            Self::Delete { id } => {
                stop(session, &id).await;
                session.core.update(|data| {
                    data.tunnels.retain(|tunnel| tunnel.id != id);
                    Ok(())
                })?;
                changed(session);
                json(())
            }
            Self::Start { id } => {
                let saved = session
                    .core
                    .data(|data| data.tunnels.iter().find(|tunnel| tunnel.id == id).cloned())?;
                json(start(session, saved.ok_or_else(missing)?, true).await?)
            }
            Self::Stop { id } => {
                stop(session, &id).await;
                json(())
            }
            Self::Open {
                name,
                host,
                port,
                web,
            } => {
                let route = Route::Local {
                    local_port: 0,
                    host,
                    port,
                };
                let find = || {
                    take(&session.tunnels)
                        .values()
                        .find(|running| match (&running.tunnel.route, &route) {
                            (
                                Route::Local { host, port, .. },
                                Route::Local {
                                    host: wanted,
                                    port: wanted_port,
                                    ..
                                },
                            ) => (host, port) == (wanted, wanted_port),
                            _ => false,
                        })
                        .map(|running| running.port)
                };
                if find().is_none() {
                    let tunnel = Tunnel {
                        id: Uuid::new_v4().to_string(),
                        server: session.id(),
                        name,
                        route: route.clone(),
                        auto_start: false,
                        web,
                    };
                    start(session, tunnel, false).await?;
                }
                json(find().ok_or_else(missing)?)
            }
        }
    }
}
