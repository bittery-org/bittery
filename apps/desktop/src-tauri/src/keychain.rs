//! OS Keychain access for secure storage of sensitive data
//!
//! All key-value pairs are stored as a single JSON blob under one keychain entry
//! (`bittery_vault`). This means only **one** OS keychain prompt is needed per
//! app session (or after a binary signature change), instead of one prompt per
//! individual key.
//!
//! The shared owner's in-memory cache avoids redundant keychain reads after the
//! first load. Writes are write-through: the cache and the keychain entry are
//! always updated together.
//!
//! Uses the `keyring` crate for platform-specific secure storage:
//! - macOS: Keychain
//! - Windows: Credential Manager
//! - Linux: kernel keyring (keyutils)

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use bittery_client_core::{RuntimeError, RuntimeErrorCode, SecretString};
use bittery_client_native::DeviceSecrets;
use keyring::Entry;
use serde::de::{MapAccess, Visitor};
use serde_json::value::RawValue;
use zeroize::Zeroizing;

/// Single keychain entry that holds all key-value pairs as JSON.
const VAULT_KEY: &str = "bittery_vault";

/// The existing entry and its write-through cache share one owner.
/// A missing cached map means that this owner has not loaded the entry yet.
pub(crate) struct KeychainVault {
    /// The identifier of the app, so that two builds never read each other's entry.
    service: String,
    entry: Mutex<Option<Entry>>,
    cache: Mutex<Option<HashMap<String, String>>>,
}

#[cfg(not(all(test, not(target_os = "linux"))))]
fn vault_entry(service: &str) -> keyring::Result<Entry> {
    Entry::new(service, VAULT_KEY)
}

/// Test builds off Linux never select the user's real credential store. On macOS an unmocked test
/// would open dialogs of the system.
#[cfg(all(test, not(target_os = "linux")))]
fn vault_entry(service: &str) -> keyring::Result<Entry> {
    keyring::mock::default_credential_builder()
        .build(None, service, VAULT_KEY)
        .map(Entry::new_with_credential)
}

/// Why the ignored actual-OS-keychain acceptances run only on Linux.
///
/// Linux resolves `keyring` to the kernel keyutils store: headless, per-session, no prompts.
/// Elsewhere the same entry is the user's real credential store (the macOS login Keychain can show
/// authorization dialogs), and test builds give the vault a mock (`vault_entry`),
/// so an "actual keychain" run there would either prompt or prove nothing.
#[cfg(test)]
pub(crate) const LINUX_ONLY_KEYCHAIN_ACCEPTANCE: &str =
    "Actual OS keychain acceptance runs only on Linux (headless kernel keyutils); elsewhere it \
     would use the user's real, prompting credential store or the test-build mock";

/// Refuses an actual-OS-keychain acceptance off Linux before it touches any store.
#[cfg(test)]
pub(crate) fn require_linux_os_keychain_acceptance() -> Result<(), String> {
    if cfg!(target_os = "linux") {
        Ok(())
    } else {
        Err(LINUX_ONLY_KEYCHAIN_ACCEPTANCE.into())
    }
}

struct ProtectedMap;

impl<'de> Visitor<'de> for ProtectedMap {
    type Value = Vec<(String, &'de RawValue)>;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("a protected map with unique string keys")
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut entries = Vec::new();
        let mut seen = HashSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if !seen.insert(key.clone()) {
                return Err(serde::de::Error::custom("duplicate protected map key"));
            }
            entries.push((key, map.next_value()?));
        }
        Ok(entries)
    }
}

fn decode_protected_map(raw: &str) -> Result<Vec<(String, &RawValue)>, String> {
    let mut decoder = serde_json::Deserializer::from_str(raw);
    let entries = serde::Deserializer::deserialize_map(&mut decoder, ProtectedMap)
        .map_err(|_| "Invalid protected credential map".to_owned())?;
    decoder
        .end()
        .map_err(|_| "Invalid protected credential map".to_owned())?;
    Ok(entries)
}

impl DeviceSecrets for KeychainVault {
    fn get(&self, key: &str) -> Result<Option<SecretString>, RuntimeError> {
        let value = self.get_value(key).map_err(|_| unavailable())?;
        Ok(value.map(SecretString::from))
    }

    fn set(&self, key: &str, value: &str) -> Result<(), RuntimeError> {
        self.set_value(key, value).map_err(|_| unavailable())
    }

    fn delete(&self, key: &str) -> Result<(), RuntimeError> {
        let deleted = self.delete_value(key);
        deleted.map(|_| ()).map_err(|_| unavailable())
    }

