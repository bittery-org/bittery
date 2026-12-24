//! Local biometric release. Core decides access; the host supplies only hardware and OS prompts.
use super::changes::AccountScope;
use super::failure::{react, About, Reaction};
use super::session::ended_meanwhile;
use super::vault_key::VaultKeyMaterial;
use super::*;
use crate::{
    authentication_installation::{prepare_verified_travel_policy, unwrap_master_unlock_key},
    platform_storage::{CurrentSessionDocument, QuickUnlockDocument, VerifiedTravelModePolicy},
    ports::HostPort,
    BiometricFailure, BiometricHardware,
};
use async_trait::async_trait;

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
        let port = self.biometric.port.lock();
        let port = port.expect("biometric port lock poisoned").clone();
        match request {
            RuntimeRequest::SetMasterPasswordReentryPeriod { period_ms } => {
                let _catalog = self.catalog.lock().await;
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
        } else if has_hardware {
            let session = self.session(&account_id)?;
            let key = &session.keys.master_unlock_key;
            let sealed = seal_biometric_unlock(&account_id, &incarnation, key)?;
            storage.store_biometric_unlock(&sealed).await?;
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
    ) -> Result<(Arc<AccountState>, CurrentSessionDocument), BiometricFailure> {
        if !hardware.has_hardware {
            return Err(BiometricFailure::Unavailable);
        }
        if !hardware.is_enrolled {
            return Err(BiometricFailure::NotEnrolled);
        }
        self.until_lock(account_id).map_err(local_failure)?;
        let state = self.require_snapshot(account_id).map_err(local_failure)?;
        let storage = &self.platform_storage;
        let quick_unlock = storage
            .load_quick_unlock(account_id, &state.incarnation)
            .await
            .map_err(local_failure)?
            .ok_or(BiometricFailure::PasswordRequired)?;
        let is_enabled = self.biometric_enabled(account_id).await;
        if !is_enabled.map_err(local_failure)? {
            return Err(BiometricFailure::NotEnabled);
        }
        let session = storage
            .load_current_session(account_id, &state.incarnation)
            .await
            .map_err(local_failure)?
            .ok_or(BiometricFailure::PasswordRequired)?;
        let now_ms = self.clock.now_ms().map_err(local_failure)?;
        require_password_in_time(&quick_unlock, &session, period, now_ms)?;
        Ok((state, session))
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
            let material = self.biometric_material(&account_id, &hardware, period);
            let failure = match (material.await, locked) {
                (Ok(_), Ok(locked)) => {
                    targets.push(Target {
                        index: accounts.len(),
                        account_id: account_id.clone(),
                        locked,
                    });
                    None
                }
                (Err(failure), _) => Some(failure),
                (_, Err(error)) => Some(local_failure(error)),
            };
            accounts.push(crate::BiometricAccountUnlock {
                account_id,
                failure,
            });
        }
        if !targets.is_empty() {
            let prompted = self.prompt(&targets, message, port, &cancellation).await?;
            for target in targets {
                let released = match prompt_failure(prompted) {
                    Some(failure) => Err(failure),
                    None => self.release(&target, port, &cancellation).await,
                };
                let is_locked = target.locked.is_cancelled();
                accounts[target.index].failure = if is_locked {
                    Some(BiometricFailure::AccountChanged)
                } else {
                    released.err()
                };
            }
        }
        Ok(RuntimeResponse::BiometricUnlock { accounts })
    }

    async fn prompt(
        &self,
        targets: &[Target],
        message: &str,
        port: &dyn BiometricPort,
        cancellation: &RequestCancellation,
    ) -> Result<BiometricPromptResult, RuntimeError> {
        let everybody_locked = async {
            for target in targets {
                target.locked.cancelled().await;
            }
        };
        let prompt = Prompt(RequestCancellation::new());
        let asked = async {
            let _only_one = self.biometric.prompt.lock().await;
            port.authenticate(message, prompt.0.clone()).await
        };
        tokio::select! {
            biased;
            () = cancellation.cancelled() => Err(ended_meanwhile()),
            () = everybody_locked => Ok(BiometricPromptResult::Cancelled),
            result = asked => Ok(result),
        }
    }

    /// Opens one Account after the prompt. Everything is checked again, because the person may have
    /// taken their time.
    async fn release(
        &self,
        target: &Target,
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
        let (before, session) = self
            .biometric_material(account_id, &hardware, period)
            .await?;
        // With the Session that is here. This never makes or renews one.
        let policy = alive.run(cancellation, self.ask_for_travel_policy(&session));
        let policy = policy.await.map_err(local_failure)?;
        if policy.is_none() && before.travel_policy.is_none() {
            return Err(BiometricFailure::TravelUnverified);
        }

        let _storage = self.storage_of(account_id).await.map_err(local_failure)?;
        if let Some(policy) = policy {
            // Also when the release is refused below, because the next attempt may be offline.
            let scope = AccountScope::from(&before);
            let applied = alive.run(cancellation, self.apply_travel_policy(&scope, &policy));
            applied.await.map_err(local_failure)?;
        }
        let period = self.reentry_period().await.map_err(local_failure)?;
        let (state, session) = self
            .biometric_material(account_id, &hardware, period)
            .await?;
        if state.incarnation != before.incarnation || state.lock_epoch != before.lock_epoch {
            return Err(BiometricFailure::AccountChanged);
        }
        let sealed = self
            .platform_storage
            .load_biometric_unlock(account_id, &state.incarnation)
            .await
            .map_err(local_failure)?
            .ok_or(BiometricFailure::NotEnabled)?;
        let key = unwrap_master_unlock_key(&sealed.encrypted_master_unlock_key, &sealed.device_key)
            .map_err(local_failure)?;
        let keys = VaultKeyMaterial::new(key, session.encrypted_private_key.clone());
        self.open_session(alive.clone(), &state, keys)
            .map_err(local_failure)?;
        self.share_unlock().await;
        Ok(())
    }

    /// `None` when the Server does not answer. Then the last policy counts.
    async fn ask_for_travel_policy(
        &self,
        session: &CurrentSessionDocument,
    ) -> Result<Option<VerifiedTravelModePolicy>, RuntimeError> {
        let metadata = self
            .platform_storage
            .load_account_metadata(&session.account_id, &session.incarnation)
            .await?
            .ok_or_else(super::local_access::sign_in_required)?;
        let http = self.sessionless_http(
            &metadata.normalized_server_url,
            metadata.insecure_transport_confirmed,
        )?;
        let answer = http.get_travel_mode(&session.token, RequestCancellation::new());
        match answer.await {
            Ok(policy) => prepare_verified_travel_policy(&policy, self.clock.now_ms()?).map(Some),
            Err(failure) if react(&failure, About::Everything) == Reaction::Retry => Ok(None),
            Err(failure) => Err(failure.into()),
        }
    }
}

fn require_password_in_time(
    quick_unlock: &QuickUnlockDocument,
    session: &CurrentSessionDocument,
    period: i64,
    now_ms: u64,
) -> Result<(), BiometricFailure> {
    let entered = quick_unlock.last_master_password_entry_ms;
    let since_entry = now_ms.saturating_sub(entered.unwrap_or(quick_unlock.created_at_ms));
    let is_due = u64::try_from(period).is_ok_and(|period| since_entry >= period);
    let ends_at = session.server_expires_at_ms.unwrap_or(u64::MAX);
    if is_due || session.expires_at_ms.min(ends_at) <= now_ms {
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
    }
}
