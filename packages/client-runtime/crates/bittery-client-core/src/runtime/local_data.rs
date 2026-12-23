//! "Reset local data": deletes what this Device stored about Vaults and Items and keeps how each
//! Account signs in. It exists for a database that cannot be read, so it never needs one that can.
use super::teardown::{TeardownHostCleanupRequest, TeardownHostCleanupResponse};
use super::*;
use crate::protocol::LocalDataAccount;
use crate::replica::unreadable_local_data;
use async_trait::async_trait;

/// Dropping it ends the turn.
#[cfg(not(target_arch = "wasm32"))]
pub type Turn = Box<dyn std::any::Any + Send>;
/// Dropping it ends the turn.
#[cfg(target_arch = "wasm32")]
pub type Turn = Box<dyn std::any::Any>;

/// The databases of this Device. Core decides when they open and when they go.
#[cfg(not(target_arch = "wasm32"))]
#[async_trait]
pub trait LocalDatabases: Send + Sync {
    /// Opens every database, next to other tabs or processes. Fails when one cannot be opened.
    async fn open(&self) -> Result<(), RuntimeError>;
    /// Keeps every other tab or process out until the next `open`. Fails while one is in.
    async fn claim(&self) -> Result<(), RuntimeError>;
    /// Replaces every claimed database with an empty one, also when it cannot be opened.
    async fn recreate(&self) -> Result<(), RuntimeError>;
    /// Waits until no other tab talks to the Server for this Account. It must not wait forever:
    /// a turn saves requests, and what is stored stays right without it.
    async fn turn(&self, _account_id: &AccountId) -> Option<Turn> {
        None
    }
}

/// The databases of this Device. Core decides when they open and when they go.
#[cfg(target_arch = "wasm32")]
#[async_trait(?Send)]
pub trait LocalDatabases {
    /// Opens every database, next to other tabs or processes. Fails when one cannot be opened.
    async fn open(&self) -> Result<(), RuntimeError>;
    /// Keeps every other tab or process out until the next `open`. Fails while one is in.
    async fn claim(&self) -> Result<(), RuntimeError>;
    /// Replaces every claimed database with an empty one, also when it cannot be opened.
    async fn recreate(&self) -> Result<(), RuntimeError>;
    /// Waits until no other tab talks to the Server for this Account. It must not wait forever:
    /// a turn saves requests, and what is stored stays right without it.
    async fn turn(&self, _account_id: &AccountId) -> Option<Turn> {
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
        if self.pending_local_data_reset().await?.is_some() {
            databases.claim().await?;
            // Another tab may have finished it, and accepted new work, while this one waited.
            if let Some(catalog) = self.pending_local_data_reset().await? {
                self.finish_local_data_reset(databases.as_ref(), &catalog)
                    .await?;
            }
        }
        databases.open().await.map_err(|_| unreadable_local_data())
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
        let _catalog_guard = self.catalog_transition.lock().await;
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
                display_identity: metadata
                    .as_ref()
                    .map(|metadata| account_presentation(metadata).identity),
                account_id: account.account_id,
            });
        }
        Ok(RuntimeResponse::LocalData { accounts })
    }

    /// Only a Runtime that could not open may reset, so no Session, key or worker exists here.
    pub(super) async fn reset_local_data(&self) -> Result<RuntimeResponse, RuntimeError> {
        let _catalog_guard = self.catalog_transition.lock().await;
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
        let cleanup = self
            .teardown_host_cleanup
            .lock()
            .expect("teardown host cleanup lock poisoned")
            .clone();
        if cleanup
            .invoke(TeardownHostCleanupRequest::WipeDevice)
            .await
            .ok()
            != Some(TeardownHostCleanupResponse::DeviceWiped)
        {
            return Err(unreadable_local_data());
        }
        // Without its Replica an interrupted removal is finished by the start that follows.
        for account in catalog.accounts.iter().filter(|it| !it.removal_pending) {
            let Some(active) = &account.active_incarnation else {
                continue;
            };
            if let Some(metadata) = self
                .platform_storage
                .load_account_metadata(&account.account_id, active)
                .await?
            {
                self.replica
                    .install_or_replace(
                        account.account_id.clone(),
                        metadata.user_id.clone(),
                        active.clone(),
                    )
                    .await?;
            }
        }
        let mut finished = catalog.clone();
        finished.local_data_reset_pending = false;
        self.platform_storage.store_device_catalog(&finished).await
    }

    pub(super) async fn acknowledge_lost_changes(
        &self,
        account_id: AccountId,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let execution = self.account_execution_lock(&account_id)?;
        let _execution = execution.lock().await;
        let snapshot = self.require_snapshot(&account_id)?;
        if snapshot.lost_changes > 0 {
            let result = self
                .replica
                .execute_recomputing(GuardedCommitPlan::new(
                    account_id.clone(),
                    snapshot.incarnation,
                    snapshot.revision,
                    snapshot.lock_epoch,
                    vec![PlanMutation::AcknowledgeLostChanges],
                ))
                .await?;
            let RecomputedPlanResult::Applied { snapshot } = result else {
                return Err(RuntimeError::new(
                    RuntimeErrorCode::AuthenticationRequired,
                    "the Account changed during the acknowledgement",
                ));
            };
            let _publication = self.publication.lock().expect("publication lock poisoned");
            self.replica.cache(snapshot);
            self.device_revision.fetch_add(1, Ordering::SeqCst);
        }
        self.publish_all_unless_closed();
        Ok(RuntimeResponse::LostChangesAcknowledged { account_id })
    }
}