    fn delete_prefix(&self, prefix: &str) -> Result<(), RuntimeError> {
        KeychainVault::delete_prefix(self, prefix).map_err(|_| unavailable())
    }
}

fn unavailable() -> RuntimeError {
    RuntimeError {
        code: RuntimeErrorCode::StorageUnavailable,
        message: "The keychain is unavailable".into(),
        team_page_problem: None,
    }
}

impl KeychainVault {
    pub(crate) fn new(service: &str) -> Self {
        Self {
            service: service.into(),
            entry: Mutex::new(None),
            cache: Mutex::new(None),
        }
    }

    fn with_vault_entry<T>(
        &self,
        operation: impl FnOnce(&Entry) -> Result<T, keyring::Error>,
    ) -> Result<Result<T, keyring::Error>, String> {
        let mut stored_entry = self
            .entry
            .lock()
            .map_err(|e| format!("Vault keychain entry lock poisoned: {}", e))?;
        if stored_entry.is_none() {
            *stored_entry = Some(
                vault_entry(&self.service)
                    .map_err(|e| format!("Failed to create vault keychain entry: {}", e))?,
            );
        }
        Ok(operation(stored_entry.as_ref().unwrap()))
    }

    fn read_vault_entry(&self) -> Result<HashMap<String, String>, String> {
        match self.with_vault_entry(Entry::get_password)? {
            Ok(json) => serde_json::from_str(&json).map_err(|error| {
                eprintln!("[keychain] Failed to deserialize vault: {}", error);
                format!("Failed to deserialize vault from keychain: {}", error)
            }),
            Err(keyring::Error::NoEntry) => Ok(HashMap::new()),
            Err(error) => Err(format!("Failed to read vault from keychain: {}", error)),
        }
    }

    /// Load the vault from cache or keychain. Returns a clone of the current data.
    fn load_vault(&self) -> Result<HashMap<String, String>, String> {
        let mut cache = self
            .cache
            .lock()
            .map_err(|e| format!("Vault cache lock poisoned: {}", e))?;
        if let Some(ref data) = *cache {
            return Ok(data.clone());
        }
        let data = self.read_vault_entry()?;
        *cache = Some(data.clone());
        Ok(data)
    }

    /// Persist the vault HashMap to the single keychain entry.
    fn save_vault(&self, data: &HashMap<String, String>) -> Result<(), String> {
        let json =
            serde_json::to_string(data).map_err(|e| format!("Failed to serialize vault: {}", e))?;
        self.with_vault_entry(|entry| entry.set_password(&json))?
            .map_err(|e| format!("Failed to store vault in keychain: {}", e))?;
        Ok(())
    }

    /// Commit before publishing to cached reads, retaining the existing cache-to-entry lock order.
    fn mutate_vault(
        &self,
        mutate: impl FnOnce(&mut HashMap<String, String>) -> bool,
    ) -> Result<bool, String> {
        let mut cache = self
            .cache
            .lock()
            .map_err(|error| format!("Vault cache lock poisoned: {}", error))?;
        if cache.is_none() {
            *cache = Some(self.read_vault_entry()?);
        }
        let data = cache.as_mut().unwrap();
        let mut updated = data.clone();
        let changed = mutate(&mut updated);
        if changed {
            self.save_vault(&updated)?;
            *data = updated;
        }
        Ok(changed)
    }

    pub(crate) fn set_value(&self, key: &str, value: &str) -> Result<(), String> {
        self.mutate_vault(|data| {
            data.insert(key.to_owned(), value.to_owned());
            true
        })
        .map(|_| ())
    }

    pub(crate) fn get_value(&self, key: &str) -> Result<Option<String>, String> {
        Ok(self.load_vault()?.get(key).cloned())
    }

    pub(crate) fn delete_value(&self, key: &str) -> Result<bool, String> {
        self.mutate_vault(|data| data.remove(key).is_some())
    }

