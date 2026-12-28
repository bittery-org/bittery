//! The start: what is stored becomes the list of Accounts, all of them locked.
use super::session::AccountAccess;
use super::*;
use crate::Incarnation;

impl Runtime {
    pub async fn open(&self) -> Result<(), RuntimeError> {
        let _catalog = self.catalog().await;
        self.ensure_not_closed()?;
        if self.ready.load(Ordering::SeqCst) {
            return Ok(());
        }
        let opened = self.open_accounts().await;
        if opened.is_err() {
            self.replica.replace_cache(&[]);
        }
        opened
    }

    async fn open_accounts(&self) -> Result<(), RuntimeError> {
        self.open_local_databases().await?;
        let catalog = match self.finish_interrupted_removals().await? {
            Some(catalog) => Some(self.reconcile(catalog).await?),
            None => None,
        };
        let mut restored = Vec::new();
        for account in catalog.iter().flat_map(|catalog| &catalog.accounts) {
            let account_id = &account.account_id;
            let state = self.require_snapshot(account_id)?;
            let metadata = self
                .platform_storage
                .load_account_metadata(account_id, &state.incarnation)
                .await?
                .ok_or_else(crate::replica::unreadable_local_data)?;
            if state.user_id != metadata.user_id {
                return Err(crate::replica::unreadable_local_data());
            }
            let mut restored_as = AccountAccess::default();
            if state.is_signed_out {
                // Whatever is left opens nothing here, and the next start tries again.
                let _ = self.forget_sign_in(account_id, &state.incarnation).await;
            } else {
                restored_as.closed_as = self
                    .restored_access_state(account_id, &state.incarnation)
                    .await?;
            }
            restored_as.describe(&metadata);
            // An interrupted removal keeps its Account listed, but only to be removed again.
            restored_as.is_leaving = account.removal_pending;
            restored.push((state, restored_as));
        }
        let states: Vec<_> = restored.iter().map(|(state, _)| state.clone()).collect();
        self.replica.replace_cache(&states);
        let mut access = self.access();
        self.ensure_not_closed()?;
        for (state, restored_as) in restored {
            access
                .accounts
                .insert(state.account_id.clone(), restored_as);
        }
        access.touch();
        self.ready.store(true, Ordering::SeqCst);
        Ok(())
    }

    /// The Accounts of this Device. A sign-in that did not come to its end is finished or taken back
    /// first.
    pub(super) async fn installed_accounts(
        &self,
    ) -> Result<Option<DeviceCatalogDocument>, RuntimeError> {
        let catalog = self.platform_storage.load_device_catalog().await?;
        Ok(match catalog {
            Some(catalog)
                if catalog
                    .accounts
                    .iter()
                    .any(|account| account.pending_install.is_some()) =>
            {
                Some(self.reconcile(catalog).await?)
            }
            catalog => catalog,
        })
    }

    /// Reads every Account. The Replica decides which sign-in counts.
    async fn reconcile(
        &self,
        catalog: DeviceCatalogDocument,
    ) -> Result<DeviceCatalogDocument, RuntimeError> {
        let mut installed = Vec::new();
        let mut orphaned = Vec::new();
        for account in &catalog.accounts {
            self.ensure_not_closed()?;
            let state = self.load_installed_replica(account).await?;
            let (active, orphan) = reconcile_catalog_account(account, state.as_deref())?;
            orphaned.extend(orphan.map(|orphan| (account.account_id.clone(), orphan)));
            installed.extend(active.map(|active| DeviceCatalogAccount {
                active_incarnation: Some(active),
                pending_install: None,
                ..account.clone()
            }));
        }
        if installed == catalog.accounts {
            return Ok(catalog);
        }
        for (account_id, incarnation) in &orphaned {
            self.forget_incarnation(account_id, incarnation).await;
        }
        let reconciled = catalog.with_accounts(installed)?;
        self.platform_storage
            .store_device_catalog(&reconciled)
            .await?;
        Ok(reconciled)
    }

