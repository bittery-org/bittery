//! The one key that the system keeps for this app: in the Keychain of macOS, the Credential Manager of
//! Windows, or the Secret Service of Linux (GNOME Keyring, KWallet). It seals the secrets, and those lie
//! in a file of the Runtime, because Windows takes no more than 2,560 bytes.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

use bittery_client_core::{RuntimeError, RuntimeErrorCode};
use bittery_client_native::{SealedSecrets, SealingKey};
use bittery_crypto_core::{decrypt, encrypt, generate_encryption_key, EncryptedData};
use keyring::Entry;
use std::{path::Path, sync::Mutex};
use zeroize::Zeroizing;

const NAME: &str = "bittery_key";

type Key = Zeroizing<[u8; 32]>;

pub(crate) struct DeviceKey {
    entry: Entry,
    /// `None` after a Wipe, until there is a secret again.
    key: Mutex<Option<Key>>,
    /// The system had none, so nothing that was sealed before opens again.
    is_new: bool,
}

/// Asks the system once for each start. `identifier` is the one of the app, so that two builds never get
/// each other's key.
pub(crate) async fn device_key(identifier: &str) -> keyring::Result<DeviceKey> {
    let identifier = identifier.to_owned();
    // The system may show a dialog, and on Linux the answer must not wait for this thread.
    let asked = tokio::task::spawn_blocking(move || DeviceKey::load(entry(&identifier)?));
    asked
        .await
        .map_err(|error| keyring::Error::PlatformFailure(error.into()))?
}

#[cfg(not(any(test, windows, target_os = "linux")))]
fn entry(identifier: &str) -> keyring::Result<Entry> {
    Entry::new(identifier, NAME)
}

#[cfg(all(target_os = "linux", not(test)))]
fn entry(identifier: &str) -> keyring::Result<Entry> {
    Ok(linux::entry(identifier))
}

#[cfg(all(windows, not(test)))]
fn entry(identifier: &str) -> keyring::Result<Entry> {
    let credential = windows::LocalCredential::new(identifier, NAME);
    Ok(Entry::new_with_credential(Box::new(credential)))
}

/// A test never sees the store of the person who runs it.
#[cfg(test)]
fn entry(identifier: &str) -> keyring::Result<Entry> {
    let store = keyring::mock::default_credential_builder();
    let credential = store.build(None, identifier, NAME)?;
    Ok(Entry::new_with_credential(credential))
}

impl DeviceKey {
    /// Makes a key if there is none. What another one has sealed is lost then, and whoever was signed in
    /// signs in anew. A store that does not answer is a failure and no missing key.
    pub(crate) fn load(entry: Entry) -> keyring::Result<Self> {
        let stored = match entry.get_secret() {
            Ok(stored) => Zeroizing::new(stored),
            Err(keyring::Error::NoEntry) => Zeroizing::default(),
            Err(error) => return Err(error),
        };
        let known = <[u8; 32]>::try_from(stored.as_slice()).map(Zeroizing::new);
        let is_new = known.is_err();
        let key = known.or_else(|_| new_key(&entry))?;
        Ok(Self {
            entry,
            key: Mutex::new(Some(key)),
            is_new,
        })
    }

    /// The secrets in this folder.
    pub(crate) fn open(self, folder: &Path) -> Result<SealedSecrets, RuntimeError> {
        let is_new = self.is_new;
        let secrets = SealedSecrets::open(&folder.join("secrets.sqlite"), Box::new(self))?;
        if is_new {
            secrets.clear()?;
        }
        Ok(secrets)
    }
}

fn new_key(entry: &Entry) -> keyring::Result<Key> {
    let key = Zeroizing::new(generate_encryption_key());
    entry.set_secret(&*key)?;
    Ok(key)
}

impl SealingKey for DeviceKey {
    fn seal(&self, plain: Zeroizing<Vec<u8>>) -> Result<Vec<u8>, RuntimeError> {
        let plain = std::str::from_utf8(&plain).map_err(|_| unavailable())?;
        let mut key = self.key.lock().map_err(|_| unavailable())?;
        let key = match &mut *key {
            Some(key) => key,
            none => none.insert(new_key(&self.entry).map_err(|_| unavailable())?),
        };
        let sealed = encrypt(plain, &**key).map_err(|_| unavailable())?;
        serde_json::to_vec(&sealed).map_err(|_| unavailable())
    }

