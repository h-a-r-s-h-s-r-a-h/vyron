use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use tempfile::TempDir;

use super::*;

/// A keychain in memory; `None` stands for a system without one.
#[derive(Clone, Default)]
struct FakeKeychain(Arc<Mutex<Option<Option<VaultKey>>>>);

impl FakeKeychain {
    fn working() -> Self {
        Self(Arc::new(Mutex::new(Some(None))))
    }

    fn with<T>(&self, action: impl FnOnce(&mut Option<VaultKey>) -> T) -> Result<T> {
        self.0
            .lock()
            .unwrap()
            .as_mut()
            .map(action)
            .ok_or_else(|| Error::new(ErrorCode::KeychainUnavailable, "No keychain."))
    }
}

impl KeyStore for FakeKeychain {
    fn load(&self) -> Result<Option<VaultKey>> {
        self.with(|slot| slot.clone())
    }
    fn save(&self, key: &VaultKey) -> Result<()> {
        self.with(|slot| *slot = Some(key.clone()))
    }
    fn delete(&self) -> Result<()> {
        self.with(|slot| *slot = None)
    }
}

fn vault(folder: &Path, keys: &FakeKeychain) -> Vault {
    let mut vault = Vault::new(folder.to_owned(), Box::new(keys.clone()));
    vault.cost = Cost {
        memory_kib: 64,
        passes: 1,
        lanes: 1,
    }; // fast, for tests only
    vault
}

fn set_scrollback(vault: &mut Vault, lines: u32) {
    vault
        .update(|data| {
            data.settings.scrollback = lines;
            Ok(())
        })
        .unwrap();
}

fn scrollback(vault: &Vault) -> u32 {
    vault.data().unwrap().settings.scrollback
}

const PASSWORD: &str = "correct horse";

#[test]
fn opens_without_a_question_through_the_keychain() {
    let (dir, keys) = (TempDir::new().unwrap(), FakeKeychain::working());
    let mut first = vault(dir.path(), &keys);
    assert_eq!(first.status().unwrap(), Status::Missing);
    first.create(None).unwrap();
    set_scrollback(&mut first, 1234);

    let mut second = vault(dir.path(), &keys);
    assert_eq!(second.status().unwrap(), Status::Closed);
    assert!(!second.unlock(None).unwrap());
    assert_eq!(scrollback(&second), 1234);
}

#[test]
fn a_system_without_keychain_needs_a_password() {
    let (dir, keys) = (TempDir::new().unwrap(), FakeKeychain::default());
    let mut vault = vault(dir.path(), &keys);
    assert_eq!(
        vault.create(None).unwrap_err().code,
        ErrorCode::KeychainUnavailable
    );
    assert_eq!(
        vault.status().unwrap(),
        Status::Missing,
        "nothing may be left behind"
    );
    vault.create(Some(PASSWORD)).unwrap();
    assert!(vault.has_app_lock());
}

#[test]
fn only_the_right_password_opens_it() {
    let (dir, keys) = (TempDir::new().unwrap(), FakeKeychain::working());
    let mut vault = vault(dir.path(), &keys);
    vault.create(Some(PASSWORD)).unwrap();
    set_scrollback(&mut vault, 900);
    vault.lock();
    assert_eq!(vault.status().unwrap(), Status::Locked);
    assert_eq!(vault.data().unwrap_err().code, ErrorCode::VaultLocked);
    for wrong in [
        None,
        Some(""),
        Some("correct horsf"),
        Some("Correct horse"),
        Some("correct horse "),
    ] {
        assert_eq!(
            vault.unlock(wrong).unwrap_err().code,
            ErrorCode::WrongPassword
        );
        assert_eq!(vault.status().unwrap(), Status::Locked);
    }
    vault.unlock(Some(PASSWORD)).unwrap();
    assert_eq!(scrollback(&vault), 900);
}

#[test]
fn after_a_password_change_the_old_one_opens_neither_file() {
    let (dir, keys) = (TempDir::new().unwrap(), FakeKeychain::working());
    let mut vault = vault(dir.path(), &keys);
    vault.create(Some(PASSWORD)).unwrap();
    set_scrollback(&mut vault, 900);
    vault.set_password("another password").unwrap();
    vault.lock();
    assert_eq!(
        vault.unlock(Some(PASSWORD)).unwrap_err().code,
        ErrorCode::WrongPassword
    );
    // Not even when the main file is gone and only the backup is left.
    fs::remove_file(dir.path().join("vault.bin")).unwrap();
    assert_eq!(
        vault.unlock(Some(PASSWORD)).unwrap_err().code,
        ErrorCode::WrongPassword
    );
    assert!(vault.unlock(Some("another password")).unwrap());
    assert_eq!(scrollback(&vault), 900);
}

#[test]
fn switching_app_lock_on_and_off_moves_the_key() {
    let (dir, keys) = (TempDir::new().unwrap(), FakeKeychain::working());
    let mut vault = vault(dir.path(), &keys);
    vault.create(None).unwrap();
    vault.set_password(PASSWORD).unwrap();
    assert!(
        keys.load().unwrap().is_none(),
        "the keychain must not keep a key"
    );
    assert_eq!(
        vault.remove_password("not the one").unwrap_err().code,
        ErrorCode::WrongPassword
    );
    vault.remove_password(PASSWORD).unwrap();
    vault.lock();
    assert_eq!(vault.status().unwrap(), Status::Closed);
    vault.unlock(None).unwrap();
}

