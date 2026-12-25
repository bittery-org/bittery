//! The store of a Runtime that keeps nothing, and of the tests.
use super::{
    rows::{ReplicaCommit, RowKey, StoredHead, StoredRow},
    ReplicaPersistence, ReplicaPersistenceRequest, ReplicaPersistenceResponse,
};
use crate::{AccountId, RuntimeError};
use async_trait::async_trait;
use std::{
    collections::{BTreeMap, HashMap},
    sync::Mutex,
};

#[derive(Default)]
struct StoredAccount {
    head: Option<StoredHead>,
    rows: BTreeMap<RowKey, String>,
}

#[derive(Default)]
pub(crate) struct InMemoryReplica {
    accounts: Mutex<HashMap<AccountId, StoredAccount>>,
}

impl InMemoryReplica {
    fn accounts(&self) -> std::sync::MutexGuard<'_, HashMap<AccountId, StoredAccount>> {
        self.accounts.lock().expect("Replica lock poisoned")
    }

    fn commit(&self, commit: ReplicaCommit) -> bool {
        let mut accounts = self.accounts();
        let account = accounts.entry(commit.account_id).or_default();
        if account.head.as_ref().map(|head| &head.mark) != commit.expected_mark.as_ref() {
            return false;
        }
        account.head = Some(commit.head);
        for StoredRow { kind, id, payload } in commit.put {
            account.rows.insert(RowKey { kind, id }, payload);
        }
        for key in commit.delete {
            account.rows.remove(&key);
        }
        true
    }

    fn load(&self, account_id: &AccountId) -> (Option<StoredHead>, Vec<StoredRow>) {
        let accounts = self.accounts();
        let Some(account) = accounts.get(account_id) else {
            return (None, Vec::new());
        };
        let rows = account.rows.iter().map(|(key, payload)| StoredRow {
            kind: key.kind,
            id: key.id.clone(),
            payload: payload.clone(),
        });
        (account.head.clone(), rows.collect())
    }
}

#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
impl ReplicaPersistence for InMemoryReplica {
    async fn invoke(
        &self,
        request: ReplicaPersistenceRequest,
    ) -> Result<ReplicaPersistenceResponse, RuntimeError> {
        Ok(match request {
            ReplicaPersistenceRequest::Load { account_id } => {
                let (head, rows) = self.load(&account_id);
                ReplicaPersistenceResponse::Loaded { head, rows }
            }
            ReplicaPersistenceRequest::LoadHead { account_id } => {
                let (head, _) = self.load(&account_id);
                ReplicaPersistenceResponse::LoadedHead { head }
            }
            ReplicaPersistenceRequest::Commit { commit } => ReplicaPersistenceResponse::Committed {
                applied: self.commit(commit),
            },
            ReplicaPersistenceRequest::DeleteAccount { account_id } => {
                self.accounts().remove(&account_id);
                ReplicaPersistenceResponse::Deleted
            }
            ReplicaPersistenceRequest::WipeDevice => {
                self.accounts().clear();
                ReplicaPersistenceResponse::Deleted
            }
        })
    }
}

/// Direct access for tests that set up or look at what is stored, past every cache.
#[cfg(test)]
impl InMemoryReplica {
    pub(crate) fn snapshot(&self, account_id: &AccountId) -> Option<super::AccountState> {
        let (head, rows) = self.load(account_id);
        let mut state = super::read_head(account_id, &head?).expect("the stored head is readable");
        assert!(super::read_rows(&mut state, &rows).is_empty());
        Some(state)
    }

    pub(crate) fn install(
        &self,
        account_id: AccountId,
        user_id: String,
        incarnation: crate::Incarnation,
    ) -> Result<(), RuntimeError> {
        let state = super::AccountState::new(account_id, user_id, incarnation);
        assert!(self.commit(super::difference(None, &state, &state)?));
        Ok(())
    }

    /// Changes what is stored like another tab does.
    pub(crate) fn edit<T>(
        &self,
        account_id: &AccountId,
        change: impl FnOnce(&mut super::AccountState) -> T,
    ) -> T {
        let before = self.snapshot(account_id).expect("the Account is installed");
        let mut after = before.clone();
        let value = change(&mut after);
        after.revision = before.revision + 1;
        let mark = Some(super::mark(&before));
        assert!(self.commit(super::difference(mark, &before, &after).unwrap()));
        value
    }

    pub(crate) fn seed_cache(
        &self,
        account_id: &AccountId,
        vaults: Vec<super::AuthorityVaultRecord>,
        items: Vec<super::AuthorityItemRecord>,
    ) {
        self.edit(account_id, |state| {
            let id = "history_0".into();
            state.replace_cache(vaults, items, super::SyncCursor::CapturedValue { id });
            state.history = Some("history".into());
        });
    }
}