    /// One unreadable head must not stop the Account. The catalog and its metadata still say whose
    /// rows these are.
    async fn load_installed_replica(
        &self,
        account: &DeviceCatalogAccount,
    ) -> Result<Option<Arc<AccountState>>, RuntimeError> {
        let account_id = &account.account_id;
        let loaded = self.replica.load(account_id).await;
        let (Err(_), Some(active)) = (&loaded, &account.active_incarnation) else {
            return loaded;
        };
        let metadata = self
            .platform_storage
            .load_account_metadata(account_id, active)
            .await;
        let Ok(Some(metadata)) = metadata else {
            return loaded;
        };
        let known = Some((metadata.user_id.as_str(), active));
        self.replica.load_with_head(account_id, known).await
    }

    /// Goes on with every removal that has begun. An Account that still cannot be deleted stays listed,
    /// and the next start or the person repeats the removal.
    async fn finish_interrupted_removals(
        &self,
    ) -> Result<Option<DeviceCatalogDocument>, RuntimeError> {
        let Some(catalog) = self.platform_storage.load_device_catalog().await? else {
            return Ok(None);
        };
        for account in catalog
            .accounts
            .iter()
            .filter(|account| account.removal_pending)
        {
            self.ensure_not_closed()?;
            let account_id = &account.account_id;
            // The Replica goes first in the last stage, so without one only that stage is left.
            let is_whole = self.load_installed_replica(account).await?.is_some();
            if let Some(active) = account.active_incarnation.as_ref().filter(|_| is_whole) {
                if self.forget_sign_in(account_id, active).await.is_err() {
                    continue;
                }
            }
            if self.forget_account(account_id).await == Err(TeardownPhase::PlatformStorage) {
                return Err(RuntimeError::new(
                    RuntimeErrorCode::StorageUnavailable,
                    "An interrupted Account removal could not be finished",
                ));
            }
        }
        self.platform_storage.load_device_catalog().await
    }

    /// What an Account is after a start. As long as the Device has the Secret Key, the master password
    /// alone opens it. Material that cannot be used is an answer and no failure: then the person signs
    /// in again. Only a failure of the store is one.
    pub(super) async fn restored_access_state(
        &self,
        account_id: &AccountId,
        incarnation: &Incarnation,
    ) -> Result<AccountAccessState, RuntimeError> {
        // The loader classifies unusable persisted material as `AuthenticationRequired`, so that
        // code means "absent" here and every other code stays a real failure.
        match self
            .platform_storage
            .load_quick_unlock_for_authentication(account_id, incarnation)
            .await
        {
            Ok(Some(_)) => Ok(AccountAccessState::Locked),
            Ok(None) => Ok(AccountAccessState::SignedOut),
            Err(error) if error.code == RuntimeErrorCode::AuthenticationRequired => {
                Ok(AccountAccessState::SignedOut)
            }
            Err(error) => Err(error),
        }
    }
}

/// Which incarnation counts, and which one an interrupted installation left behind.
fn reconcile_catalog_account(
    account: &DeviceCatalogAccount,
    snapshot: Option<&AccountState>,
) -> Result<(Option<Incarnation>, Option<Incarnation>), RuntimeError> {
    if snapshot.is_none() && account.active_incarnation.is_some() {
        return Err(crate::replica::unreadable_local_data());
    }
    let Some(pending) = &account.pending_install else {
        let active = account
            .active_incarnation
            .clone()
            .ok_or_else(|| RuntimeError::invariant("catalog Account has no active incarnation"))?;
        if snapshot.is_none_or(|snapshot| snapshot.incarnation != active) {
            return Err(crate::replica::unreadable_local_data());
        }
        return Ok((Some(active), None));
    };

    match snapshot.map(|snapshot| &snapshot.incarnation) {
        Some(head) if head == &pending.incarnation => Ok((
            Some(pending.incarnation.clone()),
            account.active_incarnation.clone(),
        )),
        Some(head) if Some(head) == account.active_incarnation.as_ref() => Ok((
            account.active_incarnation.clone(),
            Some(pending.incarnation.clone()),
        )),
        None if account.active_incarnation.is_none() => {
            Ok((None, Some(pending.incarnation.clone())))
        }
        _ => Err(crate::replica::unreadable_local_data()),
    }
}
