//! The local store. `update` is the only way to change it.
//!
//! A change runs on a copy of the Account. What differs afterwards is stored in one transaction,
//! unless somebody else stored something in between. Then the change runs again on what is there
//! now. So every check belongs into the change itself.
use crate::protocol::Incarnation;
use crate::{AccountId, RuntimeError, RuntimeErrorCode};
use async_trait::async_trait;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

mod account;
#[cfg(test)]
mod adapter_tests;
mod memory;
mod rows;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod sqlite;
mod work;

use account::invariant;
pub(crate) use account::{
    AccountState, AuthorityAttachmentRecord, AuthorityItemCategory, AuthorityItemRecord,
    AuthorityVaultRecord, AuthorityVaultRole, AuthorityVaultType, SyncCursor,
};
pub(crate) use memory::InMemoryReplica;
#[cfg(feature = "generators")]
#[doc(hidden)]
pub use rows::persistence_contract_schema;
use rows::{difference, mark, read_head, read_rows, ReplicaCommit, RowKind};
pub(crate) use rows::{ReplicaPersistenceRequest, ReplicaPersistenceResponse};
#[cfg(not(target_arch = "wasm32"))]
pub use sqlite::SqliteReplica;
pub(crate) use work::{
    ImmutableHttpRequest, ItemOverlay, OperationKind, OperationRecord, OperationSchedulingState,
    RejectionCode, ResourceRef, SealedUnder, MAX_IMPORT_ITEMS,
};

#[cfg(not(target_arch = "wasm32"))]
pub(crate) trait PersistenceRequirements: Send + Sync {}
#[cfg(not(target_arch = "wasm32"))]
impl<T: Send + Sync> PersistenceRequirements for T {}

#[cfg(target_arch = "wasm32")]
pub(crate) trait PersistenceRequirements {}
#[cfg(target_arch = "wasm32")]
impl<T> PersistenceRequirements for T {}

#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
pub(crate) trait ReplicaPersistence: PersistenceRequirements {
    async fn invoke(
        &self,
        request: ReplicaPersistenceRequest,
    ) -> Result<ReplicaPersistenceResponse, RuntimeError>;
}

#[cfg(not(target_arch = "wasm32"))]
#[async_trait]
#[doc(hidden)]
pub trait SerializedReplicaExecutor: Send + Sync {
    async fn invoke(&self, request_json: String) -> Result<String, RuntimeError>;
}

#[cfg(target_arch = "wasm32")]
#[async_trait(?Send)]
#[doc(hidden)]
pub trait SerializedReplicaExecutor {
    async fn invoke(&self, request_json: String) -> Result<String, RuntimeError>;
}

pub(crate) struct SerializedReplicaPersistence {
    executor: Arc<dyn SerializedReplicaExecutor>,
}

impl SerializedReplicaPersistence {
    pub(crate) fn new(executor: Arc<dyn SerializedReplicaExecutor>) -> Self {
        Self { executor }
    }
}

#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
impl ReplicaPersistence for SerializedReplicaPersistence {
    async fn invoke(
        &self,
        request: ReplicaPersistenceRequest,
    ) -> Result<ReplicaPersistenceResponse, RuntimeError> {
        let request = serde_json::to_string(&request)
            .map_err(|_| invariant("a request to the local store could not be encoded"))?;
        let response = self.executor.invoke(request).await?;
        serde_json::from_str(&response).map_err(|_| unexpected_answer())
    }
}

/// Accepted work that got its answer while this Runtime was running.
#[derive(Clone, Debug)]
pub(crate) struct AppliedOperation {
    pub given_id: String,
    pub kind: OperationKind,
    pub imported_count: Option<u16>,
}

pub(crate) struct Replica {
    persistence: Arc<dyn ReplicaPersistence>,
    accounts: Mutex<HashMap<AccountId, Arc<AccountState>>>,
    applied: Mutex<HashMap<AccountId, Vec<AppliedOperation>>>,
    /// Only saves work: two changes of one Runtime would otherwise repeat each other.
    writing: tokio::sync::Mutex<()>,
}

