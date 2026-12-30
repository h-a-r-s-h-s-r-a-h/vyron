//! Encryption of content kept in the history file.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use zeroize::Zeroizing;

use crate::error::{Error, ErrorCode, Result};
use crate::secret::Secret;

const NONCE: usize = 24;

/// Lives in the vault, so the content is readable only while the vault is open.
pub(crate) struct BlobKey(Zeroizing<[u8; 32]>);

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|_| Error::internal("No random numbers available."))?;
    Ok(bytes)
}

impl BlobKey {
    /// A new key as it is saved in the vault.
    pub(crate) fn generate() -> Result<Secret> {
        let bytes = Zeroizing::new(random::<32>()?);
        Ok(Secret::new(STANDARD.encode(*bytes)))
    }

    pub(crate) fn from_secret(secret: &Secret) -> Result<Self> {
        let bytes = STANDARD.decode(secret.expose()).map(Zeroizing::new);
        let bytes = bytes
            .ok()
            .and_then(|bytes| <[u8; 32]>::try_from(&bytes[..]).ok());
        bytes
            .map(|bytes| Self(Zeroizing::new(bytes)))
            .ok_or_else(|| Error::internal("The key of the history is damaged."))
    }

    fn cipher(&self) -> XChaCha20Poly1305 {
        XChaCha20Poly1305::new((&*self.0).into())
    }

    pub(crate) fn seal(&self, content: &[u8]) -> Result<Vec<u8>> {
        let nonce = random::<NONCE>()?;
        let mut sealed = nonce.to_vec();
        sealed.extend(
            self.cipher()
                .encrypt(&XNonce::from(nonce), content)
                .map_err(|_| Error::internal("The content could not be encrypted."))?,
        );
        Ok(sealed)
    }

    pub(crate) fn open(&self, sealed: &[u8]) -> Result<Vec<u8>> {
        sealed
            .split_first_chunk::<NONCE>()
            .and_then(|(nonce, content)| self.cipher().decrypt(&XNonce::from(*nonce), content).ok())
            .ok_or_else(|| Error::new(ErrorCode::LocalIo, "This saved content could not be read."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_is_unreadable_without_the_key() {
        let key = BlobKey::from_secret(&BlobKey::generate().unwrap()).unwrap();
        let mut sealed = key.seal(b"TOKEN=abc").unwrap();
        assert!(!sealed.windows(3).any(|part| part == b"abc"));
        assert_eq!(key.open(&sealed).unwrap(), b"TOKEN=abc");
        *sealed.last_mut().unwrap() ^= 1;
        assert!(key.open(&sealed).is_err());
    }
}
