//! Every tab of a browser runs its own Runtime over the same stored data. A tab may sleep and miss
//! what the others did, so it compares what it holds with what is stored. Nothing here relies on a
//! message having arrived.
//!
//! No tab can overwrite what another one stored: a change starts again when the Account changed in
//! between, and it is refused after a Lock. This module only makes a tab notice earlier.
use super::reseal::take_newly_wrapped_keys;
use super::vault_key::VaultKeyMaterial;
use super::*;
use crate::account_keys::{is_owner_vault_key, open_owner_vault_key};
use crate::authentication_installation::KeysOnServer;
use subtle::ConstantTimeEq;

/// One Account as this Runtime holds it, and as it is stored now. `None` when that is another one.
struct Compared {
    held: Arc<AccountState>,
    stored: Option<Arc<AccountState>>,
}

impl Runtime {
    /// The clock decides first, because it needs no other tab to be right.
    pub(super) async fn recheck_device(&self) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_open()?;
        self.evaluate_inactivity().await?;
        // Another tab may have changed the timeout this one is waiting for.
        self.inactivity.wake.notify_waiters();
        let (accounts, unknown_account) = self.compare_with_stored_accounts().await?;
        let mut gone = Vec::new();
        let mut behind = false;
        for Compared { held, stored } in accounts {
            let account_id = &held.account_id;
            if self.account_teardown_is_pending(account_id) {
                continue;
            }
            let Some(stored) = stored else {
                // The keys go now. There may be nothing left to store the lock in.
                let _ = self.retire_account_generation(&held).await;
                gone.push(held);
                continue;
            };
            // Not the number in `held`: this tab may have raised it since.
            if stored.lock_epoch > self.known_lock_number(&held) && self.is_unlocked(account_id) {
                self.lock_like_another_tab(&held, stored.lock_epoch).await?;
            }
            if self.is_locked(account_id) {
                let access = self.restored_access_state(account_id, &held.incarnation);
                if access.await? == AccountAccessState::SignedOut {
                    gone.push(held);
                    continue;
                }
            }
            behind |= !self.show_what_another_tab_stored(stored).await?;
        }
        // Every tab stores its own Session, so the other tab could not delete this one.
        for held in &gone {
            self.platform_storage
                .remove_current_session(&held.account_id, &held.incarnation)
                .await?;
        }
        // Somebody who works here keeps their page. The new Account appears after the next start.
        let is_in_use = self
            .account_access
            .lock()
            .expect("Account access lock poisoned")
            .values()
            .any(|access| *access == AccountAccessState::Unlocked);
        Ok(RuntimeResponse::DeviceRechecked {
            restart_required: !gone.is_empty() || unknown_account && !is_in_use,
            behind,
        })
    }

    /// Under the catalog lock, so that a Sign-in or a removal of this tab is never half done here.
    async fn compare_with_stored_accounts(&self) -> Result<(Vec<Compared>, bool), RuntimeError> {
        let _catalog = self.catalog_transition.lock().await;
        self.ensure_open()?;
        let listed: HashMap<_, _> = self
            .platform_storage
            .load_device_catalog()
            .await?
            .map_or_else(Vec::new, |catalog| catalog.accounts.clone())
            .into_iter()
            .filter(|account| !account.removal_pending)
            .filter_map(|account| Some((account.account_id, account.active_incarnation?)))
            .collect();
        let held = self.replica.snapshots();
        let unknown = listed
            .keys()
            .any(|account| !held.iter().any(|held| &held.account_id == account));
        let mut accounts = Vec::with_capacity(held.len());
        for held in held {
            let stored = if listed.get(&held.account_id) == Some(&held.incarnation) {
                self.stored_generation(&held).await?
            } else {
                None
            };
            accounts.push(Compared { held, stored });
        }
        Ok((accounts, unknown))
    }

    /// What is stored now for the sign-in that this tab holds.
    async fn stored_generation(
        &self,
        held: &AccountState,
    ) -> Result<Option<Arc<AccountState>>, RuntimeError> {
        let stored = self.replica.stored(&held.account_id).await?;
        Ok(stored.filter(|stored| stored.incarnation == held.incarnation))
    }

    async fn lock_like_another_tab(
        &self,
        held: &AccountState,
        lock_epoch: u64,
    ) -> Result<(), RuntimeError> {
        // This lock is the stored one, so it must not count as another: that would lock a tab that
        // was unlocked again since.
        self.lock_epoch_pending
            .lock()
            .expect("pending lock epoch lock poisoned")
            .insert(held.account_id.clone(), lock_epoch);
        match self.retire_account_generation(held).await {
            // This tab locked at the same moment, so nobody else takes the number out again.
            Err(error) if error.code == RuntimeErrorCode::Cancelled => {
                let mut pending = self
                    .lock_epoch_pending
                    .lock()
                    .expect("pending lock epoch lock poisoned");
                if pending.get(&held.account_id) == Some(&lock_epoch) {
                    pending.remove(&held.account_id);
                }
                Ok(())
            }
            other => other.map(|_| ()),
        }
    }

    /// False while this tab is working on the same Account.
    async fn show_what_another_tab_stored(
        &self,
        stored: Arc<AccountState>,
    ) -> Result<bool, RuntimeError> {
        let execution = self.account_execution_lock(&stored.account_id)?;
        let Ok(_execution) = execution.try_lock() else {
            return Ok(false);
        };
        self.take_over(stored).await?;
        Ok(true)
    }

    /// One tab at a time sends and syncs, and it starts with what the one before it stored. So a
    /// change is sent once, although every tab knows it. The browser keeps the turn of a tab that
    /// sleeps, so nobody waits for it for long.
    pub(super) async fn take_turn(&self, account_id: &AccountId) -> Option<Turn> {
        let turn = self.local_databases()?.turn(account_id).await?;
        // The work itself reports storage that cannot be read.
        let _ = self.follow_other_tabs(account_id).await;
        Some(turn)
    }

    async fn follow_other_tabs(&self, account_id: &AccountId) -> Result<(), RuntimeError> {
        // Nothing of this tab may be stored in between, or the older state would replace it here.
        let execution = self.account_execution_lock(account_id)?;
        let _execution = execution.lock().await;
        let held = self.require_snapshot(account_id)?;
        match self.stored_generation(&held).await? {
            // After a lock of another tab the next change finds it and ends the access here.
            Some(stored) if stored.lock_epoch == held.lock_epoch => self.take_over(stored).await,
            _ => Ok(()),
        }
    }

    /// New credentials bring a new master unlock key, and the other tabs keep working with the one
    /// they opened with. The next lock number makes each of them lock before it stores anything.
    /// The Vault keys come in the same step, because a tab that opens later looks at them to see
    /// whether this has happened already.
    ///
    /// The caller holds Account execution and publishes the new key afterwards.
    pub(super) async fn lock_other_tabs_for_a_new_key(
        &self,
        held: Arc<AccountState>,
        material: &VaultKeyMaterial,
        keys_on_server: &KeysOnServer,
    ) -> Result<Arc<AccountState>, RuntimeError> {
        let master_unlock_key = &*material.master_unlock_key;
        if !self.shares_stored_data() {
            return Ok(held);
        }
        let live = self.copy_live_master_unlock_key(&held.account_id, &held.incarnation);
        let is_open = live.is_some();
        if live.is_some_and(|live| bool::from(live.ct_eq(master_unlock_key))) {
            return Ok(held);
        }
        // An open tab may have locked, or stored data under this key already, and this one may have
        // missed it.
        let stored = self
            .stored_generation(&held)
            .await?
            .ok_or_else(ended_in_another_tab)?;
        self.take_over(stored).await?;
        let raised = self
            .replica
            .update(&held.account_id, |state| {
                // That lock includes this open tab.
                if state.incarnation != held.incarnation
                    || (is_open && state.lock_epoch != held.lock_epoch)
                {
                    return Err(ended_in_another_tab());
                }
                if is_open || !knows_master_unlock_key(state, master_unlock_key) {
                    state.lock_epoch = state.lock_epoch.saturating_add(1);
                }
                take_newly_wrapped_keys(state, keys_on_server, material);
                // This tab may look at the stored number before it hears that it is stored.
                self.know_lock_number(state);
                Ok(())
            })
            .await;
        // The old one again if nothing was stored.
        let stored = self.require_snapshot(&held.account_id)?;
        self.know_lock_number(&stored);
        raised.map(|()| stored)
    }

    fn know_lock_number(&self, state: &AccountState) {
        self.account_lock_epochs
            .lock()
            .expect("Account lock epoch lock poisoned")
            .insert(state.account_id.clone(), state.lock_epoch);
    }

    /// The last number that this tab saw or raised.
    fn known_lock_number(&self, held: &AccountState) -> u64 {
        *self
            .account_lock_epochs
            .lock()
            .expect("Account lock epoch lock poisoned")
            .get(&held.account_id)
            .unwrap_or(&held.lock_epoch)
    }

    fn is_locked(&self, account_id: &AccountId) -> bool {
        self.account_access
            .lock()
            .expect("Account access lock poisoned")
            .get(account_id)
            == Some(&AccountAccessState::Locked)
    }

    /// Only a browser runs several Runtimes over the same stored data.
    pub(super) fn shares_stored_data(&self) -> bool {
        self.auth_client_config
            .as_ref()
            .is_some_and(|config| matches!(config.platform, crate::ClientPlatform::Web))
    }

    /// Shows a state that another tab stored. The caller holds Account execution.
    async fn take_over(&self, stored: Arc<AccountState>) -> Result<(), RuntimeError> {
        let account_id = stored.account_id.clone();
        let held = self.require_snapshot(&account_id)?;
        if held.incarnation != stored.incarnation || held.revision >= stored.revision {
            return Ok(());
        }
        let metadata = self
            .platform_storage
            .load_account_metadata(&account_id, &stored.incarnation)
            .await?;
        self.replica.cache(stored.clone());
        self.follow_a_lock_of_another_tab(&account_id, Some(&stored));
        {
            let _publication = self.publication.lock().expect("publication lock poisoned");
            if let Some(metadata) = &metadata {
                self.account_display_identities
                    .lock()
                    .expect("Account display identity lock poisoned")
                    .insert(account_id.clone(), account_presentation(metadata));
            }
            self.know_lock_number(&stored);
            let mut pending = self
                .lock_epoch_pending
                .lock()
                .expect("pending lock epoch lock poisoned");
            if pending
                .get(&account_id)
                .is_some_and(|epoch| *epoch <= stored.lock_epoch)
            {
                pending.remove(&account_id);
            }
            self.device_revision.fetch_add(1, Ordering::SeqCst);
        }
        self.decrypt_visible_items(&account_id)?;
        self.publish_all_unless_closed();
        self.wake_workers();
        Ok(())
    }
}

fn ended_in_another_tab() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationRequired,
        "Another tab ended the access to this Account",
    )
}

/// One key that opens is enough: until the next refresh the others may still be old.
fn knows_master_unlock_key(stored: &AccountState, master_unlock_key: &[u8; 32]) -> bool {
    let mut own = stored
        .vaults
        .values()
        .filter(|vault| is_owner_vault_key(&vault.encrypted_vault_key))
        .peekable();
    own.peek().is_none()
        || own.any(|vault| {
            open_owner_vault_key(
                &vault.encrypted_vault_key,
                &vault.id,
                &stored.user_id,
                master_unlock_key,
            )
            .is_ok()
        })
}
