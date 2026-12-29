//! The sensor of the computer, its question, and the keys that only an answer releases. Core decides who may
//! use them and how long that counts.
//!
//! Every Account has a key of its own. The system keeps its private half to itself, and what lies here opens
//! nothing without the prompt.

mod cancellation;
#[cfg(any(windows, test))]
mod hello;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod system;
#[cfg(target_os = "windows")]
#[path = "windows.rs"]
mod system;

use async_trait::async_trait;
use bittery_client_core::{
    AccountId, BiometricHardware, BiometricPort, BiometricPromptResult, RequestCancellation,
    RuntimeError, RuntimeErrorCode,
};
use bittery_client_native::DeviceSecrets;
use cancellation::PromptCancellation;
use std::sync::Arc;
use tokio::sync::Semaphore;
use zeroize::Zeroizing;

/// No such sensor here.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod system {
    use super::*;

    pub(super) fn hardware() -> BiometricHardware {
        unavailable_hardware()
    }

    #[derive(serde::Serialize, serde::Deserialize)]
    pub(super) struct Key;

    pub(super) fn make(_: &str, _: &PromptCancellation) -> Option<Key> {
        None
    }

    pub(super) fn seal(_: &Key, _: &str, _: &[u8]) -> Option<Vec<u8>> {
        None
    }

    pub(super) fn open(
        _: &Key,
        _: &str,
        _: &[u8],
        _: &str,
        _: &PromptCancellation,
    ) -> Result<Zeroizing<Vec<u8>>, BiometricPromptResult> {
        Err(BiometricPromptResult::Unavailable)
    }

    pub(super) fn forget(_: &str) {}
}

/// One question at a time. The system gets the wish to stop, and the next question waits until it has
/// answered this one, also when Core does not wait any more.
pub(super) struct NativeBiometricPort {
    prompt: Arc<Semaphore>,
    /// What the system needs to find the key of an Account again. It lies among the secrets so that nobody
    /// can put a key of their own in its place.
    keys: Arc<dyn DeviceSecrets>,
}

impl NativeBiometricPort {
    pub(super) fn new(keys: Arc<dyn DeviceSecrets>) -> Self {
        Self {
            prompt: Arc::new(Semaphore::new(1)),
            keys,
        }
    }

    /// On Windows this asks the person, because Windows Hello makes no key without them.
    async fn make(&self, account_id: &AccountId) -> Result<system::Key, RuntimeError> {
        let (keys, account_id) = (self.keys.clone(), account_id.clone());
        let made = run_prompt(
            self.prompt.clone(),
            RequestCancellation::new(),
            move |signal| {
                let key = system::make(account_id.as_str(), &signal);
                let key = key.ok_or(BiometricPromptResult::Unavailable)?;
                let text = serde_json::to_string(&key);
                text.ok()
                    .and_then(|text| keys.set(&place_of(&account_id), &text).ok())
                    .ok_or(BiometricPromptResult::Failed)?;
                Ok(key)
            },
        );
        made.await.map_err(|_| no_bound_key())
    }
}

/// Under the name of everything that Core wipes, so that no key is left after a Wipe.
fn place_of(account_id: &AccountId) -> String {
    let account_id = account_id.as_str();
    format!("bittery:runtime:platform-storage:biometric-key:{account_id}")
}

fn load(
    keys: &dyn DeviceSecrets,
    account_id: &AccountId,
) -> Result<Option<system::Key>, RuntimeError> {
    let stored = keys.get(&place_of(account_id))?;
    Ok(stored.and_then(|stored| serde_json::from_str(&stored).ok()))
}

/// A system that binds no key to its sensor gets no biometric unlock at all.
fn no_bound_key() -> RuntimeError {
    RuntimeError {
        code: RuntimeErrorCode::StorageUnavailable,
        message: "The system has no key for biometrics".into(),
        team_page_problem: None,
    }
}

#[async_trait]
impl BiometricPort for NativeBiometricPort {
    async fn hardware(&self) -> Result<BiometricHardware, RuntimeError> {
        let looked = tokio::task::spawn_blocking(system::hardware).await;
        Ok(looked.unwrap_or_else(|_| unavailable_hardware()))
    }

    async fn seal(&self, account_id: &AccountId, secret: &[u8]) -> Result<Vec<u8>, RuntimeError> {
        let (keys, known) = (self.keys.clone(), account_id.clone());
        let known = tokio::task::spawn_blocking(move || load(&*keys, &known)).await;
        let key = match known.map_err(|_| no_bound_key())?? {
            Some(key) => key,
            None => self.make(account_id).await?,
        };
        let (account_id, secret) = (account_id.clone(), Zeroizing::new(secret.to_vec()));
        let sealed =
            tokio::task::spawn_blocking(move || system::seal(&key, account_id.as_str(), &secret));
        sealed.await.ok().flatten().ok_or_else(no_bound_key)
    }

