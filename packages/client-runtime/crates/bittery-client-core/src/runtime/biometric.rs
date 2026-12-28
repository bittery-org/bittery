//! Local biometric release. Core decides access; the host supplies only hardware and OS prompts.
use super::changes::AccountScope;
use super::session::ended_meanwhile;
use super::vault_key::VaultKeyMaterial;
use super::*;
use crate::{
    authentication_installation::unwrap_master_unlock_key,
    platform_storage::{
        BiometricUnlockDocument, CurrentSessionDocument, QuickUnlockDocument, StoredDeviceKey,
    },
    ports::HostPort,
    BiometricFailure, BiometricHardware,
};
use async_trait::async_trait;
use std::future::Future;

/// How long biometrics work without the master password.
pub(super) const DEFAULT_REENTRY_MS: i64 = 30 * 24 * 60 * 60 * 1_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BiometricPromptResult {
    Authenticated,
    Cancelled,
    Failed,
    LockedOut,
    Unavailable,
    NotEnrolled,
    /// The key is gone for good, because somebody added a finger or a face.
    Invalidated,
}

#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
pub trait BiometricPort: HostPort {
    async fn hardware(&self) -> Result<BiometricHardware, RuntimeError>;
    async fn authenticate(
        &self,
        prompt_message: &str,
        cancellation: RequestCancellation,
    ) -> BiometricPromptResult;

    /// Seals a secret so that only the prompt of `open` releases it again. It asks nobody, because Core
    /// also calls it when the password was just typed or changed. A system that cannot bind a key to
    /// biometrics answers `None`. Core then keeps the secret beside its other ones and asks
    /// `authenticate`.
    async fn seal(
        &self,
        _account_id: &AccountId,
        _secret: &[u8],
    ) -> Result<Option<Vec<u8>>, RuntimeError> {
        Ok(None)
    }

    /// Prompts, and releases what `seal` got.
    async fn open(
        &self,
        _account_id: &AccountId,
        _sealed: &[u8],
        _prompt_message: &str,
        _cancellation: RequestCancellation,
    ) -> Result<Zeroizing<Vec<u8>>, BiometricPromptResult> {
        Err(BiometricPromptResult::Unavailable)
    }

    /// Gives up the key of an Account. The next `seal` makes a new one for whoever is enrolled then.
    async fn forget(&self, _account_id: &AccountId) {}
}

struct UnavailableBiometricPort;
#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
impl BiometricPort for UnavailableBiometricPort {
    async fn hardware(&self) -> Result<BiometricHardware, RuntimeError> {
        Ok(BiometricHardware {
            has_hardware: false,
            is_enrolled: false,
            kind: None,
        })
    }
    async fn authenticate(
        &self,
        _prompt_message: &str,
        _cancellation: RequestCancellation,
    ) -> BiometricPromptResult {
        BiometricPromptResult::Unavailable
    }
}

pub(super) struct BiometricState {
    port: Mutex<Arc<dyn BiometricPort>>,
    /// The person sees one prompt at a time.
    prompt: tokio::sync::Mutex<()>,
}

impl Default for BiometricState {
    fn default() -> Self {
        Self {
            port: Mutex::new(Arc::new(UnavailableBiometricPort)),
            prompt: tokio::sync::Mutex::default(),
        }
    }
}

/// An Account that waits for the prompt. A Lock meanwhile does not wait for the person.
struct Target {
    index: usize,
    account_id: AccountId,
    locked: RequestCancellation,
    /// The Device key, if the system sealed it.
    sealed: Option<Vec<u8>>,
}

/// What the prompt of a bound key released, and what it was sealed as.
struct Released {
    sealed: Vec<u8>,
    device_key: Zeroizing<Vec<u8>>,
}

/// Takes the prompt away when nobody waits for it any more.
struct Prompt(RequestCancellation);

impl Drop for Prompt {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

impl Runtime {
    /// Native composition installs one primitive OS adapter; no renderer can supply authorization.
    pub fn install_biometric_port(&self, port: Arc<dyn BiometricPort>) {
        let installed = self.biometric.port.lock();
        *installed.expect("biometric port lock poisoned") = port;
    }

    pub(super) fn biometric_port(&self) -> Arc<dyn BiometricPort> {
        let port = self.biometric.port.lock();
        port.expect("biometric port lock poisoned").clone()
    }