impl Replica {
    pub(crate) fn new(persistence: Arc<dyn ReplicaPersistence>) -> Self {
        Self {
            persistence,
            accounts: Mutex::default(),
            applied: Mutex::default(),
            writing: tokio::sync::Mutex::new(()),
        }
    }

    pub(crate) async fn update<T>(
        &self,
        account_id: &AccountId,
        mut change: impl FnMut(&mut AccountState) -> Result<T, RuntimeError>,
    ) -> Result<T, RuntimeError> {
        let _writing = self.writing.lock().await;
        let (mut stored, mut is_fresh) = match self.snapshot(account_id) {
            Some(known) => (known, false),
            None => (self.load_installed(account_id).await?, true),
        };
        loop {
            let mut next = AccountState::clone(&stored);
            let result = change(&mut next);
            if result.is_err() && !is_fresh {
                // Another tab may have stored what this change needs.
                let known = mark(&stored);
                stored = self.load_installed(account_id).await?;
                is_fresh = true;
                if mark(&stored) != known {
                    continue;
                }
            }
            let value = result?;
            if next == *stored {
                return Ok(value);
            }
            next.revision += 1;
            if self
                .commit(difference(Some(mark(&stored)), &stored, &next)?)
                .await?
            {
                self.cache(Arc::new(next));
                return Ok(value);
            }
            stored = self.load_installed(account_id).await?;
            is_fresh = true;
        }
    }

    /// Stores a sign-in: a new incarnation of an Account that may be here already. Its work and the
    /// Vaults and Items stay, unless the Travel policy that came with it hides them, and a refresh
    /// follows. It is not shown until the caller has stored everything else and calls `cache`.
    pub(crate) async fn install(
        &self,
        account_id: AccountId,
        user_id: String,
        incarnation: Incarnation,
        travel_policy: Option<&crate::platform_storage::VerifiedTravelModePolicy>,
    ) -> Result<Arc<AccountState>, RuntimeError> {
        if account_id.as_str().is_empty() || user_id.is_empty() || incarnation.as_str().is_empty() {
            return Err(invariant("an installed Account needs its identities"));
        }
        let _writing = self.writing.lock().await;
        loop {
            let stored = self.load(&account_id).await?;
            let mut next = match &stored {
                None => AccountState::new(account_id.clone(), user_id.clone(), incarnation.clone()),
                Some(stored) if stored.user_id != user_id => {
                    return Err(invariant("an installed Account cannot change its User"));
                }
                Some(stored) if stored.incarnation == incarnation => return Ok(stored.clone()),
                Some(stored) => AccountState {
                    revision: stored.revision + 1,
                    incarnation: incarnation.clone(),
                    lock_epoch: 0,
                    failure: None,
                    needs_refresh: true,
                    ..AccountState::clone(stored)
                },
            };
            if let Some(policy) = travel_policy {
                next.apply_travel_policy(policy.clone());
            }
            let empty = AccountState::new(account_id.clone(), user_id.clone(), incarnation.clone());
            let before = stored.as_deref().unwrap_or(&empty);
            let expected = stored.as_deref().map(mark);
            if self.commit(difference(expected, before, &next)?).await? {
                return Ok(Arc::new(next));
            }
        }
    }

    /// Reads an Account as it is stored now. `None` when it is not installed.
    ///
    /// Rows that cannot be read are removed on the way: a Vault or an Item is fetched again, and an
    /// unsent change that is lost is counted, because it existed only here.
    pub(crate) async fn load(
        &self,
        account_id: &AccountId,
    ) -> Result<Option<Arc<AccountState>>, RuntimeError> {
        self.load_with_head(account_id, None).await
    }

    /// Like `load`, for an Account whose head may be unreadable. The caller knows whose rows these
    /// are and gives them a new one.
    pub(crate) async fn load_with_head(
        &self,
        account_id: &AccountId,
        known: Option<(&str, &Incarnation)>,
    ) -> Result<Option<Arc<AccountState>>, RuntimeError> {
        let state = self.read(account_id, known).await?;
        match &state {
            Some(state) => self.cache(state.clone()),
            None => self.remove_cached(account_id),
        }
        Ok(state)
    }

