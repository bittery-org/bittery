//! What the hardware of the Device protects. The app has the keys and Rust has what they seal.

use crate::DeviceSecrets;
use async_trait::async_trait;
use bittery_client_core::{
    AccountId, BiometricHardware, BiometricKind, BiometricPort, BiometricPromptResult,
    RequestCancellation, RuntimeError, RuntimeErrorCode, SecretString,
};
use rusqlite::{Connection, OptionalExtension};
use std::{
    path::Path,
    sync::{Arc, Mutex},
};
use zeroize::Zeroizing;

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Error)]
pub enum KeyError {
    /// The person closed the prompt, or nobody waits for it any more.
    Cancelled,
    /// It did not work this time.
    Failed,
    /// Too many tries. The system refuses for a while.
    LockedOut,
    /// The key is gone for good, for example because somebody added a finger or a face.
    Invalidated,
    /// The Device cannot do it, or not at this moment.
    Unavailable,
}

impl std::fmt::Display for KeyError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl std::error::Error for KeyError {}

impl From<uniffi::UnexpectedUniFFICallbackError> for KeyError {
    fn from(_: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Failed
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum BiometricStatus {
    Ready,
    NotEnrolled,
    Unavailable,
}

/// The keys of this Device: the Keystore of Android, the Keychain and the Secure Enclave of Apple. None of
/// them ever leaves its place, and none is in a backup or moves to another Device.
///
/// There are two kinds. One key for the Device seals whatever the Runtime keeps secret; it works while the
/// Device is unlocked. And one key pair for each Account belongs to biometrics: its public half seals
/// without asking anybody, and its private half opens only after a fingerprint or a face, every time.
/// Whoever adds one later invalidates it.
#[uniffi::export(with_foreign)]
#[async_trait]
pub trait DeviceKeys: Send + Sync {
    fn seal(&self, plain: Vec<u8>) -> Result<Vec<u8>, KeyError>;
    /// `Invalidated` says that nothing sealed before opens again. The person then signs in anew.
    fn unseal(&self, sealed: Vec<u8>) -> Result<Vec<u8>, KeyError>;

    fn biometric_status(&self) -> BiometricStatus;
    /// Never prompts. It makes the key pair of this Account if there is none. The secret has 32 bytes.
    fn seal_for_biometrics(&self, account_id: String, plain: Vec<u8>) -> Result<Vec<u8>, KeyError>;
    /// Prompts. When its caller gives up, the prompt has to go away.
    async fn unseal_with_biometrics(
        &self,
        account_id: String,
        sealed: Vec<u8>,
        prompt_message: String,
    ) -> Result<Vec<u8>, KeyError>;
    /// Deletes the key pair of this Account. It is no error if there is none.
    fn forget_biometrics(&self, account_id: String) -> Result<(), KeyError>;
}

fn unavailable() -> RuntimeError {
    RuntimeError {
        code: RuntimeErrorCode::StorageUnavailable,
        message: "The keys of this Device are unavailable".into(),
        team_page_problem: None,
    }
}

/// Everything secret in one file, each value sealed by the key of the Device.
pub(super) struct SealedSecrets {
    records: Mutex<Connection>,
    keys: Arc<dyn DeviceKeys>,
}

impl SealedSecrets {
    pub(super) fn open(path: &Path, keys: Arc<dyn DeviceKeys>) -> Result<Self, RuntimeError> {
        let records = Connection::open(path).map_err(|_| unavailable())?;
        records
            .execute_batch(
                "PRAGMA synchronous = FULL;
                PRAGMA secure_delete = ON;
                CREATE TABLE IF NOT EXISTS secrets (key TEXT PRIMARY KEY NOT NULL, sealed BLOB NOT NULL);",
            )
            .map_err(|_| unavailable())?;
        Ok(Self {
            records: Mutex::new(records),
            keys,
        })
    }

    fn records(&self) -> Result<std::sync::MutexGuard<'_, Connection>, RuntimeError> {
        self.records.lock().map_err(|_| unavailable())
    }
}

/// The name goes with the value, so nobody can put one secret in the place of another.
fn named(key: &str, value: &str) -> Zeroizing<Vec<u8>> {
    let mut named = Zeroizing::new(Vec::with_capacity(key.len() + 1 + value.len()));
    named.extend_from_slice(key.as_bytes());
    named.push(0);
    named.extend_from_slice(value.as_bytes());
    named
}

impl DeviceSecrets for SealedSecrets {
    fn get(&self, key: &str) -> Result<Option<SecretString>, RuntimeError> {
        let sealed = self
            .records()?
            .query_row("SELECT sealed FROM secrets WHERE key = ?1", [key], |row| {
                row.get::<_, Vec<u8>>(0)
            })
            .optional()
            .map_err(|_| unavailable())?;
        let Some(sealed) = sealed else {
            return Ok(None);
        };
        let opened = match self.keys.unseal(sealed) {
            Ok(opened) => Zeroizing::new(opened),
            // Nothing brings it back, so it counts as never stored.
            Err(KeyError::Invalidated) => return Ok(None),
            Err(_) => return Err(unavailable()),
        };
        let value = opened.strip_prefix(named(key, "").as_slice());
        let value = value.and_then(|value| std::str::from_utf8(value).ok());
        Ok(Some(value.ok_or_else(unavailable)?.into()))
    }

