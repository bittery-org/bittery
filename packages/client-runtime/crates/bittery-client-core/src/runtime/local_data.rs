//! "Reset local data": deletes what this Device stored about Vaults and Items and keeps how each
//! Account signs in. It exists for a database that cannot be read, so it never needs one that can.
use super::*;
use crate::ports::{HostObject, HostPort};
use crate::protocol::LocalDataAccount;
use crate::replica::unreadable_local_data;
use async_trait::async_trait;

/// Dropping it ends the turn.
pub type Turn = Box<dyn HostObject>;

/// The databases of this Device. Core decides when they open and when they go.
#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
pub trait LocalDatabases: HostPort {
    /// Opens every database, next to other tabs or processes. Fails when one cannot be opened.
    async fn open(&self) -> Result<(), RuntimeError>;
    /// Keeps every other tab or process out until the next `open`. Fails while one is in.
    async fn claim(&self) -> Result<(), RuntimeError>;
    /// Replaces every claimed database with an empty one, also when it cannot be opened.
    async fn recreate(&self) -> Result<(), RuntimeError>;
    /// Waits until no other tab does the same thing, such as talking to the Server for one Account. It
    /// must not wait forever, because the other tab may sleep.
    async fn turn(&self, _at: &str) -> Option<Turn> {
        None
    }
}

impl Runtime {
    #[doc(hidden)]
    pub fn install_local_databases(&self, databases: Arc<dyn LocalDatabases>) {
        *self
            .local_databases
            .lock()
            .expect("local databases lock poisoned") = Some(databases);
    }

    pub(super) fn local_databases(&self) -> Option<Arc<dyn LocalDatabases>> {
        self.local_databases
            .lock()
            .expect("local databases lock poisoned")
            .clone()
    }

    /// The first step of every start. A reset that was interrupted is finished here.
    pub(super) async fn open_local_databases(&self) -> Result<(), RuntimeError> {
        let Some(databases) = self.local_databases() else {
            return Ok(());
        };
        loop {
            if self.pending_local_data_reset().await?.is_some() {
                databases.claim().await?;
                // Another tab may have finished it, and accepted new work, while this one waited.
                if let Some(catalog) = self.pending_local_data_reset().await? {
                    self.finish_local_data_reset(databases.as_ref(), &catalog)
                        .await?;
                }
            }
            databases
                .open()
                .await
                .map_err(|_| unreadable_local_data())?;
            // Another tab may have begun one before this tab had the databases. Whatever is accepted
            // now would be deleted by the next start. Once they are open, no other tab can begin.
            if self.pending_local_data_reset().await?.is_none() {
                return Ok(());
            }
        }
    }

    async fn pending_local_data_reset(
        &self,
    ) -> Result<Option<DeviceCatalogDocument>, RuntimeError> {
        Ok(self
            .platform_storage
            .load_device_catalog()
            .await?
            .filter(|catalog| catalog.local_data_reset_pending))
    }

    /// Names what a reset would cost. An unreadable count stays unknown.
    pub(super) async fn inspect_local_data(&self) -> Result<RuntimeResponse, RuntimeError> {
        let _catalog = self.catalog().await;
        self.ensure_not_closed()?;
        let catalog = self.platform_storage.load_device_catalog().await?;
        let mut accounts = Vec::new();
        for account in catalog.into_iter().flat_map(|catalog| catalog.accounts) {
            let Some(active) = &account.active_incarnation else {
                continue;
            };
            if account.removal_pending {
                continue;
            }
            let metadata = self
                .platform_storage
                .load_account_metadata(&account.account_id, active)
                .await?;
            accounts.push(LocalDataAccount {
                unsent_changes: self
                    .replica
                    .unsent_change_count(&account.account_id)
                    .await
                    .ok(),
                display_identity: metadata.as_ref().map(account_presentation),
                account_id: account.account_id,
            });
        }
        Ok(RuntimeResponse::LocalData { accounts })
    }

    /// Only a Runtime that could not open may reset, so no Session, key or worker exists here.
    pub(super) async fn reset_local_data(&self) -> Result<RuntimeResponse, RuntimeError> {
        let _catalog = self.catalog().await;
        self.ensure_not_closed()?;
        if self.ready.load(Ordering::SeqCst) {
            return Err(RuntimeError::new(
                RuntimeErrorCode::InvariantViolation,
                "Local data is readable",
            ));
        }
        let databases = self.local_databases().ok_or_else(unreadable_local_data)?;
        // First, so nobody can accept a change that the confirmation did not name.
        databases.claim().await?;
        let mut catalog = match self.platform_storage.load_device_catalog().await? {
            Some(catalog) => catalog,
            None => DeviceCatalogDocument::new(Vec::new())?,
        };
        // From here on every start repeats the reset until all of it is done.
        catalog.local_data_reset_pending = true;
        self.platform_storage.store_device_catalog(&catalog).await?;
        self.finish_local_data_reset(databases.as_ref(), &catalog)
            .await?;
        Ok(RuntimeResponse::LocalDataReset)
    }

    async fn finish_local_data_reset(
        &self,
        databases: &dyn LocalDatabases,
        catalog: &DeviceCatalogDocument,
    ) -> Result<(), RuntimeError> {
        databases.recreate().await?;
        let mut kept = Vec::new();
        for account in &catalog.accounts {
            // Without its Replica an interrupted removal or sign-in is finished by the start that follows.
            let active = account.active_incarnation.as_ref();
            let Some(active) = active.filter(|_| !account.removal_pending) else {
                kept.push(account.clone());
                continue;
            };
            if let Some(metadata) = self
                .platform_storage
                .load_account_metadata(&account.account_id, active)
                .await?
            {
                self.replica
                    .install(
                        account.account_id.clone(),
                        metadata.user_id.clone(),
                        active.clone(),
                        None,
                        &[],
                    )
                    .await?;
                kept.push(account.clone());
            } else {
                // Nobody knows any more how this one signs in. Listed all the same, no start would work.
                self.forget_incarnation(&account.account_id, active).await;
            }
        }
        let mut finished = catalog.with_accounts(kept)?;
        finished.local_data_reset_pending = false;
        self.platform_storage.store_device_catalog(&finished).await
    }

    pub(super) async fn acknowledge_lost_changes(
        &self,
        account_id: AccountId,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_open()?;
        let _storage = self.storage_of(&account_id).await?;
        let snapshot = self.require_snapshot(&account_id)?;
        self.change_account(&super::changes::AccountScope::from(&snapshot), |state| {
            state.lost_changes = 0;
            Ok(())
        })
        .await?;
        Ok(RuntimeResponse::LostChangesAcknowledged { account_id })
    }
}
