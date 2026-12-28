//! Every tab of a browser runs its own Runtime over the same stored data. A tab may sleep and miss
//! what the others did, so it compares what it holds with what is stored. Nothing here relies on a
//! message having arrived.
//!
//! No tab can overwrite what another one stored: a change starts again when the Account changed in
//! between, and it is refused after a Lock. This module only makes a tab notice earlier.
use super::session::Ended;
use super::*;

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
        let (accounts, has_unknown_account) = self.compare_with_stored_accounts().await?;
        let mut restart_required = false;
        for Compared { held, stored } in accounts {
            let account_id = &held.account_id;
            // Nothing opens a deleted one any more, and the person may still read why.
            if self.is_leaving(account_id) || self.has_given_up_deleted(account_id) {
                continue;
            }
            let was_signed_out = match stored {
                Some(stored) => {
                    self.take_over(stored).await?.gone().await;
                    self.was_signed_out(&held).await?
                }
                // Somebody signed in again or removed the Account.
                None => true,
            };
            if was_signed_out {
                let ended = {
                    let mut access = self.access();
                    let ended = access.close(account_id, None);
                    access.account(account_id).draft = None;
                    self.publish_in(&mut access);
                    ended
                };
                ended.gone().await;
                // Every tab has a Session of its own, so the other one could not end this one.
                let _sign_in = self.sign_in_of(account_id).await?;
                self.forget_sign_in(account_id, &held.incarnation).await?;
                restart_required = true;
            }
        }
        // Somebody who works here keeps their page. The new Account appears after the next start.
        restart_required |= has_unknown_account && self.unlocked_accounts().is_empty();
        Ok(RuntimeResponse::DeviceRechecked { restart_required })
    }

    fn has_given_up_deleted(&self, account_id: &AccountId) -> bool {
        let access = self.access();
        access.accounts.get(account_id).is_some_and(|account| {
            account.state() == AccountAccessState::SignedOut
                && account.waiting_reason == Some(AccountWaitingReason::AccountDeleted)
        })
    }

    async fn was_signed_out(&self, held: &AccountState) -> Result<bool, RuntimeError> {
        let account_id = &held.account_id;
        let could_open = {
            let access = self.access();
            let account = access.accounts.get(account_id);
            account.is_some_and(|account| account.state() != AccountAccessState::SignedOut)
        };
        // The other tab may have been interrupted before it deleted what opens the Account.
        let is_marked = self.require_snapshot(account_id)?.is_signed_out;
        Ok(could_open
            && (is_marked
                || self
                    .restored_access_state(account_id, &held.incarnation)
                    .await?
                    == AccountAccessState::SignedOut))
    }

    /// Under the catalog lock, so that a Sign-in or a removal of this tab is never half done here.
    async fn compare_with_stored_accounts(&self) -> Result<(Vec<Compared>, bool), RuntimeError> {
        let _catalog = self.catalog().await;
        self.ensure_open()?;
        let listed: HashMap<_, _> = self
            .platform_storage
            .load_device_catalog()
            .await?
            .map_or_else(Vec::new, |catalog| catalog.accounts)
            .into_iter()
            .filter(|account| !account.removal_pending)
            .filter_map(|account| Some((account.account_id, account.active_incarnation?)))
            .collect();
        let held = self.replica.snapshots();
        let has_unknown = listed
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
        Ok((accounts, has_unknown))
    }

    /// What is stored now for the sign-in that this tab holds.
    async fn stored_generation(
        &self,
        held: &AccountState,
    ) -> Result<Option<Arc<AccountState>>, RuntimeError> {
        let stored = self.replica.stored(&held.account_id).await?;
        Ok(stored.filter(|stored| stored.incarnation == held.incarnation))
    }

    /// One tab at a time sends and syncs, and it starts with what the one before it stored. So a
    /// change is sent once, although every tab knows it. The browser keeps the turn of a tab that
    /// sleeps, so nobody waits for it for long.
    pub(super) async fn take_turn(&self, account_id: &AccountId) -> Option<Turn> {
        let at_the_server = format!("server:{}", account_id.as_str());
        let turn = self.local_databases()?.turn(&at_the_server).await?;
        // The work itself reports storage that cannot be read.
        let _ = self.follow_other_tabs(account_id).await;
        Some(turn)
    }

    /// Shows what is stored now. The caller may be part of what ends with it.
    pub(super) async fn follow_other_tabs(
        &self,
        account_id: &AccountId,
    ) -> Result<Ended, RuntimeError> {
        let held = self.require_snapshot(account_id)?;
        match self.stored_generation(&held).await? {
            Some(stored) => self.take_over(stored).await,
            None => Ok(Ended::default()),
        }
    }

    async fn take_over(&self, stored: Arc<AccountState>) -> Result<Ended, RuntimeError> {
        if !self.replica.follow(&stored) {
            return Ok(Ended::default());
        }
        let account_id = &stored.account_id;
        // First, because another tab may have locked or hidden a Vault.
        let ended = self.follow_stored(account_id);
        self.publish_change();
        self.wake_workers();
        let metadata = self
            .platform_storage
            .load_account_metadata(account_id, &stored.incarnation)
            .await?;
        if let Some(metadata) = metadata {
            self.access().account(account_id).describe(&metadata);
            self.publish_change();
        }
        Ok(ended)
    }

    /// Only a browser runs several Runtimes over the same stored data.
    pub(super) fn shares_stored_data(&self) -> bool {
        self.auth_client_config
            .as_ref()
            .is_some_and(|config| matches!(config.platform, crate::ClientPlatform::Web))
    }
}
