//! The encrypted container: a readable header followed by one encrypted block.
//!
//! ```text
//! "VYRONVLT"  8   format mark
//! version     2   format version (1)
//! source      1   where the key comes from: 0 keychain, 1 master password, 2 export password
//! memory      4   Argon2id cost: KiB      \
//! passes      4   Argon2id cost: passes    } zero when the key is in the keychain
//! lanes       4   Argon2id cost: lanes    /
//! salt       16
//! nonce      24
//! ciphertext  n   XChaCha20-Poly1305, with the whole header as authenticated data
//! ```
//!
//! Numbers are little-endian. Changing any byte, header included, makes decryption fail.

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use zeroize::Zeroizing;

use crate::error::{Error, Result};

const MARK: &[u8; 8] = b"VYRONVLT";
const FORMAT: u16 = 1;
const HEADER_LEN: usize = 8 + 2 + 1 + 12 + 16 + 24;

pub(super) type VaultKey = Zeroizing<[u8; 32]>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    Keychain,
    Master,
    Export,
}

/// Cost of turning a password into a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Cost {
    pub(super) memory_kib: u32,
    pub(super) passes: u32,
    pub(super) lanes: u32,
}

impl Cost {
    pub(super) const NONE: Self = Self {
        memory_kib: 0,
        passes: 0,
        lanes: 0,
    };
    /// About 130 ms on the development machine (see `derivation_time`).
    pub(super) const STANDARD: Self = Self {
        memory_kib: 64 * 1024,
        passes: 3,
        lanes: 1,
    };
    /// Upper limits accepted from a file, so a crafted file cannot exhaust memory.
    const MAX: Self = Self {
        memory_kib: 1024 * 1024,
        passes: 16,
        lanes: 16,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Header {
    pub(super) source: Source,
    pub(super) cost: Cost,
    pub(super) salt: [u8; 16],
    nonce: [u8; 24],
}

impl Header {
    pub(super) fn new(source: Source, cost: Cost, salt: [u8; 16]) -> Self {
        Self {
            source,
            cost,
            salt,
            nonce: [0; 24],
        }
    }

    fn to_bytes(self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER_LEN);
        out.extend_from_slice(MARK);
        out.extend_from_slice(&FORMAT.to_le_bytes());
        out.push(match self.source {
            Source::Keychain => 0,
            Source::Master => 1,
            Source::Export => 2,
        });
        for number in [self.cost.memory_kib, self.cost.passes, self.cost.lanes] {
            out.extend_from_slice(&number.to_le_bytes());
        }
        out.extend_from_slice(&self.salt);
        out.extend_from_slice(&self.nonce);
        out
    }

    /// `None` when the bytes are not a container this version understands.
    pub(super) fn parse(file: &[u8]) -> Option<Self> {
        let bytes = file.get(..HEADER_LEN)?;
        let number = |at: usize| -> Option<u32> {
            Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
        };
        if bytes.get(..8)? != MARK || bytes.get(8..10)? != FORMAT.to_le_bytes() {
            return None;
        }
        let source = match bytes.get(10)? {
            0 => Source::Keychain,
            1 => Source::Master,
            2 => Source::Export,
            _ => return None,
        };
        let cost = Cost {
            memory_kib: number(11)?,
            passes: number(15)?,
            lanes: number(19)?,
        };
        let max = Cost::MAX;
        if cost.memory_kib > max.memory_kib || cost.passes > max.passes || cost.lanes > max.lanes {
            return None;
        }
        Some(Self {
            source,
            cost,
            salt: bytes.get(23..39)?.try_into().ok()?,
            nonce: bytes.get(39..63)?.try_into().ok()?,
        })
    }
}

pub(super) fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes)
        .map_err(|_| Error::internal("The system gave no random numbers."))?;
    Ok(bytes)
}

pub(super) fn derive(password: &str, header: &Header) -> Result<VaultKey> {
    let failed = |_| Error::internal("The password could not be turned into a key.");
    let Cost {
        memory_kib,
        passes,
        lanes,
    } = header.cost;
    let params = Params::new(memory_kib, passes, lanes, Some(32)).map_err(failed)?;
    let mut key = VaultKey::default();
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), &header.salt, key.as_mut_slice())
        .map_err(failed)?;
    Ok(key)
}

/// Encrypts with a fresh nonce and returns the complete file.
pub(super) fn seal(header: Header, key: &VaultKey, plain: &[u8]) -> Result<Vec<u8>> {
    let header = Header {
        nonce: random()?,
        ..header
    };
    let mut file = header.to_bytes();
    let body = XChaCha20Poly1305::new(&Key::from(**key))
        .encrypt(
            &XNonce::from(header.nonce),
            Payload {
                msg: plain,
                aad: &file,
            },
        )
        .map_err(|_| Error::internal("The vault could not be encrypted."))?;
    file.extend_from_slice(&body);
    Ok(file)
}

/// `None` when the key is wrong or any byte was changed.
pub(super) fn open(file: &[u8], key: &VaultKey) -> Option<Zeroizing<Vec<u8>>> {
    let header = Header::parse(file)?;
    let (aad, msg) = file.split_at_checked(HEADER_LEN)?;
    XChaCha20Poly1305::new(&Key::from(**key))
        .decrypt(&XNonce::from(header.nonce), Payload { msg, aad })
        .ok()
        .map(Zeroizing::new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_changed_byte_is_noticed() {
        let key = VaultKey::new(random().unwrap());
        let header = Header::new(Source::Keychain, Cost::NONE, [7; 16]);
        let file = seal(header, &key, b"content").unwrap();
        assert_eq!(open(&file, &key).unwrap().as_slice(), b"content");
        for at in 0..file.len() {
            let mut changed = file.clone();
            changed[at] ^= 1;
            assert!(open(&changed, &key).is_none(), "byte {at} is not protected");
        }
        for len in 0..file.len() {
            assert!(open(&file[..len], &key).is_none());
        }
    }

    #[test]
    fn every_write_uses_a_new_nonce() {
        let key = VaultKey::default();
        let header = Header::new(Source::Keychain, Cost::NONE, [0; 16]);
        assert_ne!(
            seal(header, &key, b"x").unwrap(),
            seal(header, &key, b"x").unwrap()
        );
    }

    /// `cargo test --release -p vyron-core derivation_time -- --ignored --nocapture`
    #[test]
    #[ignore = "a measurement, not a check"]
    fn derivation_time() {
        let header = Header::new(Source::Master, Cost::STANDARD, [1; 16]);
        for _ in 0..5 {
            let start = std::time::Instant::now();
            derive("a password", &header).unwrap();
            println!("{} ms", start.elapsed().as_millis());
        }
    }

    #[test]
    fn absurd_costs_from_a_file_are_refused() {
        let cost = Cost {
            memory_kib: u32::MAX,
            passes: 3,
            lanes: 1,
        };
        let bytes = Header::new(Source::Master, cost, [0; 16]).to_bytes();
        assert!(Header::parse(&bytes).is_none());
    }
}