    fn unseal(&self, sealed: Vec<u8>) -> Result<Option<Zeroizing<Vec<u8>>>, RuntimeError> {
        let sealed = serde_json::from_slice::<EncryptedData>(&sealed).ok();
        let key = self.key.lock().map_err(|_| unavailable())?;
        let opened = sealed.zip(key.as_ref());
        let opened = opened.and_then(|(sealed, key)| decrypt(&sealed, &**key).ok());
        Ok(opened.map(|opened| Zeroizing::new(opened.into_bytes())))
    }

    /// Whoever has kept a copy of the file from before cannot open it with what the system has later.
    fn retire(&self) -> Result<(), RuntimeError> {
        let mut key = self.key.lock().map_err(|_| unavailable())?;
        match self.entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => {
                *key = None;
                Ok(())
            }
            Err(_) => Err(unavailable()),
        }
    }
}

fn unavailable() -> RuntimeError {
    RuntimeError {
        code: RuntimeErrorCode::StorageUnavailable,
        message: "A secret could not be sealed".into(),
        team_page_problem: None,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use bittery_client_native::DeviceSecrets;
    use std::{
        path::PathBuf,
        sync::{
            atomic::{AtomicBool, AtomicUsize, Ordering},
            Arc,
        },
    };

    /// As much as the Credential Manager of Windows takes.
    const LIMIT: usize = 2560;

    /// The store of a system, in a file, so that it outlives the app of a test.
    #[derive(Clone, Debug)]
    pub(crate) struct TestStore {
        file: PathBuf,
        asked: Arc<AtomicUsize>,
        is_closed: Arc<AtomicBool>,
    }

    impl TestStore {
        pub(crate) fn new(folder: &Path) -> Self {
            Self {
                file: folder.join("test-store"),
                asked: Arc::default(),
                is_closed: Arc::default(),
            }
        }

        pub(crate) fn key(&self) -> keyring::Result<DeviceKey> {
            DeviceKey::load(Entry::new_with_credential(Box::new(self.clone())))
        }

        pub(crate) fn stored(&self) -> Option<Vec<u8>> {
            std::fs::read(&self.file).ok()
        }

        fn answer(&self) -> keyring::Result<()> {
            self.asked.fetch_add(1, Ordering::SeqCst);
            if self.is_closed.load(Ordering::SeqCst) {
                return Err(keyring::Error::NoStorageAccess("closed".into()));
            }
            Ok(())
        }
    }

    impl keyring::credential::CredentialApi for TestStore {
        fn set_secret(&self, secret: &[u8]) -> keyring::Result<()> {
            self.answer()?;
            if secret.len() > LIMIT {
                return Err(keyring::Error::TooLong("secret".into(), LIMIT as u32));
            }
            std::fs::write(&self.file, secret).unwrap();
            Ok(())
        }

        fn get_secret(&self) -> keyring::Result<Vec<u8>> {
            self.answer()?;
            std::fs::read(&self.file).map_err(|_| keyring::Error::NoEntry)
        }

        fn delete_credential(&self) -> keyring::Result<()> {
            self.answer()?;
            std::fs::remove_file(&self.file).map_err(|_| keyring::Error::NoEntry)
        }

        fn as_any(&self) -> &dyn std::any::Any {
            self
        }
    }

    fn secrets(folder: &Path, store: &TestStore) -> SealedSecrets {
        store.key().unwrap().open(folder).unwrap()
    }

    fn read(secrets: &SealedSecrets, name: &str) -> Option<String> {
        let value = secrets.get(name).unwrap();
        value.map(|value| value.to_string())
    }

    #[test]
    fn the_records_of_many_accounts_survive_a_start_with_a_store_as_small_as_that_of_windows() {
        let folder = tempfile::tempdir().unwrap();
        let store = TestStore::new(folder.path());
        let session = "s".repeat(4_800);
        let before = secrets(folder.path(), &store);
        for account in ["lena", "tom"] {
            before.set(account, &session).unwrap();
        }
        drop(before);

        store.asked.store(0, Ordering::SeqCst);
        let after = secrets(folder.path(), &store);
        assert_eq!(read(&after, "lena").as_ref(), Some(&session));
        after.set("lena", "another").unwrap();
        after.delete("tom").unwrap();
        assert_eq!(read(&after, "lena").unwrap(), "another");
        assert_eq!(read(&after, "tom"), None);
        assert_eq!(store.asked.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn secrets_without_their_key_count_as_never_stored() {
        let folder = tempfile::tempdir().unwrap();
        let store = TestStore::new(folder.path());
        secrets(folder.path(), &store).set("lena", "old").unwrap();
        // Lost, and cut off.
        for left in [None, Some(&[7; 31][..])] {
            std::fs::remove_file(&store.file).unwrap();
            if let Some(left) = left {
                std::fs::write(&store.file, left).unwrap();
            }
            let without = secrets(folder.path(), &store);
            assert_eq!(read(&without, "lena"), None);
            let file = std::fs::read(folder.path().join("secrets.sqlite")).unwrap();
            assert!(!file.windows(4).any(|part| part == b"lena"));
            without.set("lena", "new").unwrap();
            assert_eq!(
                read(&secrets(folder.path(), &store), "lena").unwrap(),
                "new"
            );
        }
    }

    #[test]
    fn a_copy_of_the_file_stays_closed_once_nothing_was_left_in_it() {
        let folder = tempfile::tempdir().unwrap();
        let store = TestStore::new(folder.path());
        let file = folder.path().join("secrets.sqlite");
        let before = secrets(folder.path(), &store);
        before.set("account:lena", "old").unwrap();
        before.set("account:tom", "old").unwrap();
        let first = store.stored().unwrap();
        let copy = std::fs::read(&file).unwrap();
        before.delete_prefix("account:tom").unwrap();
        assert_eq!(store.stored().unwrap(), first);

        // The system does not answer, so it is not done yet.
        store.is_closed.store(true, Ordering::SeqCst);
        before.delete_prefix("account:").unwrap_err();
        store.is_closed.store(false, Ordering::SeqCst);
        before.delete_prefix("account:").unwrap();
        assert_eq!(store.stored(), None);

        // The same process goes on, and the next start finds what it has stored.
        before.set("account:lena", "new").unwrap();
        drop(before);
        assert_ne!(store.stored().unwrap(), first);
        let after = secrets(folder.path(), &store);
        assert_eq!(read(&after, "account:lena").unwrap(), "new");
        drop(after);
        std::fs::write(&file, copy).unwrap();
        assert_eq!(read(&secrets(folder.path(), &store), "account:lena"), None);
    }

    #[test]
    fn a_damaged_file_costs_a_sign_in_and_not_the_app() {
        let folder = tempfile::tempdir().unwrap();
        let store = TestStore::new(folder.path());
        std::fs::write(folder.path().join("secrets.sqlite"), b"no database").unwrap();
        let secrets = secrets(folder.path(), &store);
        assert_eq!(read(&secrets, "lena"), None);
        secrets.set("lena", "new").unwrap();
        assert_eq!(read(&secrets, "lena").unwrap(), "new");
    }

    #[test]
    fn a_closed_store_is_a_failure_and_costs_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let store = TestStore::new(folder.path());
        store.is_closed.store(true, Ordering::SeqCst);
        assert!(store.key().is_err());
        store.is_closed.store(false, Ordering::SeqCst);
        secrets(folder.path(), &store).set("lena", "kept").unwrap();
        store.is_closed.store(true, Ordering::SeqCst);
        assert!(store.key().is_err());
        store.is_closed.store(false, Ordering::SeqCst);
        assert_eq!(
            read(&secrets(folder.path(), &store), "lena").unwrap(),
            "kept"
        );
    }

    /// CI runs it with a GNOME Keyring of its own.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "asks the real Secret Service"]
    fn the_secret_service_keeps_the_key() {
        use keyring_core::api::CredentialStoreApi;
        use std::collections::HashMap;
        use zbus_secret_service_keyring_store::Store;

        const ID: &str = "com.bittery.desktop.test";
        let entry = || linux::entry(ID);
        let _ = entry().delete_credential();
        let first = DeviceKey::load(entry()).unwrap();

        // Look up the key with the exact attributes written by keyring 3.
        let target = HashMap::from([("target", "default")]);
        let previous = Store::new()
            .unwrap()
            .build(ID, "bittery_key", Some(&target))
            .unwrap();
        assert_eq!(previous.get_secret().unwrap().len(), 32);

        let second = DeviceKey::load(entry()).unwrap();
        let sealed = first.seal(Zeroizing::new(b"secret".to_vec())).unwrap();
        assert_eq!(**second.unseal(sealed).unwrap().unwrap(), *b"secret");
        second.retire().unwrap();
        let gone = entry().get_secret().unwrap_err();
        assert!(matches!(gone, keyring::Error::NoEntry));

        // An upgrade must reuse the existing key or the stored sessions will be lost.
        previous.set_secret(&[0xff; 32]).unwrap();
        let upgraded = DeviceKey::load(entry()).unwrap();
        assert!(!upgraded.is_new);
        upgraded.retire().unwrap();
    }
}