    fn set(&self, key: &str, value: &str) -> Result<(), RuntimeError> {
        let plain = std::mem::take(&mut *named(key, value));
        let sealed = self.keys.seal(plain).map_err(|_| unavailable())?;
        let written = self.records()?.execute(
            "INSERT INTO secrets (key, sealed) VALUES (?1, ?2)
            ON CONFLICT(key) DO UPDATE SET sealed = excluded.sealed",
            rusqlite::params![key, sealed],
        );
        written.map(|_| ()).map_err(|_| unavailable())
    }

    fn delete(&self, key: &str) -> Result<(), RuntimeError> {
        let deleted = self
            .records()?
            .execute("DELETE FROM secrets WHERE key = ?1", [key]);
        deleted.map(|_| ()).map_err(|_| unavailable())
    }

    fn delete_prefix(&self, prefix: &str) -> Result<(), RuntimeError> {
        // Compared as bytes, because a key may contain the wildcards of SQL.
        let deleted = self.records()?.execute(
            "DELETE FROM secrets WHERE
            substr(CAST(key AS BLOB), 1, length(CAST(?1 AS BLOB))) = CAST(?1 AS BLOB)",
            [prefix],
        );
        deleted.map(|_| ()).map_err(|_| unavailable())
    }
}

/// Lets Core use the key pairs. Whatever may take a while leaves the threads of the Runtime alone.
pub(super) struct BoundBiometrics(Arc<dyn DeviceKeys>);

impl BoundBiometrics {
    pub(super) fn new(keys: Arc<dyn DeviceKeys>) -> Self {
        Self(keys)
    }

    async fn ask<T: Send + 'static>(
        &self,
        question: impl FnOnce(&dyn DeviceKeys) -> T + Send + 'static,
    ) -> Result<T, RuntimeError> {
        let keys = self.0.clone();
        let asked = tokio::task::spawn_blocking(move || question(&*keys));
        asked.await.map_err(|_| unavailable())
    }
}

#[async_trait]
impl BiometricPort for BoundBiometrics {
    async fn hardware(&self) -> Result<BiometricHardware, RuntimeError> {
        let status = self.ask(|keys| keys.biometric_status()).await?;
        Ok(BiometricHardware {
            has_hardware: status != BiometricStatus::Unavailable,
            is_enrolled: status == BiometricStatus::Ready,
            // The app names its own hardware.
            kind: None::<BiometricKind>,
        })
    }

    async fn authenticate(&self, _: &str, _: RequestCancellation) -> BiometricPromptResult {
        // Everything here is bound to a key, so a mere yes opens nothing.
        BiometricPromptResult::Unavailable
    }

    async fn seal(
        &self,
        account_id: &AccountId,
        secret: &[u8],
    ) -> Result<Option<Vec<u8>>, RuntimeError> {
        let account_id = account_id.as_str().to_owned();
        let secret = Zeroizing::new(secret.to_vec());
        let sealed = self.ask(move |keys| keys.seal_for_biometrics(account_id, secret.to_vec()));
        sealed.await?.map(Some).map_err(|_| unavailable())
    }

    async fn open(
        &self,
        account_id: &AccountId,
        sealed: &[u8],
        prompt_message: &str,
        cancellation: RequestCancellation,
    ) -> Result<Zeroizing<Vec<u8>>, BiometricPromptResult> {
        let account_id = account_id.as_str().to_owned();
        let asked =
            self.0
                .unseal_with_biometrics(account_id, sealed.to_vec(), prompt_message.to_owned());
        let opened = tokio::select! {
            biased;
            () = cancellation.cancelled() => Err(KeyError::Cancelled),
            opened = asked => opened,
        };
        opened.map(Zeroizing::new).map_err(|error| match error {
            KeyError::Cancelled => BiometricPromptResult::Cancelled,
            KeyError::Failed => BiometricPromptResult::Failed,
            KeyError::LockedOut => BiometricPromptResult::LockedOut,
            KeyError::Invalidated => BiometricPromptResult::Invalidated,
            KeyError::Unavailable => BiometricPromptResult::Unavailable,
        })
    }

    async fn forget(&self, account_id: &AccountId) {
        let account_id = account_id.as_str().to_owned();
        // Without its sealed secret the key opens nothing, so a failure leaves nothing behind.
        let _ = self.ask(|keys| keys.forget_biometrics(account_id)).await;
    }
}