    /// Remove exactly one caller-supplied namespace in one durable keychain update.
    pub(crate) fn delete_prefix(&self, prefix: &str) -> Result<(), String> {
        if prefix.is_empty() {
            return Err("Keychain deletion prefix is empty".into());
        }
        let mut cache = self
            .cache
            .lock()
            .map_err(|_| "Vault cache lock poisoned".to_owned())?;
        let raw = match self.with_vault_entry(Entry::get_password)? {
            Ok(raw) => Zeroizing::new(raw),
            Err(keyring::Error::NoEntry) => {
                *cache = None;
                return Ok(());
            }
            Err(_) => {
                *cache = None;
                return Err("Failed to read physical vault from keychain".into());
            }
        };
        *cache = None;
        let entries = decode_protected_map(&raw)?;
        // DeviceSecret is a string-valued namespace. A foreign value kind is not permission to
        // normalize or partially rewrite the shared physical map.
        for (_, value) in &entries {
            drop(
                serde_json::from_str::<SecretString>(value.get())
                    .map_err(|_| "Invalid protected credential map".to_owned())?,
            );
        }
        if !entries.iter().any(|(key, _)| key.starts_with(prefix)) {
            return Ok(());
        }
        let mut rewritten = Zeroizing::new(String::with_capacity(raw.len()));
        rewritten.push('{');
        let mut first = true;
        for (key, value) in &entries {
            if key.starts_with(prefix) {
                continue;
            }
            if !first {
                rewritten.push(',');
            }
            first = false;
            rewritten.push_str(
                &serde_json::to_string(key)
                    .map_err(|_| "Failed to serialize protected credential key".to_owned())?,
            );
            rewritten.push(':');
            rewritten.push_str(value.get());
        }
        rewritten.push('}');
        self.with_vault_entry(|entry| entry.set_password(&rewritten))?
            .map_err(|_| "Failed to store physical vault in keychain".to_owned())?;
        let post = match self.with_vault_entry(Entry::get_password)? {
            Ok(post) => Zeroizing::new(post),
            Err(keyring::Error::NoEntry) if rewritten.as_str() == "{}" => return Ok(()),
            Err(keyring::Error::NoEntry) => {
                return Err("Protected namespace preservation was not durable".into());
            }
            Err(_) => return Err("Failed to verify physical vault deletion".into()),
        };
        let post_entries = decode_protected_map(&post)?;
        for (key, value) in &post_entries {
            drop(
                serde_json::from_str::<SecretString>(value.get())
                    .map_err(|_| "Invalid protected credential map".to_owned())?,
            );
            if key.starts_with(prefix) {
                return Err("Protected namespace deletion was not durable".into());
            }
        }
        if post.as_bytes() != rewritten.as_bytes() {
            return Err("Protected namespace preservation was not durable".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Once;

    static INSTALL_MOCK_KEYRING: Once = Once::new();

    /// An empty entry that only this test knows.
    fn vault() -> KeychainVault {
        INSTALL_MOCK_KEYRING.call_once(|| {
            keyring::set_default_credential_builder(keyring::mock::default_credential_builder());
        });
        KeychainVault::new("keychain-test")
    }

    fn reset_cache(vault: &KeychainVault) {
        *vault.cache.lock().unwrap() = None;
    }

    #[test]
    fn test_keychain_roundtrip() {
        let vault = vault();

        let test_key = "bittery_test_key";
        let test_value = "test_secret_value_12345";

        // Clean up any existing entry
        let _ = vault.delete_value(test_key);

        // Reset cache so we re-read from keychain
        reset_cache(&vault);

        // Test that key doesn't exist initially
        let result = vault.get_value(test_key).unwrap();
        assert!(result.is_none());

        // Store the value
        vault.set_value(test_key, test_value).unwrap();

        // Retrieve and verify
        let result = vault.get_value(test_key).unwrap();
        assert_eq!(result, Some(test_value.to_string()));

        // Delete the entry
        let deleted = vault.delete_value(test_key).unwrap();
        assert!(deleted);

        // Verify it's gone
        let result = vault.get_value(test_key).unwrap();
        assert!(result.is_none());

        // Delete again should return false
        let deleted = vault.delete_value(test_key).unwrap();
        assert!(!deleted);
    }

    #[test]
    fn test_multiple_keys_single_vault() {
        let vault = vault();

        let _ = vault.delete_value("key_a");
        let _ = vault.delete_value("key_b");
        reset_cache(&vault);

        vault.set_value("key_a", "value_a").unwrap();
        vault.set_value("key_b", "value_b").unwrap();

        assert_eq!(
            vault.get_value("key_a").unwrap(),
            Some("value_a".to_string())
        );
        assert_eq!(
            vault.get_value("key_b").unwrap(),
            Some("value_b".to_string())
        );

        // Deleting one key should not affect the other
        vault.delete_value("key_a").unwrap();
        assert!(vault.get_value("key_a").unwrap().is_none());
        assert_eq!(
            vault.get_value("key_b").unwrap(),
            Some("value_b".to_string())
        );

        // Cleanup
        let _ = vault.delete_value("key_b");
    }

    #[test]
    fn test_cache_survives_across_calls() {
        let vault = vault();

        let _ = vault.delete_value("cache_test");
        reset_cache(&vault);

        vault.set_value("cache_test", "cached_value").unwrap();

        // Multiple reads should all return from cache
        for _ in 0..5 {
            assert_eq!(
                vault.get_value("cache_test").unwrap(),
                Some("cached_value".to_string())
            );
        }

        // Cleanup
        let _ = vault.delete_value("cache_test");
    }

    #[test]
    fn corrupt_vault_is_reported_and_not_overwritten() {
        let vault = vault();
        let corrupt_payload = "{truncated";
        vault
            .with_vault_entry(|entry| entry.set_password(corrupt_payload))
            .unwrap()
            .unwrap();

        let error = vault.set_value("new_key", "new_value").unwrap_err();

        assert!(error.contains("deserialize"));
        assert_eq!(
            vault
                .with_vault_entry(Entry::get_password)
                .unwrap()
                .unwrap(),
            corrupt_payload
        );
    }

    #[test]
    fn failed_writes_leave_the_cached_and_durable_values_unchanged() {
        let vault = vault();
        vault.set_value("account", "original").unwrap();
        let fail_write = || {
            vault
                .with_vault_entry(|entry| {
                    entry
                        .get_credential()
                        .downcast_ref::<keyring::mock::MockCredential>()
                        .unwrap()
                        .set_error(keyring::Error::NoEntry);
                    Ok(())
                })
                .unwrap()
                .unwrap();
        };
        fail_write();
        assert!(vault.set_value("account", "replacement").is_err());
        assert_eq!(
            vault.get_value("account").unwrap().as_deref(),
            Some("original")
        );
        fail_write();
        assert!(vault.delete_value("account").is_err());
        assert_eq!(
            vault.get_value("account").unwrap().as_deref(),
            Some("original")
        );
        reset_cache(&vault);
        assert_eq!(
            vault.get_value("account").unwrap().as_deref(),
            Some("original")
        );
    }

    #[test]
    fn prefix_deletion_preserves_other_keys_and_reports_failed_persistence() {
        let vault = vault();
        vault.set_value("account:%_one", "first").unwrap();
        vault.set_value("account:%_two", "second").unwrap();
        vault.set_value("account:other", "other").unwrap();
        vault
            .with_vault_entry(|entry| {
                entry
                    .get_credential()
                    .downcast_ref::<keyring::mock::MockCredential>()
                    .unwrap()
                    .set_error(keyring::Error::Invalid(
                        "mock".to_owned(),
                        "prefix deletion failure".to_owned(),
                    ));
                Ok(())
            })
            .unwrap()
            .unwrap();
        assert!(vault.delete_prefix("account:%_").is_err());
        assert_eq!(
            vault.get_value("account:%_one").unwrap().as_deref(),
            Some("first")
        );
        vault.delete_prefix("account:%_").unwrap();
        reset_cache(&vault);
        assert_eq!(vault.get_value("account:%_one").unwrap(), None);
        assert_eq!(vault.get_value("account:%_two").unwrap(), None);
        assert_eq!(
            vault.get_value("account:other").unwrap().as_deref(),
            Some("other")
        );
        assert!(vault.delete_prefix("").is_err());
        vault.delete_prefix("missing").unwrap();
    }

    #[test]
    fn prefix_deletion_reads_physical_map_and_preserves_unrelated_raw_values() {
        let vault = vault();
        vault.set_value("runtime:cached", "stale").unwrap();
        let physical =
            r#"{"runtime:cached":"fresh","runtime:hidden":"delete","legacy":"untouched\u002draw"}"#;
        vault
            .with_vault_entry(|entry| entry.set_password(physical))
            .unwrap()
            .unwrap();

        vault.delete_prefix("runtime:").unwrap();

        let retained = vault
            .with_vault_entry(Entry::get_password)
            .unwrap()
            .unwrap();
        assert_eq!(retained, r#"{"legacy":"untouched\u002draw"}"#);
        assert_eq!(vault.get_value("runtime:cached").unwrap(), None);
        assert_eq!(vault.get_value("runtime:hidden").unwrap(), None);

        let malformed = r#"{"runtime:hidden":"delete","legacy":{"unknown":true}}"#;
        vault
            .with_vault_entry(|entry| entry.set_password(malformed))
            .unwrap()
            .unwrap();
        assert!(vault.delete_prefix("runtime:").is_err());
        assert_eq!(
            vault
                .with_vault_entry(Entry::get_password)
                .unwrap()
                .unwrap(),
            malformed
        );
    }
}
