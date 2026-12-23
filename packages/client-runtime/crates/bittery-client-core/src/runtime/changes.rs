//! The one way in which the Runtime changes an Account: store it, then show it.
use super::vault_key::VaultKeyMaterial;
use super::*;
use crate::replica::{AccountState, OperationRecord};

/// The Account as a caller found it. A change is refused when it was locked or replaced since.
#[derive(Clone)]
pub(super) struct AccountScope {
    pub(super) account_id: AccountId,
    pub(super) incarnation: crate::Incarnation,
    pub(super) lock_epoch: u64,
}

impl From<&AccountState> for AccountScope {
    fn from(state: &AccountState) -> Self {
        Self {
            account_id: state.account_id.clone(),
            incarnation: state.incarnation.clone(),
            lock_epoch: state.lock_epoch,
        }
    }
}

impl From<&Arc<AccountState>> for AccountScope {
    fn from(state: &Arc<AccountState>) -> Self {
        Self::from(state.as_ref())
    }
}

impl AccountScope {
    pub(super) fn covers(&self, state: &AccountState) -> bool {
        state.incarnation == self.incarnation && state.lock_epoch == self.lock_epoch
    }

    fn require(&self, state: &AccountState) -> Result<(), RuntimeError> {
        if self.covers(state) {
            return Ok(());
        }
        Err(RuntimeError::new(
            RuntimeErrorCode::AuthenticationRequired,
            "the Account was locked or replaced meanwhile",
        ))
    }
}

/// Work the Device has taken responsibility for.
pub(super) struct AcceptedWork<T> {
    pub(super) operation_id: String,
    pub(super) replica_revision: u64,
    pub(super) value: T,
}

impl Runtime {
    /// Stores a change and shows it. The caller holds Account execution.
    pub(super) async fn change_account<T>(
        &self,
        scope: &AccountScope,
        change: impl FnMut(&mut AccountState) -> Result<T, RuntimeError>,
    ) -> Result<T, RuntimeError> {
        let before = self.replica.snapshot(&scope.account_id);
        let changed = self.store_change(scope, change).await;
        if before != self.replica.snapshot(&scope.account_id) {
            self.publish_all_unless_closed();
        }
        changed
    }

    /// Like `change_account`, for a caller that lets other work on this Account go on before it
    /// publishes. A slow observer then holds up nobody.
    pub(super) async fn store_change<T>(
        &self,
        scope: &AccountScope,
        mut change: impl FnMut(&mut AccountState) -> Result<T, RuntimeError>,
    ) -> Result<T, RuntimeError> {
        self.ensure_not_closed()?;
        let before = self.replica.snapshot(&scope.account_id);
        let changed = self
            .replica
            .update(&scope.account_id, |state| {
                scope.require(state)?;
                change(state)
            })
            .await;
        let after = self.replica.snapshot(&scope.account_id);
        self.follow_a_lock_of_another_tab(scope, after.as_deref());
        if before != after {
            self.decrypt_visible_items(&scope.account_id)?;
            self.device_revision.fetch_add(1, Ordering::SeqCst);
        }
        changed
    }

    /// A tab that missed the Lock of another one finds it in the stored lock number.
    fn follow_a_lock_of_another_tab(&self, scope: &AccountScope, stored: Option<&AccountState>) {
        let is_covered = stored.is_some_and(|stored| scope.covers(stored));
        let is_unlocked = self
            .account_access
            .lock()
            .expect("Account access lock poisoned")
            .get(&scope.account_id)
            == Some(&AccountAccessState::Unlocked);
        if is_covered || !is_unlocked {
            return;
        }
        let invalidated = {
            let _publication = self.publication.lock().expect("publication lock poisoned");
            self.clear_live_master_unlock_keys_for_account(&scope.account_id);
            self.unlocked_items
                .lock()
                .expect("unlocked projection lock poisoned")
                .remove(&scope.account_id);
            self.account_access
                .lock()
                .expect("Account access lock poisoned")
                .insert(scope.account_id.clone(), AccountAccessState::Locked);
            if let Some(stored) = stored {
                self.account_lock_epochs
                    .lock()
                    .expect("Account lock epoch lock poisoned")
                    .insert(scope.account_id.clone(), stored.lock_epoch);
            }
            self.device_revision.fetch_add(1, Ordering::SeqCst);
            self.invalidate_delivery(&scope.account_id)
        };
        self.foreground_attachments
            .end_running_work(&scope.account_id);
        finish_generation_fence(invalidated);
        self.publish_all_unless_closed();
    }

    /// Whether this Account may take new work right now, and the keys to seal it with.
    pub(super) fn require_accepting_account(
        &self,
        account_id: &AccountId,
    ) -> Result<(Arc<AccountState>, VaultKeyMaterial), RuntimeError> {
        self.ensure_open()?;
        let refused = |code, message| Err(RuntimeError::new(code, message));
        let state = self.require_snapshot(account_id)?;
        if state.failure.is_some() {
            return refused(
                RuntimeErrorCode::AccountFailed,
                "the selected Account module has failed",
            );
        }
        let is_locking = self.account_access_retirement_is_pending(account_id)
            || self
                .lock_epoch_pending
                .lock()
                .expect("pending lock epoch lock poisoned")
                .contains_key(account_id);
        let is_unlocked = self
            .account_access
            .lock()
            .expect("Account access lock poisoned")
            .get(account_id)
            == Some(&AccountAccessState::Unlocked);
        let material = self.copy_live_vault_key_material(account_id, &state.incarnation);
        match material.filter(|_| is_unlocked && !is_locking) {
            Some(material) => Ok((state, material)),
            None => refused(
                RuntimeErrorCode::AuthenticationRequired,
                "the selected Account is signed out or locked",
            ),
        }
    }

    /// Stores new work and tells the caller only afterwards. `prepare` seals it, and does so again
    /// when another tab changed the Account in between.
    pub(super) async fn accept_work<T>(
        &self,
        account_id: &AccountId,
        cancellation: &RequestCancellation,
        accepted: impl FnOnce(),
        mut prepare: impl FnMut(
            &AccountState,
            &VaultKeyMaterial,
            &str,
        ) -> Result<(OperationRecord, T), RuntimeError>,
    ) -> Result<AcceptedWork<T>, RuntimeError> {
        self.ensure_open()?;
        require_not_cancelled(cancellation, "caller cancelled before durable acceptance")?;
        let execution_lock = self.account_execution_lock(account_id)?;
        let execution_guard = execution_lock.lock().await;
        require_not_cancelled(cancellation, "caller cancelled before durable acceptance")?;
        let (state, material) = self.require_accepting_account(account_id)?;
        let now = super::create::rfc3339(self.clock.now_ms()?)?;
        let work = self
            .store_change(&AccountScope::from(&state), |state| {
                let (operation, value) = prepare(state, &material, &now)?;
                let operation_id = operation.operation_id.clone();
                state.accept(operation)?;
                Ok(AcceptedWork {
                    operation_id,
                    replica_revision: state.revision + 1,
                    value,
                })
            })
            .await;
        if work.is_ok() {
            accepted();
        }
        drop(execution_guard);
        self.publish_all_unless_closed();
        let work = work?;
        self.wake_dispatch();
        require_not_cancelled(cancellation, "caller cancelled after durable acceptance")?;
        Ok(work)
    }
}

pub(super) fn require_not_cancelled(
    cancellation: &RequestCancellation,
    message: &'static str,
) -> Result<(), RuntimeError> {
    if cancellation.is_cancelled() {
        return Err(RuntimeError::new(RuntimeErrorCode::Cancelled, message));
    }
    Ok(())
}
