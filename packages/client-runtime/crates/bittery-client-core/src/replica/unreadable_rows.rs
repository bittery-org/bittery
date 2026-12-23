//! What Core keeps when single stored rows cannot be read.
//!
//! The Server still has every Vault and Item, so cached rows are dropped and fetched again. An
//! unsent change exists only on this Device, so each one that is lost is counted.

use super::{
    domain::{
        increment_revision, share_capability_binding_matches, validate_share_capability_fields,
        AccountReplica, BootstrapAuthority, OperationKind, ReplicaState,
    },
    persistence_contract::{
        snapshot_rows, ExpectedReplicaHead, PreparedReplicaCommit, PreparedReplicaInstall,
        PreparedReplicaWrite, ReplicaHead, ReplicaStore, StoredAccount, StoredReplicaRow,
        LOST_CHANGES_METADATA_ID,
    },
};
use crate::{replica::persistence_contract::ExpectedReplicaInstall, AccountId, RuntimeError};
use std::collections::BTreeSet;

/// The commit that removes every unreadable row of an Account.
pub(super) fn prepare_repair(
    account_id: &AccountId,
    head: ReplicaHead,
    rows: &[StoredReplicaRow],
) -> Result<PreparedReplicaCommit, RuntimeError> {
    let expected = ExpectedReplicaHead {
        account_id: head.account_id.clone(),
        user_id: head.user_id.clone(),
        incarnation: head.incarnation.clone(),
        replica_revision: head.replica_revision,
        lock_epoch: head.lock_epoch,
    };
    let next_head = ReplicaHead {
        replica_revision: increment_revision(head.replica_revision)?,
        ..head.clone()
    };
    Ok(PreparedReplicaCommit {
        expected,
        next_head,
        writes: readable_rows(account_id, head, rows)?,
    })
}

/// The installation that gives rows without a readable head a new one.
pub(super) fn prepare_new_head(
    head: ReplicaHead,
    rows: &[StoredReplicaRow],
) -> Result<PreparedReplicaInstall, RuntimeError> {
    let account_id = head.account_id.clone();
    Ok(PreparedReplicaInstall {
        expected: ExpectedReplicaInstall::Missing {
            account_id: account_id.clone(),
        },
        writes: readable_rows(&account_id, head.clone(), rows)?,
        next_head: head,
    })
}

