//! The vault: one encrypted file with everything the user saves.
//!
//! - `vault.bin` is the vault, `vault.bak` the version before the last change.
//! - Without app lock the key is random and kept in the system keychain. With app lock it
//!   is derived from the master password and stored nowhere.
//! - Both files always use the current key. Otherwise an old password would still open the
//!   backup after a password change.

mod crypto;
mod file;
mod idle;
mod keychain;

use std::fmt;
use std::path::{Path, PathBuf};

use serde::Serialize;
use zeroize::Zeroizing;

use crate::error::{Error, ErrorCode, Result};
use crate::store::Data;
use crypto::{Cost, Header, Source, VaultKey};

pub use idle::{IdleLock, TICK};
pub use keychain::{KeyStore, OsKeychain};

/// Shortest master or export password accepted.
pub const MIN_PASSWORD_CHARS: usize = 8;

/// What the app has to show when it starts or after a lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// First start: nothing saved yet.
    Missing,
    /// The master password is needed.
    Locked,
    /// Opens with the key in the system keychain; no question needed.
    Closed,
    Open,
}

struct OpenVault {
    header: Header,
    key: VaultKey,
    data: Data,
}

pub struct Vault {
    folder: PathBuf,
    keys: Box<dyn KeyStore>,
    cost: Cost,
    open: Option<OpenVault>,
}

// Written by hand so that neither the key nor the content can end up in a log.
impl fmt::Debug for Vault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Vault")
            .field("folder", &self.folder)
            .field("open", &self.open.is_some())
            .finish_non_exhaustive()
    }
}

fn wrong_password() -> Error {
    Error::new(ErrorCode::WrongPassword, "The password is not correct.")
}

fn corrupt() -> Error {
    Error::new(
        ErrorCode::VaultCorrupt,
        "The vault file and its backup are both damaged.",
    )
    .with_hint("Restore vault.bin from your own backup, or import an exported configuration.")
}

fn check_new_password(password: &str) -> Result<()> {
    if password.chars().count() < MIN_PASSWORD_CHARS {
        return Err(Error::invalid_input(format!(
            "The password must have at least {MIN_PASSWORD_CHARS} characters."
        )));
    }
    Ok(())
}

fn to_json(data: &Data) -> Result<Zeroizing<Vec<u8>>> {
    serde_json::to_vec(data)
        .map(Zeroizing::new)
        .map_err(|_| Error::internal("The vault content could not be written."))
}

impl Vault {
    #[must_use]
    pub fn new(folder: PathBuf, keys: Box<dyn KeyStore>) -> Self {
        Self {
            folder,
            keys,
            cost: Cost::STANDARD,
            open: None,
        }
    }

    fn main_file(&self) -> PathBuf {
        self.folder.join("vault.bin")
    }

    fn backup_file(&self) -> PathBuf {
        self.folder.join("vault.bak")
    }

    /// The vault file and its backup, whichever exist.
    fn files(&self) -> Result<Vec<Vec<u8>>> {
        let files = [self.main_file(), self.backup_file()];
        files
            .iter()
            .filter_map(|path| file::read_optional(path).transpose())
            .collect()
    }

    /// # Errors
    /// When the files exist but cannot be read.
    pub fn status(&self) -> Result<Status> {
        if self.open.is_some() {
            return Ok(Status::Open);
        }
        let files = self.files()?;
        if files.is_empty() {
            return Ok(Status::Missing);
        }
        let source = files
            .iter()
            .find_map(|file| Header::parse(file))
            .ok_or_else(corrupt)?
            .source;
        Ok(if source == Source::Master {
            Status::Locked
        } else {
            Status::Closed
        })
    }

    /// Whether a master password protects the open vault.
    #[must_use]
    pub fn has_app_lock(&self) -> bool {
        self.open
            .as_ref()
            .is_some_and(|open| open.header.source == Source::Master)
    }

    /// Creates the vault on first start. Without a password the key goes to the keychain.
    ///
    /// # Errors
    /// `KeychainUnavailable` when there is no keychain: ask for a master password then.
    pub fn create(&mut self, password: Option<&str>) -> Result<()> {
        if !self.files()?.is_empty() {
            return Err(Error::invalid_input("A vault already exists."));
        }
        self.rekey(password, Data::default())
    }

    /// Opens the vault. Returns `true` when the file was damaged and the backup was used.
    ///
    /// # Errors
    /// `WrongPassword`, `KeychainUnavailable` or `VaultCorrupt`.
    pub fn unlock(&mut self, password: Option<&str>) -> Result<bool> {
        let mut key_did_not_fit = false;
        for path in [self.main_file(), self.backup_file()] {
            let is_backup = path == self.backup_file();
            let Some(bytes) = file::read_optional(&path)? else {
                continue;
            };
            let Some(header) = Header::parse(&bytes) else {
                continue;
            };
            let key = match header.source {
                Source::Keychain => self.keys.load()?.ok_or_else(|| {
                    Error::new(
                        ErrorCode::KeychainUnavailable,
                        "The system keychain no longer holds the key of this vault.",
                    )
                    .with_hint("Import an exported configuration to start again.")
                })?,
                Source::Master => crypto::derive(password.ok_or_else(wrong_password)?, &header)?,
                Source::Export => continue,
            };
            let Some(plain) = crypto::open(&bytes, &key) else {
                key_did_not_fit |= header.source == Source::Master;
                continue;
            };
            let data = Data::from_json(&plain)?;
            if is_backup {
                // Repair the main file; the backup stays as it is.
                file::write_atomic(&self.main_file(), &bytes)?;
            }
            self.open = Some(OpenVault { header, key, data });
            return Ok(is_backup);
        }
        // A damaged file and a wrong password look the same; the password is far likelier.
        Err(if key_did_not_fit {
            wrong_password()
        } else {
            corrupt()
        })
    }