    /// Stores what biometrics release.
    pub(super) async fn keep_biometric_unlock(
        &self,
        document: &BiometricUnlockDocument,
    ) -> Result<(), RuntimeError> {
        let StoredDeviceKey::Plain(device_key) = document.device_key()? else {
            return Err(RuntimeError::invariant(
                "a new Device key is not sealed yet",
            ));
        };
        let account_id = &document.account_id;
        let storage = &self.platform_storage;
        match self.biometric_port().seal(account_id, device_key).await {
            Ok(None) => storage.store_biometric_unlock(document).await,
            Ok(Some(sealed)) => {
                let document = document.with_sealed_device_key(&sealed);
                storage.store_biometric_unlock(&document).await
            }
            // The password is enough without it, so this never stops a sign-in. It is simply off.
            Err(_) => {
                let incarnation = &document.incarnation;
                storage
                    .remove_biometric_unlock(account_id, incarnation)
                    .await
            }
        }
    }

    async fn reentry_period(&self) -> Result<i64, RuntimeError> {
        let settings = self.platform_storage.load_local_security().await?;
        Ok(settings.map_or(DEFAULT_REENTRY_MS, |settings| {
            settings.master_password_reentry_period_ms
        }))
    }

    pub(super) async fn request_biometric(
        &self,
        request: RuntimeRequest,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_open()?;
        let port = self.biometric_port();
        match request {
            RuntimeRequest::SetMasterPasswordReentryPeriod { period_ms } => {
                let _catalog = self.catalog().await;
                self.ensure_open()?;
                self.platform_storage
                    .store_local_security(period_ms)
                    .await?;
                Ok(RuntimeResponse::MasterPasswordReentryPeriod { period_ms })
            }
            RuntimeRequest::BiometricAvailability { account_ids } => {
                let hardware = port.hardware().await?;
                let period = self.reentry_period().await?;
                let mut accounts = Vec::new();
                for account_id in unique_accounts(account_ids) {
                    let enabled = self.biometric_enabled(&account_id).await.unwrap_or(false);
                    let material = self.biometric_material(&account_id, &hardware, period);
                    let failure = material.await.err();
                    accounts.push(crate::BiometricAccountAvailability {
                        account_id,
                        enabled,
                        failure,
                    });
                }
                Ok(RuntimeResponse::BiometricAvailability {
                    hardware,
                    accounts,
                    master_password_reentry_period_ms: period,
                })
            }
            RuntimeRequest::SetBiometricEnabled {
                account_id,
                enabled,
            } => {
                self.set_biometric_enabled(account_id, enabled, &*port)
                    .await
            }
            RuntimeRequest::BiometricUnlock {
                account_id,
                prompt_message,
            } => {
                self.unlock_biometrically(vec![account_id], &prompt_message, &*port, cancellation)
                    .await
            }
            RuntimeRequest::BiometricUnlockAccounts {
                account_ids,
                prompt_message,
            } => {
                let account_ids = unique_accounts(account_ids);
                self.unlock_biometrically(account_ids, &prompt_message, &*port, cancellation)
                    .await
            }
            _ => unreachable!("only biometric requests enter this module"),
        }
    }

    async fn set_biometric_enabled(
        &self,
        account_id: AccountId,
        enabled: bool,
        port: &dyn BiometricPort,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let has_hardware = !enabled || port.hardware().await?.has_hardware;
        let _storage = self.storage_of(&account_id).await?;
        let incarnation = self.require_snapshot(&account_id)?.incarnation.clone();
        let storage = &self.platform_storage;
        if !enabled {
            storage
                .remove_biometric_unlock(&account_id, &incarnation)
                .await?;
            port.forget(&account_id).await;
        } else if has_hardware {
            let session = self.session(&account_id)?;
            port.forget(&account_id).await;
            let key = &session.keys.master_unlock_key;
            let sealed = seal_biometric_unlock(&account_id, &incarnation, key)?;
            self.keep_biometric_unlock(&sealed).await?;
        }
        Ok(RuntimeResponse::BiometricEnabled {
            enabled: self.biometric_enabled(&account_id).await?,
            account_id,
        })
    }