/// The writes that turn `rows` into the rows Core can still use.
fn readable_rows(
    account_id: &AccountId,
    head: ReplicaHead,
    rows: &[StoredReplicaRow],
) -> Result<Vec<PreparedReplicaWrite>, RuntimeError> {
    let mut stored = StoredAccount::new(account_id, head)?;
    let mut lost = BTreeSet::new();
    let mut lost_overlays = Vec::new();
    let mut lost_items = false;
    let mut lost_control = false;
    for row in rows {
        if stored.read(row).is_ok() {
            continue;
        }
        let record_id = row.key.record_id.clone();
        match row.store {
            ReplicaStore::Operations | ReplicaStore::AttachmentMovePreparations => {
                lost.insert(record_id);
            }
            // Without its key the link of an unsent share can never be shown.
            ReplicaStore::ShareCapabilities => {
                if stored.account.operations.contains_key(&record_id) {
                    lost.insert(record_id);
                }
            }
            ReplicaStore::OptimisticItems => lost_overlays.push(record_id),
            ReplicaStore::OperationReceipts | ReplicaStore::RotationAttempts => {}
            ReplicaStore::AuthorityVaults | ReplicaStore::AuthorityItems => lost_items = true,
            // The notice itself. How many it counted is gone, but not that something was lost.
            ReplicaStore::ReplicaMetadata if record_id == LOST_CHANGES_METADATA_ID => {
                lost.insert(record_id);
            }
            ReplicaStore::ReplicaMetadata
            | ReplicaStore::BootstrapGenerations
            | ReplicaStore::BootstrapPages => lost_control = true,
        }
    }
    let account = &mut stored.account;
    drop_inconsistent_work(account, &mut lost);
    // A rejected change has no Operation any more. Its overlay was the only copy.
    lost.extend(lost_overlays.into_iter().filter(|item_id| {
        !account
            .operations
            .values()
            .any(|operation| operation.target.item_id() == Some(item_id))
            && !account
                .attachment_move_preparations
                .values()
                .any(|preparation| preparation.item_id == *item_id)
    }));
    account.lost_changes = account
        .lost_changes
        .saturating_add(u32::try_from(lost.len()).unwrap_or(u32::MAX));

    if lost_items && !lost_control {
        account.bootstrap.abandon_staging_authority()?;
        if account.bootstrap.state == ReplicaState::Ready {
            account.bootstrap.state = ReplicaState::RefreshRequired;
        }
    }
    if lost_control || stored.validate_cache().is_err() {
        let previous = std::mem::take(&mut stored.account.bootstrap);
        stored.account.bootstrap = BootstrapAuthority {
            // Hidden Vaults stay hidden until the Server has confirmed the Travel policy again.
            policy_verification_pending: previous.policy_verification_pending
                || !stored.saw_metadata,
            pending_vault_retirements: previous.pending_vault_retirements,
            ..BootstrapAuthority::default()
        };
        stored.saw_metadata = true;
    }
    stored.validate()?;
    let next = snapshot_rows(stored.account.snapshot())?;
    let mut writes: Vec<_> = rows
        .iter()
        .filter(|row| {
            !next
                .iter()
                .any(|kept| kept.store == row.store && kept.key == row.key)
        })
        .map(|row| PreparedReplicaWrite::Delete {
            store: row.store,
            key: row.key.clone(),
        })
        .collect();
    writes.extend(
        next.into_iter()
            .filter(|row| !rows.contains(row))
            .map(|row| PreparedReplicaWrite::Put { row }),
    );
    Ok(writes)
}

/// Drops rows that parse but contradict themselves, and everything that depended on lost work.
fn drop_inconsistent_work(account: &mut AccountReplica, lost: &mut BTreeSet<String>) {
    let reader = account.clone();
    account.operations.retain(|id, operation| {
        let keep = !lost.contains(id) && reader.check_operation(operation).is_ok();
        if !keep {
            lost.insert(id.clone());
        }
        keep
    });
    account
        .attachment_move_preparations
        .retain(|id, preparation| {
            let keep = reader
                .check_attachment_move_preparation(preparation, false)
                .is_ok();
            if !keep {
                lost.insert(id.clone());
            }
            keep
        });
    account
        .receipts
        .retain(|_, receipt| reader.check_receipt(receipt).is_ok());
    if account.validate_rotation_attempts().is_err() {
        account.rotation_attempts.clear();
        account
            .receipts
            .retain(|_, receipt| !receipt.kind.is_rotation());
        account.operations.retain(|id, operation| {
            if operation.kind.is_rotation() {
                lost.insert(id.clone());
            }
            !operation.kind.is_rotation()
        });
    }
    let (operations, receipts) = (&account.operations, &account.receipts);
    account.share_capabilities.retain(|id, capability| {
        validate_share_capability_fields(capability, &reader.account_id).is_ok()
            && share_capability_binding_matches(
                capability.result.as_ref(),
                operations.get(id).map(|operation| operation.kind),
                receipts.get(id),
            )
    });
    let capabilities = &account.share_capabilities;
    account.operations.retain(|id, operation| {
        let keep = operation.kind != OperationKind::CreateShare || capabilities.contains_key(id);
        if !keep {
            lost.insert(id.clone());
        }
        keep
    });
    let reader = account.clone();
    account.items.retain(|_, overlay| {
        !lost.contains(&overlay.operation_id) && reader.check_stored_overlay(overlay).is_ok()
    });
}
