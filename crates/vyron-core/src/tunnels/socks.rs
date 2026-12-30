//! The part of SOCKS version 5 (RFC 1928) that programs use: connecting, without a login.

use std::net::{Ipv4Addr, Ipv6Addr};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};
use tokio::time::timeout;

const VERSION: u8 = 5;
const NO_LOGIN: u8 = 0;
const NONE_FITS: u8 = 0xff;
const CONNECT: u8 = 1;
const NOT_SUPPORTED: u8 = 7;
const UNREACHABLE: u8 = 5;
const PATIENCE: Duration = Duration::from_secs(10);

/// Greets the program and reads where it wants to go. Nothing when it is not understood.
pub(super) async fn read_target(
    stream: &mut (impl AsyncRead + AsyncWrite + Unpin),
) -> Option<(String, u16)> {
    timeout(PATIENCE, negotiate(stream)).await.ok()?.ok()?
}

async fn negotiate(
    stream: &mut (impl AsyncRead + AsyncWrite + Unpin),
) -> std::io::Result<Option<(String, u16)>> {
    if stream.read_u8().await? != VERSION {
        return Ok(None);
    }
    let mut logins = vec![0; usize::from(stream.read_u8().await?)];
    stream.read_exact(&mut logins).await?;
    if !logins.contains(&NO_LOGIN) {
        stream.write_all(&[VERSION, NONE_FITS]).await?;
        return Ok(None);
    }
    stream.write_all(&[VERSION, NO_LOGIN]).await?;

    let mut request = [0; 4];
    stream.read_exact(&mut request).await?;
    let host = match request[3] {
        1 => Ipv4Addr::from(stream.read_u32().await?).to_string(),
        3 => {
            let mut name = vec![0; usize::from(stream.read_u8().await?)];
            stream.read_exact(&mut name).await?;
            let Ok(name) = String::from_utf8(name) else {
                return Ok(None);
            };
            name
        }
        4 => Ipv6Addr::from(stream.read_u128().await?).to_string(),
        _ => return Ok(None),
    };
    let port = stream.read_u16().await?;
    if request[0] != VERSION || request[1] != CONNECT {
        reply(stream, NOT_SUPPORTED).await?;
        return Ok(None);
    }
    Ok(Some((host, port)))
}

async fn reply(stream: &mut (impl AsyncWrite + Unpin), code: u8) -> std::io::Result<()> {
    // The address at the end is of no use to anybody here.
    stream
        .write_all(&[VERSION, code, 0, 1, 0, 0, 0, 0, 0, 0])
        .await
}

/// Tells the program whether it is connected. Returns whether it is still there.
pub(super) async fn answer(stream: &mut (impl AsyncWrite + Unpin), connected: bool) -> bool {
    reply(stream, if connected { 0 } else { UNREACHABLE })
        .await
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn said(bytes: &[u8]) -> (Option<(String, u16)>, Vec<u8>) {
        let (mut program, mut proxy) = tokio::io::duplex(1024);
        program.write_all(bytes).await.unwrap();
        program.shutdown().await.unwrap();
        let target = read_target(&mut proxy).await;
        drop(proxy);
        let mut answer = Vec::new();
        program.read_to_end(&mut answer).await.unwrap();
        (target, answer)
    }

    #[tokio::test]
    async fn names_and_addresses_are_read() {
        let name = b"\x05\x02\x00\x02\x05\x01\x00\x03\x07db.priv\x15\x38";
        assert_eq!(said(name).await.0, Some(("db.priv".into(), 5432)));
        let v4 = b"\x05\x01\x00\x05\x01\x00\x01\x0a\x00\x00\x07\x00\x50";
        assert_eq!(said(v4).await.0, Some(("10.0.0.7".into(), 80)));
        let mut v6 = b"\x05\x01\x00\x05\x01\x00\x04".to_vec();
        v6.extend([0; 15]);
        v6.extend([1, 0, 80]);
        assert_eq!(said(&v6).await.0, Some(("::1".into(), 80)));
    }

    #[tokio::test]
    async fn anything_else_is_refused() {
        assert_eq!(said(b"GET / HTTP/1.1\r\n").await, (None, vec![]));
        assert_eq!(said(b"\x05\x01\x02").await, (None, vec![5, 0xff]));
        // Asks to listen instead of to connect.
        let (target, answer) = said(b"\x05\x01\x00\x05\x02\x00\x01\x00\x00\x00\x00\x00\x50").await;
        assert_eq!((target, answer[3]), (None, NOT_SUPPORTED));
        assert_eq!(said(b"\x05\x01\x00\x05\x01").await.0, None);
    }
}
