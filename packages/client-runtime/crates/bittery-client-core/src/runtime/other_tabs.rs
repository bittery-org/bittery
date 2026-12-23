//! Every tab of a browser runs its own Runtime over the same stored data. A tab may sleep and miss
//! what the others did, so it compares what it holds with what is stored. Nothing here relies on a
//! message having arrived.
use super::*;
use crate::account_keys::{is_owner_vault_key, open_owner_vault_key};
use subtle::ConstantTimeEq;

/// One Account as this Runtime holds it, and as it is stored now. `None` when that is another one.
struct Compared {
    held: ReplicaSnapshot,
    stored: Option<ReplicaSnapshot>,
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
            let unlocked = self
                .account_access
                .lock()
                .expect("Account access lock poisoned")
                .get(account_id)
                == Some(&AccountAccessState::Unlocked);
            let Some(stored) = stored else {
                // The keys go now. There may be nothing left to store the lock in.
                let _ = self.retire_account_generation(&held).await;
                gone.push(held);
                continue;
            };
            if stored.lock_epoch > held.lock_epoch {
                if unlocked {
                    // This lock is the stored one, so it must not count as another: that would
                    // lock a tab that was unlocked again since.
                    self.lock_epoch_pending
                        .lock()
                        .expect("pending lock epoch lock poisoned")
                        .insert(account_id.clone(), stored.lock_epoch);
                    match self.retire_account_generation(&held).await {
                        // This tab locked at the same moment.
                        Err(error) if error.code == RuntimeErrorCode::Cancelled => {}
                        other => {
                            other?;
                        }
                    }
                }
                if self
                    .restored_access_state(account_id, &held.incarnation)
                    .await?
                    == AccountAccessState::SignedOut
                {
                    gone.push(held);
                    continue;
                }
            }
            behind |= !self.adopt_stored_changes(stored).await?;
        }
        // Every tab stores its own Session, so the other tab could not delete this one.
        for held in &gone {
            self.platform_storage
                .remove_current_session(&held.account_id, &held.incarnation)
                .await?;
        }
        // Somebody who works here keeps their page. The new Account appears after the next start.
        let restart_required = !gone.is_empty()
            || unknown_account
                && !self
                    .account_access
                    .lock()
                    .expect("Account access lock poisoned")
                    .values()
                    .any(|access| *access == AccountAccessState::Unlocked);
        Ok(RuntimeResponse::DeviceRechecked {
            restart_required,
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
                self.replica
                    .load_uncached(&held.account_id)
                    .await?
                    .filter(|stored| stored.incarnation == held.incarnation)
            } else {
                None
            };
            accounts.push(Compared { held, stored });
        }
        Ok((accounts, unknown))
    }

    /// Shows what another tab stored. False while this tab is working on the same Account.
    async fn adopt_stored_changes(&self, stored: ReplicaSnapshot) -> Result<bool, RuntimeError> {
        let execution = self.account_execution_lock(&stored.account_id)?;
        let Ok(_execution) = execution.try_lock() else {
            return Ok(false);
        };
        self.adopt_stored_changes_fenced(stored).await?;
        Ok(true)
    }

    /// One tab at a time sends and syncs, and it starts with what the one before it stored. So a
    /// change is sent once, although every tab knows it.
    ///
    /// Caller holds Account execution, and has it before it waits here. Otherwise a request could
    /// overtake the Sync that prepares the data for it, such as an import into a new Vault.
    pub(super) async fn take_turn_fenced(&self, account_id: &AccountId) -> Option<Turn> {
        let turn = self.local_databases()?.turn(account_id).await?;
        // The work itself reports storage that cannot be read.
        let _ = self.follow_other_tabs_fenced(account_id).await;
        Some(turn)
    }

    /// Takes over what another tab stored while this one worked on the same Account. True when
    /// there was something, so that work for the older data can start again at once.
    pub(super) async fn follow_other_tabs_fenced(
        &self,
        account_id: &AccountId,
    ) -> Result<bool, RuntimeError> {
        if !self.shares_stored_data() {
            return Ok(false);
        }
        let Some(stored) = self.replica.load_uncached(account_id).await? else {
            return Ok(false);
        };
        // A lock of another tab has to end the access of this one first.
        if self
            .replica
            .snapshot(account_id)
            .is_none_or(|held| held.lock_epoch != stored.lock_epoch)
        {
            return Ok(false);
        }
        self.adopt_stored_changes_fenced(stored).await
    }

    /// New credentials bring a new master unlock key, and the other tabs keep working with the one
    /// they opened with. The next lock number makes each of them lock before it stores anything.
    ///
    /// Caller holds Account execution and publishes the new key afterwards.
    pub(super) async fn lock_other_tabs_for_a_new_key(
        &self,
        snapshot: ReplicaSnapshot,
        master_unlock_key: &[u8; 32],
    ) -> Result<ReplicaSnapshot, RuntimeError> {
        if !self.shares_stored_data() {
            return Ok(snapshot);
        }
        let account_id = snapshot.account_id.clone();
        let stored = self
            .replica
            .load_uncached(&account_id)
            .await?
            .filter(|stored| stored.incarnation == snapshot.incarnation)
            .ok_or_else(ended_in_another_tab)?;
        match self.copy_live_master_unlock_key(&account_id, &snapshot.incarnation) {
            Some(live) if bool::from(live.ct_eq(master_unlock_key)) => return Ok(snapshot),
            // That lock includes this open tab.
            Some(_) if stored.lock_epoch != snapshot.lock_epoch => {
                return Err(ended_in_another_tab())
            }
            Some(_) => {}
            // An open tab stored data under this key already, and this one may have missed it.
            None if knows_master_unlock_key(&stored, master_unlock_key) => {
                self.adopt_stored_changes_fenced(stored).await?;
                return self.require_snapshot(&account_id);
            }
            None => {}
        }
        let stored = self
            .replica
            .advance_lock_epoch(
                &account_id,
                &stored.user_id,
                &stored.incarnation,
                stored.lock_epoch.saturating_add(1),
            )
            .await?;
        let _publication = self.publication.lock().expect("publication lock poisoned");
        self.account_lock_epochs
            .lock()
            .expect("Account lock epoch lock poisoned")
            .insert(account_id, stored.lock_epoch);
        self.replica.cache(stored.clone());
        Ok(stored)
    }

    /// Only a browser runs several Runtimes over the same stored data.
    pub(super) fn shares_stored_data(&self) -> bool {
        self.auth_client_config
            .as_ref()
            .is_some_and(|config| matches!(config.platform, crate::ClientPlatform::Web))
    }

    /// Caller holds Account execution.
    async fn adopt_stored_changes_fenced(
        &self,
        stored: ReplicaSnapshot,
    ) -> Result<bool, RuntimeError> {
        let account_id = stored.account_id.clone();
        if !self.replica.snapshot(&account_id).is_some_and(|held| {
            held.incarnation == stored.incarnation
                && held != stored
                && held.revision <= stored.revision
                && held.lock_epoch <= stored.lock_epoch
        }) {
            return Ok(false);
        }
        let metadata = self
            .platform_storage
            .load_account_metadata(&account_id, &stored.incarnation)
            .await?;
        if let Some(metadata) = &metadata {
            self.forget_hidden_vault_keys(metadata).await?;
        }
        {
            let _publication = self.publication.lock().expect("publication lock poisoned");
            if let Some(metadata) = &metadata {
                self.account_display_identities
                    .lock()
                    .expect("Account display identity lock poisoned")
                    .insert(account_id.clone(), account_presentation(metadata));
            }
            self.account_lock_epochs
                .lock()
                .expect("Account lock epoch lock poisoned")
                .insert(account_id.clone(), stored.lock_epoch);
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
            drop(pending);
            self.replica.cache(stored);
            self.device_revision.fetch_add(1, Ordering::SeqCst);
        }
        // Publishes for an unlocked Account.
        self.decrypt_visible_items(&account_id)?;
        self.publish_all_unless_closed();
        self.wake_dispatch();
        Ok(true)
    }

    /// Every tab stores its own Session, so the tab that hid a Vault could not clean this one.
    async fn forget_hidden_vault_keys(
        &self,
        metadata: &crate::platform_storage::AccountMetadataDocument,
    ) -> Result<(), RuntimeError> {
        let Some(policy) = metadata
            .verified_travel_mode
            .as_ref()
            .filter(|policy| policy.enabled)
        else {
            return Ok(());
        };
        let Some(session) = self
            .platform_storage
            .load_current_session(&metadata.account_id, &metadata.incarnation)
            .await?
        else {
            return Ok(());
        };
        let mut remaining = session.clone();
        remaining
            .vault_keys
            .retain(|key| !policy.hidden_vault_ids.contains(&key.vault_id));
        if remaining != session {
            self.replace_independent_session(&session, remaining)
                .await?;
        }
        Ok(())
    }
}

fn ended_in_another_tab() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationRequired,
        "Another tab ended the access to this Account",
    )
}

/// One key that opens is enough: a refresh stores the new ones next to the old ones.
fn knows_master_unlock_key(stored: &ReplicaSnapshot, master_unlock_key: &[u8; 32]) -> bool {
    let mut own = stored
        .bootstrap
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