#[test]
fn a_damaged_vault_is_repaired_from_its_backup() {
    let (dir, keys) = (TempDir::new().unwrap(), FakeKeychain::working());
    let mut vault = vault(dir.path(), &keys);
    vault.create(Some(PASSWORD)).unwrap();
    set_scrollback(&mut vault, 1000);
    set_scrollback(&mut vault, 2000);
    let path = dir.path().join("vault.bin");
    let good = fs::read(&path).unwrap();
    let mut flipped = good.clone();
    *flipped.last_mut().unwrap() ^= 1;
    for damaged in [
        flipped,
        good[..40].to_vec(),
        Vec::new(),
        b"garbage".to_vec(),
    ] {
        vault.lock();
        fs::write(&path, damaged).unwrap();
        assert!(
            vault.unlock(Some(PASSWORD)).unwrap(),
            "must report that the backup was used"
        );
        assert_eq!(
            scrollback(&vault),
            1000,
            "the backup is the state before the last change"
        );
        vault.lock();
        assert!(
            !vault.unlock(Some(PASSWORD)).unwrap(),
            "must be repaired now"
        );
    }
}

#[test]
fn both_files_damaged_is_an_error_and_nothing_is_overwritten() {
    let (dir, keys) = (TempDir::new().unwrap(), FakeKeychain::working());
    let mut vault = vault(dir.path(), &keys);
    vault.create(None).unwrap();
    vault.lock();
    for name in ["vault.bin", "vault.bak"] {
        fs::write(dir.path().join(name), b"garbage").unwrap();
    }
    assert_eq!(
        vault.unlock(None).unwrap_err().code,
        ErrorCode::VaultCorrupt
    );
    assert_eq!(vault.status().unwrap_err().code, ErrorCode::VaultCorrupt);
    assert!(vault.create(None).is_err());
    assert_eq!(fs::read(dir.path().join("vault.bin")).unwrap(), b"garbage");
}

#[test]
fn a_failed_change_changes_nothing() {
    let (dir, keys) = (TempDir::new().unwrap(), FakeKeychain::working());
    let mut vault = vault(dir.path(), &keys);
    vault.create(None).unwrap();
    let before = fs::read(dir.path().join("vault.bin")).unwrap();
    let result: Result<()> = vault.update(|data| {
        data.settings.scrollback = 1;
        Err(Error::invalid_input("no"))
    });
    assert!(result.is_err());
    assert_eq!(scrollback(&vault), 10_000);
    assert_eq!(fs::read(dir.path().join("vault.bin")).unwrap(), before);
}

#[test]
fn an_export_opens_elsewhere_with_its_own_password_only() {
    let (dir, other) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let mut source = vault(dir.path(), &FakeKeychain::working());
    source.create(Some(PASSWORD)).unwrap();
    set_scrollback(&mut source, 4321);
    let exported = source.export("export password").unwrap();

    let mut target = vault(other.path(), &FakeKeychain::working());
    target.create(None).unwrap();
    assert_eq!(
        target.import(&exported, PASSWORD).unwrap_err().code,
        ErrorCode::WrongPassword
    );
    let vault_file = fs::read(dir.path().join("vault.bin")).unwrap();
    assert_eq!(
        target.import(&vault_file, PASSWORD).unwrap_err().code,
        ErrorCode::InvalidInput
    );
    assert_eq!(scrollback(&target), 10_000);
    target.import(&exported, "export password").unwrap();
    assert_eq!(scrollback(&target), 4321);
}

#[test]
fn nothing_readable_reaches_the_disk() {
    let (dir, keys) = (TempDir::new().unwrap(), FakeKeychain::working());
    let mut vault = vault(dir.path(), &keys);
    vault.create(Some(PASSWORD)).unwrap();
    set_scrollback(&mut vault, 54_321);
    fs::write(
        dir.path().join("export"),
        vault.export("export password").unwrap(),
    )
    .unwrap();
    let mut files = 0;
    for entry in fs::read_dir(dir.path()).unwrap() {
        let bytes = fs::read(entry.unwrap().path()).unwrap();
        files += 1;
        for secret in [
            PASSWORD,
            "export password",
            "54321",
            "scrollback",
            "settings",
        ] {
            let found = bytes
                .windows(secret.len())
                .any(|part| part == secret.as_bytes());
            assert!(!found, "{secret:?} is readable on disk");
        }
    }
    assert_eq!(files, 3, "vault, backup and export; no temporary file left");
    assert!(!format!("{vault:?}").contains("54321"));
}

#[cfg(unix)]
#[test]
fn files_are_private() {
    use std::os::unix::fs::PermissionsExt as _;
    let (dir, keys) = (TempDir::new().unwrap(), FakeKeychain::working());
    vault(dir.path(), &keys).create(None).unwrap();
    for name in ["vault.bin", "vault.bak"] {
        let mode = fs::metadata(dir.path().join(name))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

#[test]
fn short_passwords_are_refused() {
    let (dir, keys) = (TempDir::new().unwrap(), FakeKeychain::working());
    let mut vault = vault(dir.path(), &keys);
    assert_eq!(
        vault.create(Some("1234567")).unwrap_err().code,
        ErrorCode::InvalidInput
    );
    vault.create(None).unwrap();
    assert!(vault.export("short").is_err());
}