    async fn biometric_enabled(&self, account_id: &AccountId) -> Result<bool, RuntimeError> {
        let Some(state) = self.replica.snapshot(account_id) else {
            return Ok(false);
        };
        let storage = &self.platform_storage;
        let sealed = storage.load_biometric_unlock(account_id, &state.incarnation);
        Ok(sealed.await?.is_some())
    }

    /// What biometrics release, if they may at this moment.
    async fn biometric_material(
        &self,
        account_id: &AccountId,
        hardware: &BiometricHardware,
        period: i64,
    ) -> Result<
        (
            Arc<AccountState>,
            CurrentSessionDocument,
            BiometricUnlockDocument,
        ),
        BiometricFailure,
    > {
        if !hardware.has_hardware {
            return Err(BiometricFailure::Unavailable);
        }
        if !hardware.is_enrolled {
            return Err(BiometricFailure::NotEnrolled);
        }
        self.until_lock(account_id).map_err(local_failure)?;
        let state = self.require_snapshot(account_id).map_err(local_failure)?;
        if state.is_signed_out {
            return Err(BiometricFailure::PasswordRequired);
        }
        let storage = &self.platform_storage;
        let quick_unlock = storage
            .load_quick_unlock(account_id, &state.incarnation)
            .await
            .map_err(local_failure)?
            .ok_or(BiometricFailure::PasswordRequired)?;
        let document = storage
            .load_biometric_unlock(account_id, &state.incarnation)
            .await
            .map_err(local_failure)?
            .ok_or(BiometricFailure::NotEnabled)?;
        let session = storage
            .load_current_session(account_id, &state.incarnation)
            .await
            .map_err(local_failure)?
            .ok_or(BiometricFailure::PasswordRequired)?;
        let now_ms = self.time_that_counts().await.map_err(local_failure)?;
        let now_ms = now_ms.ok_or(BiometricFailure::PasswordRequired)?;
        require_password_in_time(&quick_unlock, &session, period, now_ms)?;
        Ok((state, session, document))
    }

    async fn unlock_biometrically(
        &self,
        account_ids: Vec<AccountId>,
        message: &str,
        port: &dyn BiometricPort,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        // First of all, so that a Lock counts from the start.
        let begun = account_ids.into_iter().map(|account_id| {
            let alive = self.until_lock(&account_id);
            (account_id, alive.map(|alive| alive.cancellation()))
        });
        let begun: Vec<_> = begun.collect();
        let hardware = port.hardware().await?;
        let period = self.reentry_period().await?;
        let mut accounts = Vec::new();
        let mut targets = Vec::new();
        for (account_id, locked) in begun {
            self.until_locks_are_stored(&account_id).await;
            let material = self.biometric_material(&account_id, &hardware, period);
            let failure = match (material.await, locked) {
                (Ok((_, _, document)), Ok(locked)) => match document.device_key() {
                    Ok(device_key) => {
                        targets.push(Target {
                            index: accounts.len(),
                            account_id: account_id.clone(),
                            locked,
                            sealed: match device_key {
                                StoredDeviceKey::Plain(_) => None,
                                StoredDeviceKey::Sealed(sealed) => Some(sealed),
                            },
                        });
                        None
                    }
                    Err(error) => Some(local_failure(error)),
                },
                (Err(failure), _) => Some(failure),
                (_, Err(error)) => Some(local_failure(error)),
            };
            accounts.push(crate::BiometricAccountUnlock {
                account_id,
                failure,
            });
        }
        // One prompt is enough for every key that the system does not bind to it.
        let (bound, plain): (Vec<_>, Vec<_>) = targets
            .into_iter()
            .partition(|target| target.sealed.is_some());
        if !plain.is_empty() {
            let prompted = self.prompt(&plain, &cancellation, |prompt| {
                port.authenticate(message, prompt)
            });
            let prompted = prompted.await?.unwrap_or(BiometricPromptResult::Cancelled);
            for target in &plain {
                let released = match prompt_failure(prompted) {
                    Some(failure) => Err(failure),
                    None => self.release(target, None, port, &cancellation).await,
                };
                accounts[target.index].failure = unless_locked(target, released);
            }
        }
        for target in &bound {
            let account_id = &target.account_id;
            let sealed = target.sealed.clone().expect("it is bound");
            let opened = self.prompt(std::slice::from_ref(target), &cancellation, |prompt| {
                port.open(account_id, &sealed, message, prompt)
            });
            let opened = opened.await?;
            let released = match opened.unwrap_or(Err(BiometricPromptResult::Cancelled)) {
                Ok(device_key) => {
                    let released = Released { sealed, device_key };
                    self.release(target, Some(released), port, &cancellation)
                        .await
                }
                Err(BiometricPromptResult::Invalidated) => {
                    self.give_up_key(account_id, port).await;
                    Err(BiometricFailure::EnrollmentChanged)
                }
                Err(result) => Err(prompt_failure(result).unwrap_or(BiometricFailure::Failed)),
            };
            accounts[target.index].failure = unless_locked(target, released);
        }
        #[cfg(feature = "mobile")]
        {
            let opened = accounts.iter().filter(|it| it.failure.is_none());
            self.note_person(&opened.map(|it| it.account_id.clone()).collect::<Vec<_>>());
        }
        Ok(RuntimeResponse::BiometricUnlock { accounts })
    }

