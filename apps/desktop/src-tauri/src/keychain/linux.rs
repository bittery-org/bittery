//! Use the standalone Secret Service store with the same entries as keyring 3.

use keyring::{credential::CredentialApi, Entry, Error, Result};
use keyring_core::api::CredentialStoreApi;
use std::collections::HashMap;
use zbus_secret_service_keyring_store::Store;

pub(super) fn entry(identifier: &str) -> Entry {
    Entry::new_with_credential(Box::new(SecretService {
        identifier: identifier.to_owned(),
    }))
}

struct SecretService {
    identifier: String,
}

impl SecretService {
    // The service may have restarted by the time we need to delete the key.
    fn item(&self) -> Result<keyring_core::Entry> {
        // keyring 3 set this attribute even in the default collection.
        let attributes = HashMap::from([("target", "default")]);
        Store::new()
            .and_then(|store| store.build(&self.identifier, super::NAME, Some(&attributes)))
            .map_err(error)
    }
}

impl CredentialApi for SecretService {
    fn set_secret(&self, secret: &[u8]) -> Result<()> {
        self.item()?.set_secret(secret).map_err(error)
    }

    fn get_secret(&self) -> Result<Vec<u8>> {
        self.item()?.get_secret().map_err(error)
    }

    fn delete_credential(&self) -> Result<()> {
        self.item()?.delete_credential().map_err(error)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

// Only a missing entry lets DeviceKey replace the key.
fn error(error: keyring_core::Error) -> Error {
    match error {
        keyring_core::Error::NoEntry => Error::NoEntry,
        keyring_core::Error::NoStorageAccess(cause) => Error::NoStorageAccess(cause),
        other => Error::PlatformFailure(other.into()),
    }
}