    /// Forgets the key and the content.
    pub fn lock(&mut self) {
        self.open = None;
    }

    /// # Errors
    /// `VaultLocked` when the vault is not open.
    pub fn data(&self) -> Result<&Data> {
        self.open.as_ref().map(|open| &open.data).ok_or_else(locked)
    }

    /// Changes the content and saves it. When the change or the save fails, nothing changes.
    ///
    /// # Errors
    /// The error of `change`, `VaultLocked`, or a file error.
    pub fn update<T>(&mut self, change: impl FnOnce(&mut Data) -> Result<T>) -> Result<T> {
        let (main, backup) = (self.main_file(), self.backup_file());
        let open = self.open.as_mut().ok_or_else(locked)?;
        let mut data = open.data.clone();
        let result = change(&mut data)?;
        let bytes = crypto::seal(open.header, &open.key, &to_json(&data)?)?;
        if let Some(previous) = file::read_optional(&main)? {
            // Never replace a good backup with a file that was damaged meanwhile.
            if crypto::open(&previous, &open.key).is_some() {
                file::write_atomic(&backup, &previous)?;
            }
        }
        file::write_atomic(&main, &bytes)?;
        open.data = data;
        Ok(result)
    }

    /// Switches app lock on, or changes the master password.
    ///
    /// # Errors
    /// When the vault is locked, the password is too short, or saving fails.
    pub fn set_password(&mut self, password: &str) -> Result<()> {
        let data = self.data()?.clone();
        self.rekey(Some(password), data)
    }

    /// Switches app lock off. The master password is asked for again.
    ///
    /// # Errors
    /// `WrongPassword`, or `KeychainUnavailable` when there is nowhere to keep the key.
    pub fn remove_password(&mut self, password: &str) -> Result<()> {
        self.verify_password(password)?;
        let data = self.data()?.clone();
        self.rekey(None, data)
    }

    /// Checks the master password of the open vault (before showing or changing something).
    ///
    /// # Errors
    /// `WrongPassword` when it differs or no app lock is set.
    pub fn verify_password(&self, password: &str) -> Result<()> {
        let open = self.open.as_ref().ok_or_else(locked)?;
        if open.header.source != Source::Master {
            return Err(wrong_password());
        }
        let key = crypto::derive(password, &open.header)?;
        // Compared through the cipher, which does it in constant time.
        let sample = crypto::seal(open.header, &open.key, b"check")?;
        crypto::open(&sample, &key)
            .map(|_| ())
            .ok_or_else(wrong_password)
    }

    /// Saves `data` under a new key, in both files.
    fn rekey(&mut self, password: Option<&str>, data: Data) -> Result<()> {
        let (header, key) = match password {
            Some(password) => {
                check_new_password(password)?;
                let header = Header::new(Source::Master, self.cost, crypto::random()?);
                let key = crypto::derive(password, &header)?;
                (header, key)
            }
            None => {
                let key = VaultKey::new(crypto::random()?);
                self.keys.save(&key)?;
                (Header::new(Source::Keychain, Cost::NONE, [0; 16]), key)
            }
        };
        let bytes = crypto::seal(header, &key, &to_json(&data)?)?;
        // Main file first: if this stops half way, the backup still opens with the old key.
        file::write_atomic(&self.main_file(), &bytes)?;
        file::write_atomic(&self.backup_file(), &bytes)?;
        if password.is_some() {
            // The old key opens nothing any more. Failing to delete it is harmless.
            let _ = self.keys.delete();
        }
        self.open = Some(OpenVault { header, key, data });
        Ok(())
    }

    /// The whole configuration as a password-protected file.
    ///
    /// # Errors
    /// When the vault is locked or the password is too short.
    pub fn export(&self, password: &str) -> Result<Vec<u8>> {
        check_new_password(password)?;
        let header = Header::new(Source::Export, self.cost, crypto::random()?);
        let key = crypto::derive(password, &header)?;
        crypto::seal(header, &key, &to_json(self.data()?)?)
    }

    /// Writes [`Self::export`] to a file the user chose.
    ///
    /// # Errors
    /// Those of [`Self::export`], or a file error.
    pub fn export_to(&self, path: &Path, password: &str) -> Result<()> {
        file::write_atomic(path, &self.export(password)?)
    }

    /// Reads a file the user chose and passes it to [`Self::import`].
    ///
    /// # Errors
    /// Those of [`Self::import`], or a file error.
    pub fn import_from(&mut self, path: &Path, password: &str) -> Result<()> {
        let bytes = std::fs::read(path).map_err(|error| file::io_error("Reading", path, &error))?;
        self.import(&bytes, password)
    }

    /// Replaces the content of the open vault with an exported file.
    ///
    /// # Errors
    /// `InvalidInput` when it is not an export, `WrongPassword` when it does not open.
    pub fn import(&mut self, exported: &[u8], password: &str) -> Result<()> {
        self.data()?;
        let header = Header::parse(exported)
            .filter(|header| header.source == Source::Export)
            .ok_or_else(|| Error::invalid_input("This is not an exported VYRON configuration."))?;
        let key = crypto::derive(password, &header)?;
        let plain = crypto::open(exported, &key).ok_or_else(wrong_password)?;
        let imported = Data::from_json(&plain)?;
        self.update(|data| {
            *data = imported;
            Ok(())
        })
    }
}

fn locked() -> Error {
    Error::new(ErrorCode::VaultLocked, "The vault is locked.").with_hint("Unlock VYRON first.")
}

#[cfg(test)]
mod tests;
