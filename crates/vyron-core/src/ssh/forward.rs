//! Connections of other programs that travel inside the SSH connection.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use russh::client::{ChannelOpenHandle, Msg};
use russh::{Channel, ChannelOpenFailure, ChannelStream};
use tokio::sync::mpsc;

use super::connect::Connection;
use crate::error::{Error, ErrorCode, Result};

/// Somebody connected to a port on the server that belongs to VYRON.
pub(crate) struct Visitor {
    channel: Channel<Msg>,
    reply: ChannelOpenHandle,
}

impl Visitor {
    pub(super) fn new(channel: Channel<Msg>, reply: ChannelOpenHandle) -> Self {
        Self { channel, reply }
    }

    pub async fn accept(self) -> ChannelStream<Msg> {
        self.reply.accept().await;
        self.channel.into_stream()
    }

    pub async fn refuse(self) {
        self.reply.reject(ChannelOpenFailure::ConnectFailed).await;
    }
}

/// Who waits for visitors, by port on the server.
#[derive(Clone, Default)]
pub(super) struct Doors(Arc<Mutex<HashMap<u32, mpsc::UnboundedSender<Visitor>>>>);

impl Doors {
    fn all(&self) -> MutexGuard<'_, HashMap<u32, mpsc::UnboundedSender<Visitor>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Without somebody who waits the visitor is dropped, which refuses them.
    pub fn arrived(&self, port: u32, visitor: Visitor) {
        if let Some(door) = self.all().get(&port) {
            let _ = door.send(visitor);
        }
    }
}

/// The address the server listens on.
fn address(everywhere: bool) -> &'static str {
    if everywhere { "" } else { "localhost" }
}

impl Connection {
    /// Connects to an address as the server sees it.
    ///
    /// # Errors
    /// `Unreachable` when nothing answers there, `NotSupported` when the server allows no tunnels.
    pub(crate) async fn open_tcp(&self, host: &str, port: u16) -> Result<ChannelStream<Msg>> {
        self.handle
            .channel_open_direct_tcpip(host, u32::from(port), "127.0.0.1", 0)
            .await
            .map(Channel::into_stream)
            .map_err(|error| match error {
                russh::Error::ChannelOpenFailure(
                    ChannelOpenFailure::AdministrativelyProhibited,
                ) => Error::new(ErrorCode::NotSupported, "This server allows no tunnels.")
                    .with_hint("Set `AllowTcpForwarding yes` in the SSH settings of the server."),
                russh::Error::ChannelOpenFailure(_) => Error::new(
                    ErrorCode::Unreachable,
                    format!("Nothing answers at {host}:{port} on the server."),
                )
                .with_hint("Check that the service runs and listens there."),
                other => Error::new(ErrorCode::Disconnected, "The connection was lost.")
                    .with_detail(other.to_string()),
            })
    }

    /// Lets the server listen on a port (0 lets it choose) and returns it with who comes.
    ///
    /// # Errors
    /// When the server refuses.
    pub(crate) async fn listen(
        &self,
        everywhere: bool,
        port: u16,
    ) -> Result<(u16, mpsc::UnboundedReceiver<Visitor>)> {
        let (door, visitors) = mpsc::unbounded_channel();
        if port != 0 {
            self.doors.all().insert(u32::from(port), door.clone());
        }
        let chosen = self
            .handle
            .tcpip_forward(address(everywhere), u32::from(port))
            .await
            .map_err(|error| {
                self.doors.all().remove(&u32::from(port));
                Error::new(
                    ErrorCode::Remote,
                    format!("The server did not open port {port}."),
                )
                .with_hint(
                    "The port may be in use, or below 1024, or the server allows no tunnels.",
                )
                .with_detail(error.to_string())
            })?;
        if port == 0 {
            self.doors.all().insert(chosen, door);
            return Ok((u16::try_from(chosen).unwrap_or_default(), visitors));
        }
        Ok((port, visitors))
    }

    pub(crate) async fn stop_listening(&self, everywhere: bool, port: u16) {
        self.doors.all().remove(&u32::from(port));
        let _ = self
            .handle
            .cancel_tcpip_forward(address(everywhere), u32::from(port))
            .await;
    }
}
