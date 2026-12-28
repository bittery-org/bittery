//! The rows of one Account and the few requests that store them.
//!
//! A row is JSON that only Core reads. An adapter compares one mark and writes; it never looks into
//! a row and never decides anything.
use super::account::{AccountState, KnownKey, SyncCursor, TravelPolicy};
use super::work::AppliedOperation;
use crate::{protocol::Incarnation, wire::decimal_u64, AccountId, RuntimeError};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub(crate) enum RowKind {
    Vault,
    Item,
    Operation,
    DeviceNotes,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct StoredRow {
    pub kind: RowKind,
    pub id: String,
    pub payload: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RowKey {
    pub kind: RowKind,
    pub id: String,
}

/// The mark changes with every commit. Whoever wants to write names the one they have seen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct StoredHead {
    pub mark: String,
    pub payload: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ReplicaCommit {
    pub account_id: AccountId,
    /// `null` expects that the Account has no head yet.
    #[serde(deserialize_with = "crate::wire::required_nullable")]
    pub expected_mark: Option<String>,
    pub head: StoredHead,
    pub put: Vec<StoredRow>,
    pub delete: Vec<RowKey>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum ReplicaPersistenceRequest {
    Load {
        account_id: AccountId,
    },
    /// The head alone, to see whether anything changed.
    LoadHead {
        account_id: AccountId,
    },
    Commit {
        commit: ReplicaCommit,
    },
    DeleteAccount {
        account_id: AccountId,
    },
    WipeDevice,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum ReplicaPersistenceResponse {
    Loaded {
        #[serde(deserialize_with = "crate::wire::required_nullable")]
        head: Option<StoredHead>,
        rows: Vec<StoredRow>,
    },
    LoadedHead {
        #[serde(deserialize_with = "crate::wire::required_nullable")]
        head: Option<StoredHead>,
    },
    /// `applied` is false when somebody else changed the Account since the expected mark.
    Committed {
        applied: bool,
    },
    Deleted,
}

#[cfg(feature = "generators")]
#[derive(schemars::JsonSchema)]
#[allow(dead_code, reason = "only its schema is used")]
pub(crate) struct ReplicaPersistenceContract {
    request: ReplicaPersistenceRequest,
    response: ReplicaPersistenceResponse,
}

/// Everything about an Account that is not a Vault, an Item or an Operation.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Head {
    user_id: String,
    incarnation: Incarnation,
    #[serde(with = "decimal_u64")]
    revision: u64,
    #[serde(with = "decimal_u64")]
    lock_epoch: u64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    is_signed_out: bool,
    opened_with: Option<String>,
    cursor: SyncCursor,
    needs_refresh: bool,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    unread: BTreeSet<String>,
    travel_policy: Option<TravelPolicy>,
    complete_at_ms: Option<u64>,
    lost_changes: u32,
    applied: Vec<AppliedOperation>,
    known_keys: BTreeMap<String, KnownKey>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    known_members: BTreeMap<String, BTreeSet<String>>,
    checks_leaks: bool,
    hides_website_icons: bool,
    made_passwords: Option<String>,
    quiet_websites: Option<String>,
    shown_forms: Option<String>,
    server_sign_ins: Option<String>,
}

pub(super) fn mark(state: &AccountState) -> String {
    format!("{}:{}", state.incarnation.as_str(), state.revision)
}

/// The commit that turns one state into the next: the head, and every row that is not the same.
pub(super) fn difference(
    expected_mark: Option<String>,
    before: &AccountState,
    after: &AccountState,
) -> Result<ReplicaCommit, RuntimeError> {
    let mut commit = ReplicaCommit {
        account_id: after.account_id.clone(),
        expected_mark,
        head: StoredHead {
            mark: mark(after),
            payload: encode(&Head {
                user_id: after.user_id.clone(),
                incarnation: after.incarnation.clone(),
                revision: after.revision,
                lock_epoch: after.lock_epoch,
                is_signed_out: after.is_signed_out,
                opened_with: after.opened_with.clone(),
                cursor: after.cursor.clone(),
                needs_refresh: after.needs_refresh,
                unread: after.unread.clone(),
                travel_policy: after.travel_policy.clone(),
                complete_at_ms: after.complete_at_ms,
                lost_changes: after.lost_changes,
                applied: after.applied.clone(),
                known_keys: after.known_keys.clone(),
                known_members: after.known_members.clone(),
                checks_leaks: after.checks_leaks,
                hides_website_icons: after.hides_website_icons,
                made_passwords: after.made_passwords.clone(),
                quiet_websites: after.quiet_websites.clone(),
                shown_forms: after.shown_forms.clone(),
                server_sign_ins: after.server_sign_ins.clone(),
            })?,
        },
        put: Vec::new(),
        delete: Vec::new(),
    };
    compare(RowKind::Vault, &before.vaults, &after.vaults, &mut commit)?;
    compare(RowKind::Item, &before.items, &after.items, &mut commit)?;
    let operations = (&before.operations, &after.operations);
    compare(RowKind::Operation, operations.0, operations.1, &mut commit)?;
    let notes = (&before.device_notes, &after.device_notes);
    compare(RowKind::DeviceNotes, notes.0, notes.1, &mut commit)?;
    Ok(commit)
}

fn compare<T: PartialEq + Serialize>(
    kind: RowKind,
    before: &BTreeMap<String, Arc<T>>,
    after: &BTreeMap<String, Arc<T>>,
    commit: &mut ReplicaCommit,
) -> Result<(), RuntimeError> {
    for (id, row) in after {
        let is_same = before
            .get(id)
            .is_some_and(|stored| Arc::ptr_eq(stored, row) || stored == row);
        if !is_same {
            commit.put.push(StoredRow {
                kind,
                id: id.clone(),
                payload: encode(row.as_ref())?,
            });
        }
    }
    let gone = before.keys().filter(|id| !after.contains_key(*id));
    commit.delete.extend(gone.map(|id| RowKey {
        kind,
        id: id.clone(),
    }));
    Ok(())
}

fn encode(row: &impl Serialize) -> Result<String, RuntimeError> {
    serde_json::to_string(row).map_err(|_| RuntimeError::invariant("a row could not be encoded"))
}

/// `None` when the head says something that Core cannot read.
pub(super) fn read_head(account_id: &AccountId, stored: &StoredHead) -> Option<AccountState> {
    let head: Head = serde_json::from_str(&stored.payload).ok()?;
    let state = AccountState {
        revision: head.revision,
        lock_epoch: head.lock_epoch,
        is_signed_out: head.is_signed_out,
        opened_with: head.opened_with,
        cursor: head.cursor,
        needs_refresh: head.needs_refresh,
        unread: head.unread,
        travel_policy: head.travel_policy,
        complete_at_ms: head.complete_at_ms,
        lost_changes: head.lost_changes,
        applied: head.applied,
        known_keys: head.known_keys,
        known_members: head.known_members,
        checks_leaks: head.checks_leaks,
        hides_website_icons: head.hides_website_icons,
        made_passwords: head.made_passwords,
        quiet_websites: head.quiet_websites,
        shown_forms: head.shown_forms,
        server_sign_ins: head.server_sign_ins,
        ..AccountState::new(account_id.clone(), head.user_id, head.incarnation)
    };
    (mark(&state) == stored.mark).then_some(state)
}

/// Puts the rows into the state and answers those that cannot be read.
pub(super) fn read_rows(state: &mut AccountState, rows: &[StoredRow]) -> Vec<RowKey> {
    fn read<T: DeserializeOwned>(
        rows: &mut BTreeMap<String, Arc<T>>,
        stored: &StoredRow,
        id: impl Fn(&T) -> &String,
    ) -> bool {
        let row = serde_json::from_str::<T>(&stored.payload).ok();
        match row.filter(|row| *id(row) == stored.id) {
            Some(row) => rows.insert(stored.id.clone(), Arc::new(row)).is_none(),
            None => false,
        }
    }
    let unreadable = rows.iter().filter(|row| !match row.kind {
        RowKind::Vault => read(&mut state.vaults, row, |vault| &vault.id),
        RowKind::Item => read(&mut state.items, row, |item| &item.id),
        RowKind::Operation => read(&mut state.operations, row, |work| &work.operation_id),
        RowKind::DeviceNotes => read(&mut state.device_notes, row, |notes| &notes.vault_id),
    });
    let keys = unreadable.map(|row| RowKey {
        kind: row.kind,
        id: row.id.clone(),
    });
    keys.collect()
}