    /// The person is there now. For something in an Account that is open already, so the key that it
    /// releases is not needed.
    pub(super) async fn prove_with_biometrics(
        &self,
        account_id: &AccountId,
        message: &str,
    ) -> Result<(), RuntimeError> {
        let refused = |failure: BiometricFailure| match failure {
            BiometricFailure::Cancelled => ended_meanwhile(),
            _ => RuntimeError::new(
                RuntimeErrorCode::AccessDenied,
                "biometrics do not prove the person",
            ),
        };
        let port = self.biometric_port();
        let hardware = port.hardware().await?;
        let period = self.reentry_period().await?;
        let material = self.biometric_material(account_id, &hardware, period);
        let (_, _, document) = material.await.map_err(refused)?;
        let prompt = Prompt(RequestCancellation::new());
        let _only_one = self.biometric.prompt.lock().await;
        let result = match document.device_key()? {
            StoredDeviceKey::Plain(_) => port.authenticate(message, prompt.0.clone()).await,
            StoredDeviceKey::Sealed(sealed) => {
                let opened = port.open(account_id, &sealed, message, prompt.0.clone());
                match opened.await {
                    Ok(_) => BiometricPromptResult::Authenticated,
                    Err(result) => result,
                }
            }
        };
        prompt_failure(result).map_or(Ok(()), |failure| Err(refused(failure)))
    }

    /// The copy opens with nothing any more, so biometric unlock is off.
    async fn give_up_key(&self, account_id: &AccountId, port: &dyn BiometricPort) {
        let Ok(_storage) = self.storage_of(account_id).await else {
            return;
        };
        if let Ok(state) = self.require_snapshot(account_id) {
            let storage = &self.platform_storage;
            let removed = storage.remove_biometric_unlock(account_id, &state.incarnation);
            // Whatever is left of it asks again next time and ends here again.
            let _ = removed.await;
        }
        port.forget(account_id).await;
    }

    /// Answers `None` when everybody it was for has locked meanwhile.
    async fn prompt<T, Asked: Future<Output = T>>(
        &self,
        targets: &[Target],
        cancellation: &RequestCancellation,
        ask: impl FnOnce(RequestCancellation) -> Asked,
    ) -> Result<Option<T>, RuntimeError> {
        let everybody_locked = async {
            for target in targets {
                target.locked.cancelled().await;
            }
        };
        let prompt = Prompt(RequestCancellation::new());
        let asked = async {
            let _only_one = self.biometric.prompt.lock().await;
            ask(prompt.0.clone()).await
        };
        tokio::select! {
            biased;
            () = cancellation.cancelled() => Err(ended_meanwhile()),
            () = everybody_locked => Ok(None),
            result = asked => Ok(Some(result)),
        }
    }

