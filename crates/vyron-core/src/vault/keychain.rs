//! Where the vault key lives when there is no master password: the system keychain.

use zeroize::Zeroizing;

use super::crypto::VaultKey;
use crate::error::{Error, ErrorCode, Result};

/// A place that keeps one 32-byte key for the current user.
pub trait KeyStore: Send + Sync {
    /// `Ok(None)` when the store works but holds no key.
    ///
    /// # Errors
    /// When the store is missing or locked.
    fn load(&self) -> Result<Option<Zeroizing<[u8; 32]>>>;
    /// # Errors
    /// When the store is missing or locked.
    fn save(&self, key: &Zeroizing<[u8; 32]>) -> Result<()>;
    /// # Errors
    /// When the store is missing or locked.
    fn delete(&self) -> Result<()>;
}

/// The keychain of the operating system.
#[derive(Debug)]
pub struct OsKeychain {
    service: String,
}

impl OsKeychain {
    #[must_use]
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }

    fn entry(&self) -> Result<keyring::Entry> {
        keyring::Entry::new(&self.service, "vault-key").map_err(unavailable)
    }
}

#[allow(clippy::needless_pass_by_value, reason = "used as a map_err function")]
fn unavailable(error: keyring::Error) -> Error {
    Error::new(
        ErrorCode::KeychainUnavailable,
        "The system keychain is not available.",
    )
    .with_hint("Unlock the keychain and try again, or protect the vault with a master password.")
    .with_detail(error.to_string())
}

impl KeyStore for OsKeychain {
    fn load(&self) -> Result<Option<VaultKey>> {
        let secret = match self.entry()?.get_secret() {
            Ok(secret) => Zeroizing::new(secret),
            Err(keyring::Error::NoEntry) => return Ok(None),
            Err(error) => return Err(unavailable(error)),
        };
        let key: [u8; 32] = secret.as_slice().try_into().map_err(|_| {
            Error::new(
                ErrorCode::KeychainUnavailable,
                "The key in the system keychain is damaged.",
            )
        })?;
        Ok(Some(Zeroizing::new(key)))
    }

    fn save(&self, key: &VaultKey) -> Result<()> {
        self.entry()?
            .set_secret(key.as_slice())
            .map_err(unavailable)
    }

    fn delete(&self) -> Result<()> {
        match self.entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(unavailable(error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Uses the real keychain, so it only runs where that is wanted:
    /// `scripts/desktop/keychain-check.sh` runs it with a throw-away one.
    #[test]
    #[ignore = "writes to the keychain of the current user"]
    fn the_real_keychain_keeps_a_key() {
        let service = "app.vyron.test";
        let key = Zeroizing::new([7_u8; 32]);
        OsKeychain::new(service).delete().unwrap();
        assert!(OsKeychain::new(service).load().unwrap().is_none());
        OsKeychain::new(service).save(&key).unwrap();
        assert_eq!(OsKeychain::new(service).load().unwrap().unwrap(), key);
        // Another program sees it too, so it is not just kept in this process.
        #[cfg(target_os = "linux")]
        {
            let found = std::process::Command::new("secret-tool")
                .args(["search", "--all", "service", service])
                .output()
                .unwrap();
            let text = [found.stdout, found.stderr].concat();
            assert!(String::from_utf8_lossy(&text).contains(service));
        }
        OsKeychain::new(service).delete().unwrap();
        assert!(OsKeychain::new(service).load().unwrap().is_none());
    }
}