    /// The Account as it is stored now, for a caller that decides whether to take it over. Only a
    /// new mark makes it read the rows.
    pub(crate) async fn stored(
        &self,
        account_id: &AccountId,
    ) -> Result<Option<Arc<AccountState>>, RuntimeError> {
        if let Some(held) = self.snapshot(account_id) {
            let request = ReplicaPersistenceRequest::LoadHead {
                account_id: account_id.clone(),
            };
            match self.persistence.invoke(request).await {
                Ok(ReplicaPersistenceResponse::LoadedHead { head }) => {
                    if head.is_some_and(|head| head.mark == mark(&held)) {
                        return Ok(Some(held));
                    }
                }
                Ok(_) => return Err(unexpected_answer()),
                Err(_) => return Err(unreadable_local_data()),
            }
        }
        self.read(account_id, None).await
    }

    async fn read(
        &self,
        account_id: &AccountId,
        known: Option<(&str, &Incarnation)>,
    ) -> Result<Option<Arc<AccountState>>, RuntimeError> {
        // A repair is read back like any other data. Another tab may have repaired the rows first.
        for _ in 0..3 {
            let (head, rows) = self.load_rows(account_id).await?;
            if head.is_none() && rows.is_empty() {
                return Ok(None);
            }
            let readable = head.as_ref().and_then(|head| read_head(account_id, head));
            let is_headless = readable.is_none();
            let mut state = match (readable, known) {
                (Some(state), _) => state,
                (None, Some((user_id, incarnation))) => {
                    AccountState::new(account_id.clone(), user_id.into(), incarnation.clone())
                }
                (None, None) => return Err(unreadable_local_data()),
            };
            let unreadable = read_rows(&mut state, &rows);
            if unreadable.is_empty() && !is_headless {
                return Ok(Some(Arc::new(state)));
            }
            for row in &unreadable {
                match row.kind {
                    RowKind::Operation => state.lost_changes = state.lost_changes.saturating_add(1),
                    RowKind::Vault | RowKind::Item => state.needs_refresh = true,
                }
            }
            state.revision += 1;
            let repair = ReplicaCommit {
                delete: unreadable,
                ..difference(head.map(|head| head.mark), &state, &state)?
            };
            self.commit(repair).await?;
        }
        Err(unreadable_local_data())
    }

    /// Changes that exist only on this Device, also when their row itself is unreadable.
    pub(crate) async fn unsent_change_count(
        &self,
        account_id: &AccountId,
    ) -> Result<u32, RuntimeError> {
        let (head, rows) = self.load_rows(account_id).await?;
        if head.is_none() && rows.is_empty() {
            return Err(unreadable_local_data());
        }
        let operations = rows.iter().filter(|row| row.kind == RowKind::Operation);
        // A start may already have found some of them unreadable without anyone seeing the notice.
        let known = head.and_then(|head| read_head(account_id, &head));
        let lost = known.map_or(0, |state| state.lost_changes);
        Ok(u32::try_from(operations.count())
            .unwrap_or(u32::MAX)
            .saturating_add(lost))
    }

    pub(crate) async fn delete_account(&self, account_id: &AccountId) -> Result<(), RuntimeError> {
        let account_id = account_id.clone();
        self.delete(ReplicaPersistenceRequest::DeleteAccount {
            account_id: account_id.clone(),
        })
        .await?;
        self.remove_cached(&account_id);
        Ok(())
    }

    pub(crate) async fn wipe_device(&self) -> Result<(), RuntimeError> {
        self.delete(ReplicaPersistenceRequest::WipeDevice).await?;
        self.replace_cache(&[]);
        Ok(())
    }

    /// The Account as this Runtime last read or stored it.
    pub(crate) fn snapshot(&self, account_id: &AccountId) -> Option<Arc<AccountState>> {
        self.accounts().get(account_id).cloned()
    }

    pub(crate) fn snapshots(&self) -> Vec<Arc<AccountState>> {
        let mut accounts: Vec<_> = self.accounts().values().cloned().collect();
        accounts.sort_by(|a, b| a.account_id.as_str().cmp(b.account_id.as_str()));
        accounts
    }