    /// Opens one Account after the prompt. Everything is checked again, because the person may have
    /// taken their time.
    async fn release(
        &self,
        target: &Target,
        released: Option<Released>,
        port: &dyn BiometricPort,
        cancellation: &RequestCancellation,
    ) -> Result<(), BiometricFailure> {
        let account_id = &target.account_id;
        let alive = self.until_lock(account_id).map_err(local_failure)?;
        if target.locked.is_cancelled() {
            return Err(BiometricFailure::AccountChanged);
        }
        let hardware = port.hardware().await.map_err(local_failure)?;
        let period = self.reentry_period().await.map_err(local_failure)?;
        let (before, session, _) = self
            .biometric_material(account_id, &hardware, period)
            .await?;
        let scope = AccountScope::from(&before);
        let _storage = self
            .check_travel_policy(&alive, &scope, &session, cancellation)
            .await
            .map_err(|error| match error.code {
                RuntimeErrorCode::ConnectionRequired => BiometricFailure::TravelUnverified,
                _ => local_failure(error),
            })?;
        let period = self.reentry_period().await.map_err(local_failure)?;
        let (state, session, document) = self
            .biometric_material(account_id, &hardware, period)
            .await?;
        if !scope.covers(&state) {
            return Err(BiometricFailure::AccountChanged);
        }
        let device_key = match (document.device_key().map_err(local_failure)?, &released) {
            (StoredDeviceKey::Plain(key), None) => Zeroizing::new(*key),
            (StoredDeviceKey::Sealed(sealed), Some(released)) if sealed == released.sealed => {
                let key = <[u8; 32]>::try_from(released.device_key.as_slice());
                Zeroizing::new(key.map_err(|_| BiometricFailure::Failed)?)
            }
            // It was turned off and on again while the person was asked.
            _ => return Err(BiometricFailure::AccountChanged),
        };
        let key = unwrap_master_unlock_key(&document.encrypted_master_unlock_key, &device_key)
            .map_err(local_failure)?;
        let keys = VaultKeyMaterial::new(key, session.encrypted_private_key.clone());
        self.open_session(alive.clone(), &state, keys)
            .map_err(local_failure)?;
        self.share_unlock().await;
        Ok(())
    }
}

fn unless_locked(
    target: &Target,
    released: Result<(), BiometricFailure>,
) -> Option<BiometricFailure> {
    if target.locked.is_cancelled() {
        return Some(BiometricFailure::AccountChanged);
    }
    released.err()
}

fn require_password_in_time(
    quick_unlock: &QuickUnlockDocument,
    session: &CurrentSessionDocument,
    period: i64,
    now_ms: u64,
) -> Result<(), BiometricFailure> {
    let entered = quick_unlock.last_master_password_entry_ms;
    let entered = entered.unwrap_or(quick_unlock.created_at_ms);
    // Whatever was entered in the future was entered under another clock setting and proves nothing.
    let is_due = now_ms
        .checked_sub(entered)
        .is_none_or(|since_entry| u64::try_from(period).is_ok_and(|period| since_entry >= period));
    if is_due || session.is_over(now_ms) {
        return Err(BiometricFailure::PasswordRequired);
    }
    Ok(())
}

fn unique_accounts(accounts: Vec<AccountId>) -> Vec<AccountId> {
    let mut seen = std::collections::HashSet::new();
    accounts
        .into_iter()
        .filter(|account| seen.insert(account.clone()))
        .collect()
}
fn local_failure(error: RuntimeError) -> BiometricFailure {
    match error.code {
        RuntimeErrorCode::Cancelled => BiometricFailure::Cancelled,
        RuntimeErrorCode::AccountMissing | RuntimeErrorCode::RuntimeClosed => {
            BiometricFailure::AccountChanged
        }
        RuntimeErrorCode::AuthenticationRequired | RuntimeErrorCode::AccessDenied => {
            BiometricFailure::PasswordRequired
        }
        _ => BiometricFailure::StorageUnavailable,
    }
}
fn prompt_failure(result: BiometricPromptResult) -> Option<BiometricFailure> {
    match result {
        BiometricPromptResult::Authenticated => None,
        BiometricPromptResult::Cancelled => Some(BiometricFailure::Cancelled),
        BiometricPromptResult::Failed => Some(BiometricFailure::Failed),
        BiometricPromptResult::LockedOut => Some(BiometricFailure::LockedOut),
        BiometricPromptResult::Unavailable => Some(BiometricFailure::Unavailable),
        BiometricPromptResult::NotEnrolled => Some(BiometricFailure::NotEnrolled),
        BiometricPromptResult::Invalidated => Some(BiometricFailure::EnrollmentChanged),
    }
}