    async fn open(
        &self,
        account_id: &AccountId,
        sealed: &[u8],
        reason: &str,
        cancellation: RequestCancellation,
    ) -> Result<Zeroizing<Vec<u8>>, BiometricPromptResult> {
        let (keys, account_id) = (self.keys.clone(), account_id.clone());
        let (sealed, reason) = (sealed.to_vec(), reason.to_owned());
        run_prompt(self.prompt.clone(), cancellation, move |signal| {
            let key = load(&*keys, &account_id).map_err(|_| BiometricPromptResult::Unavailable)?;
            let key = key.ok_or(BiometricPromptResult::Invalidated)?;
            system::open(&key, account_id.as_str(), &sealed, &reason, &signal)
        })
        .await
    }

    async fn forget(&self, account_id: &AccountId) {
        let (keys, account_id) = (self.keys.clone(), account_id.clone());
        let forgotten = tokio::task::spawn_blocking(move || {
            system::forget(account_id.as_str());
            // Without its sealed secret the key opens nothing, so a failure leaves nothing behind.
            let _ = keys.delete(&place_of(&account_id));
        });
        let _ = forgotten.await;
    }
}

struct CancelOnDrop(PromptCancellation);
impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

async fn run_prompt<T: Send + 'static>(
    prompt: Arc<Semaphore>,
    cancellation: RequestCancellation,
    invoke: impl FnOnce(PromptCancellation) -> Result<T, BiometricPromptResult> + Send + 'static,
) -> Result<T, BiometricPromptResult> {
    let permit = tokio::select! {
        biased;
        _ = cancellation.cancelled() => return Err(BiometricPromptResult::Cancelled),
        permit = prompt.acquire_owned() => match permit {
            Ok(permit) => permit,
            Err(_) => return Err(BiometricPromptResult::Unavailable),
        },
    };
    let signal = PromptCancellation::default();
    let _cancel_on_drop = CancelOnDrop(signal.clone());
    let native_signal = signal.clone();
    let pending = cancellation.clone();
    let mut operation = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        if pending.is_cancelled() || native_signal.is_cancelled() {
            return Err(BiometricPromptResult::Cancelled);
        }
        let result = invoke(native_signal.clone());
        if pending.is_cancelled() || native_signal.is_cancelled() {
            Err(BiometricPromptResult::Cancelled)
        } else {
            result
        }
    });
    tokio::select! {
        biased;
        _ = cancellation.cancelled() => {
            signal.cancel();
            // Cancellation requests native termination; it does not itself prove termination.
            let _ = operation.await;
            Err(BiometricPromptResult::Cancelled)
        },
        result = &mut operation => result.unwrap_or(Err(BiometricPromptResult::Failed)),
    }
}