    /// What was applied since this Runtime started. A host may still wait for one of these answers.
    pub(crate) fn applied(&self, account_id: &AccountId) -> Vec<AppliedOperation> {
        let applied = self.applied.lock().expect("applied work lock poisoned");
        applied.get(account_id).cloned().unwrap_or_default()
    }

    /// Accepted work leaves the store only when the Server applied it, or when the person let a
    /// rejected one go.
    fn note_applied(&self, before: &AccountState, after: &AccountState) {
        let is_gone = |operation: &&Arc<OperationRecord>| {
            !after.operations.contains_key(&operation.operation_id)
                && !after
                    .operations
                    .values()
                    .any(|other| other.given_id() == operation.given_id())
        };
        let applied: Vec<_> = before
            .waiting()
            .filter(is_gone)
            .map(|operation| AppliedOperation {
                given_id: operation.given_id().to_owned(),
                kind: operation.kind,
                imported_count: operation
                    .imported()
                    .and_then(|body| u16::try_from(body.items.len()).ok()),
            })
            .collect();
        if !applied.is_empty() {
            let mut known = self.applied.lock().expect("applied work lock poisoned");
            known
                .entry(after.account_id.clone())
                .or_default()
                .extend(applied);
        }
    }

    pub(crate) fn cache(&self, state: Arc<AccountState>) {
        let before = self
            .accounts()
            .insert(state.account_id.clone(), state.clone());
        if let Some(before) = before {
            self.note_applied(&before, &state);
        }
    }

    pub(crate) fn replace_cache(&self, states: &[Arc<AccountState>]) {
        *self.accounts() = states
            .iter()
            .map(|state| (state.account_id.clone(), state.clone()))
            .collect();
        self.applied
            .lock()
            .expect("applied work lock poisoned")
            .clear();
    }

    pub(crate) fn remove_cached(&self, account_id: &AccountId) {
        self.accounts().remove(account_id);
        self.applied
            .lock()
            .expect("applied work lock poisoned")
            .remove(account_id);
    }

    fn accounts(&self) -> std::sync::MutexGuard<'_, HashMap<AccountId, Arc<AccountState>>> {
        self.accounts.lock().expect("Replica cache lock poisoned")
    }

    async fn load_installed(
        &self,
        account_id: &AccountId,
    ) -> Result<Arc<AccountState>, RuntimeError> {
        self.load(account_id).await?.ok_or_else(|| {
            RuntimeError::new(RuntimeErrorCode::AccountMissing, "account is not installed")
        })
    }

    async fn load_rows(
        &self,
        account_id: &AccountId,
    ) -> Result<(Option<rows::StoredHead>, Vec<rows::StoredRow>), RuntimeError> {
        let request = ReplicaPersistenceRequest::Load {
            account_id: account_id.clone(),
        };
        match self.persistence.invoke(request).await {
            Ok(ReplicaPersistenceResponse::Loaded { head, rows }) => Ok((head, rows)),
            Ok(_) => Err(unexpected_answer()),
            Err(_) => Err(unreadable_local_data()),
        }
    }

    async fn commit(&self, commit: ReplicaCommit) -> Result<bool, RuntimeError> {
        let request = ReplicaPersistenceRequest::Commit { commit };
        match self.persistence.invoke(request).await? {
            ReplicaPersistenceResponse::Committed { applied } => Ok(applied),
            _ => Err(unexpected_answer()),
        }
    }

    async fn delete(&self, request: ReplicaPersistenceRequest) -> Result<(), RuntimeError> {
        match self.persistence.invoke(request).await? {
            ReplicaPersistenceResponse::Deleted => Ok(()),
            _ => Err(unexpected_answer()),
        }
    }
}

/// The one state in which only "Reset local data" helps.
pub(crate) fn unreadable_local_data() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::StorageUnavailable,
        "Local data cannot be read",
    )
}

fn unexpected_answer() -> RuntimeError {
    invariant("the local store gave an unexpected answer")
}
