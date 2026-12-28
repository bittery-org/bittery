//! Removing an Account from this Device, and wiping the whole Device.
use super::*;
impl Runtime {
    pub(super) async fn remove_account(
        &self,
        account_id: AccountId,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_open()?;
        if account_id.as_str().is_empty() {
            return Err(RuntimeError::invariant("Account teardown scope is invalid"));
        }
        self.teardown(TeardownScope::Account { account_id }).await
    }

    /// Ends everything about these Accounts and deletes it. Whatever could not be deleted is named,
    /// nothing starts for them meanwhile, and the same request goes on with it.
    ///
    /// A Device can be wiped even when the Runtime could not open.
    pub(super) async fn teardown(
        &self,
        scope: TeardownScope,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_not_closed()?;
        let ended = {
            let mut access = self.access();
            let ended = access.leave(&scope);
            self.publish_in(&mut access);
            ended
        };
        self.wake_workers();
        ended.gone().await;
        let failures = {
            let _catalog = self.catalog().await;
            self.withdraw_publication(&scope).await;
            // Whatever still changed the storage is done.
            let mut storage = Vec::new();
            for state in self.replica.snapshots() {
                if scope.covers(&state.account_id) {
                    let here = self.storage.lock(&state.account_id).await;
                    storage.push(self.in_every_tab(&state.account_id, here).await);
                }
            }
            self.ensure_not_closed()?;
            match &scope {
                TeardownScope::Account { account_id } => self.delete_account_here(account_id).await,
                TeardownScope::Device => self.delete_everything().await,
            }
        };
        let status = if failures.is_empty() {
            self.access().has_left(&scope);
            TeardownStatus::Complete
        } else {
            TeardownStatus::Incomplete
        };
        self.publish_change();
        Ok(RuntimeResponse::Teardown {
            scope,
            status,
            failures,
        })
    }

    /// Keys go first and the list of Accounts goes last, once everything else is gone. Until then a
    /// start still shows what is left, and the same removal can be repeated.
    async fn delete_account_here(&self, account_id: &AccountId) -> Vec<TeardownPhase> {
        let Ok(active) = self.note_removal(account_id).await else {
            return vec![TeardownPhase::PlatformStorage];
        };
        if let Some(active) = &active {
            if self.forget_sign_in(account_id, active).await.is_err() {
                return vec![TeardownPhase::PlatformStorage];
            }
        }
        let forgotten = self.forget_account(account_id).await;
        forgotten.err().into_iter().collect()
    }

    /// From here on the next start removes the Account, whatever happens to this one. Answers the sign-in
    /// that is still here. The caller holds the list of Accounts.
    pub(super) async fn note_removal(
        &self,
        account_id: &AccountId,
    ) -> Result<Option<crate::Incarnation>, RuntimeError> {
        let Some(catalog) = self.platform_storage.load_device_catalog().await? else {
            return Ok(None);
        };
        let mut accounts = catalog.accounts.clone();
        let mut listed = accounts.iter_mut();
        let Some(account) = listed.find(|account| account.account_id == *account_id) else {
            return Ok(None);
        };
        let Some(active) = account.active_incarnation.clone() else {
            return Ok(None);
        };
        account.removal_pending = true;
        let marked = catalog.with_accounts(accounts)?;
        self.platform_storage.store_device_catalog(&marked).await?;
        Ok(Some(active))
    }

    async fn delete_everything(&self) -> Vec<TeardownPhase> {
        for state in self.replica.snapshots() {
            // The Server hears of it. The secrets of every Account go in the next step.
            let _ = self
                .forget_sign_in(&state.account_id, &state.incarnation)
                .await;
        }
        if self.platform_storage.wipe_secrets().await.is_err() {
            return vec![TeardownPhase::PlatformStorage];
        }
        if self.replica.wipe_device().await.is_err() {
            return vec![TeardownPhase::Replica];
        }
        let wiped = self.platform_storage.wipe_runtime_namespace().await;
        wiped
            .err()
            .map(|_| TeardownPhase::PlatformStorage)
            .into_iter()
            .collect()
    }

    /// Deletes what makes an Account exist on this Device, its catalog entry last. Startup finishes
    /// this for an entry marked for removal, so it must stay repeatable.
    pub(super) async fn forget_account(&self, account_id: &AccountId) -> Result<(), TeardownPhase> {
        self.replica
            .delete_account(account_id)
            .await
            .map_err(|_| TeardownPhase::Replica)?;
        let detach = async {
            self.platform_storage
                .delete_account_namespace(account_id)
                .await?;
            let Some(catalog) = self.platform_storage.load_device_catalog().await? else {
                return Ok(());
            };
            let mut accounts = catalog.accounts.clone();
            accounts.retain(|account| &account.account_id != account_id);
            if accounts.len() == catalog.accounts.len() {
                return Ok(());
            }
            self.platform_storage
                .store_device_catalog(&catalog.with_accounts(accounts)?)
                .await
        };
        let detached: Result<(), RuntimeError> = detach.await;
        detached.map_err(|_| TeardownPhase::PlatformStorage)
    }
}