fn unavailable_hardware() -> BiometricHardware {
    BiometricHardware {
        has_hardware: false,
        is_enrolled: false,
        kind: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keychain::tests::TestStore;
    use bittery_client_core::{
        AuthClientConfig, ClientPlatform, RuntimeRequest, RuntimeResponse, TeardownStatus,
    };
    use bittery_client_native::{NativeHttpClient, SealedSecrets};

    fn secrets(folder: &std::path::Path) -> Arc<SealedSecrets> {
        let key = TestStore::new(folder).key().unwrap();
        Arc::new(key.open(folder).unwrap())
    }

    #[tokio::test]
    async fn without_its_key_a_secret_is_gone_and_nobody_is_asked() {
        let folder = tempfile::tempdir().unwrap();
        let port = NativeBiometricPort::new(secrets(folder.path()));
        let account_id = AccountId::from("lena");
        let opened = port.open(&account_id, b"sealed", "", RequestCancellation::new());
        assert_eq!(
            opened.await.unwrap_err(),
            BiometricPromptResult::Invalidated
        );
    }

    /// Windows would ask for the new key. This needs a Mac with a finger that is enrolled.
    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn every_secret_of_an_account_is_sealed_by_one_key_until_it_is_forgotten() {
        if system::tests::has_no_enclave() || !system::hardware().is_enrolled {
            return;
        }
        let folder = tempfile::tempdir().unwrap();
        let keys = secrets(folder.path());
        let port = NativeBiometricPort::new(keys.clone());
        let account_id = AccountId::from("lena");
        let key = || keys.get(&place_of(&account_id)).unwrap();

        let secret = [7; 32];
        let sealed = port.seal(&account_id, &secret).await.unwrap();
        assert!(!sealed.windows(secret.len()).any(|part| part == secret));
        let first = key().unwrap();
        assert_ne!(port.seal(&account_id, &secret).await.unwrap(), sealed);
        assert_eq!(*key().unwrap(), *first);

        port.forget(&account_id).await;
        assert!(key().is_none());
        port.seal(&account_id, &secret).await.unwrap();
        assert_ne!(*key().unwrap(), *first);
    }

    #[tokio::test]
    async fn a_wipe_leaves_no_key_and_the_same_process_goes_on() {
        let folder = tempfile::tempdir().unwrap();
        let store = TestStore::new(folder.path());
        let keys = secrets(folder.path());
        let config = AuthClientConfig::new("wipe".into(), ClientPlatform::Desktop, "test".into());
        let runtime = super::super::native::open_with_client(
            folder.path(),
            keys.clone(),
            config.unwrap(),
            NativeHttpClient::new().unwrap(),
        );
        let runtime = runtime.await.unwrap();
        // Of an Account that nobody knows any more.
        let place = place_of(&AccountId::from("lena"));
        keys.set(&place, "key").unwrap();
        let before = store.stored().unwrap();

        let wiped = runtime
            .core()
            .request(RuntimeRequest::Wipe, RequestCancellation::new());
        assert!(matches!(
            wiped.await.unwrap(),
            RuntimeResponse::Teardown {
                status: TeardownStatus::Complete,
                ..
            }
        ));
        assert!(keys.get(&place).unwrap().is_none());
        assert_eq!(store.stored(), None);

        keys.set("later", "secret").unwrap();
        assert_ne!(store.stored().unwrap(), before);
        assert_eq!(*keys.get("later").unwrap().unwrap(), *"secret");
        runtime.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn dropped_awaiter_cancels_native_prompt_and_keeps_permit_until_it_finishes() {
        let prompt = Arc::new(Semaphore::new(1));
        let (started_tx, started_rx) = tokio::sync::oneshot::channel();
        let (cancelled_tx, cancelled_rx) = tokio::sync::oneshot::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let active = tokio::spawn(run_prompt(
            prompt.clone(),
            RequestCancellation::new(),
            move |signal| {
                started_tx.send(()).unwrap();
                while !signal.is_cancelled() {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                cancelled_tx.send(()).unwrap();
                release_rx.recv().unwrap();
                Ok(())
            },
        ));
        tokio::time::timeout(std::time::Duration::from_secs(2), started_rx)
            .await
            .unwrap()
            .unwrap();
        active.abort();
        let _ = active.await;
        let cancelled = tokio::time::timeout(std::time::Duration::from_secs(2), cancelled_rx).await;
        let held = prompt.available_permits() == 0;
        release_tx.send(()).unwrap();
        cancelled.unwrap().unwrap();
        assert!(held);
        let permit = tokio::time::timeout(std::time::Duration::from_secs(2), prompt.acquire())
            .await
            .unwrap()
            .unwrap();
        drop(permit);
    }
    #[tokio::test]
    async fn explicit_cancellation_drains_callback_and_rejects_late_success() {
        let prompt = Arc::new(Semaphore::new(1));
        let cancellation = RequestCancellation::new();
        let (started_tx, started_rx) = tokio::sync::oneshot::channel();
        let (cancelled_tx, cancelled_rx) = tokio::sync::oneshot::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let task = tokio::spawn(run_prompt(
            prompt.clone(),
            cancellation.clone(),
            move |signal| {
                started_tx.send(()).unwrap();
                while !signal.is_cancelled() {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                cancelled_tx.send(()).unwrap();
                release_rx.recv().unwrap();
                Ok(())
            },
        ));
        started_rx.await.unwrap();
        cancellation.cancel();
        let cancelled = tokio::time::timeout(std::time::Duration::from_secs(2), cancelled_rx).await;
        let waiting = !task.is_finished() && prompt.available_permits() == 0;
        release_tx.send(()).unwrap();
        cancelled.unwrap().unwrap();
        assert!(waiting);
        assert_eq!(task.await.unwrap(), Err(BiometricPromptResult::Cancelled));
        let already_cancelled = RequestCancellation::new();
        already_cancelled.cancel();
        assert_eq!(
            run_prompt::<()>(prompt, already_cancelled, |_| panic!(
                "cancelled request opened native prompt"
            ))
            .await,
            Err(BiometricPromptResult::Cancelled)
        );
    }
}
