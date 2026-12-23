//! Work whose Vault key was replaced before it reached the Server.
//!
//! The Server refuses such work once and for good. It stays accepted here until it is sealed again
//! under the current key, or until it turns out that the new key cannot be confirmed.
use super::*;

/// The key of the Vault that accepted content is sealed under, wrapped for this Account's own public
/// key. It opens the content whatever happens to the Vault, and it survives a password change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SealedUnder {
    pub key_version: i32,
    pub encrypted_vault_key: String,
}

impl OperationOutcomeResult {
    pub(crate) fn is_vault_key_superseded(&self) -> bool {
        matches!(
            self,
            Self::Rejected {
                code: OperationRejectionCode::VaultKeySuperseded
            } | Self::ImportRejected {
                code: ImportItemsOperationRejectionCode::VaultKeySuperseded
            }
        )
    }
}

pub(super) fn check_sealed_under(operation: &OperationRecord) -> Result<(), RuntimeError> {
    match &operation.sealed_under {
        Some(sealed) if sealed.key_version < 1 || sealed.encrypted_vault_key.is_empty() => {
            Err(replica_invariant("Operation names an invalid sealing key"))
        }
        _ => Ok(()),
    }
}

impl AccountReplica {
    /// The authority this Device holds is outdated. It stays readable until a refresh replaces it.
    pub(super) fn require_refresh(&mut self) -> Result<(), RuntimeError> {
        self.bootstrap.abandon_staging_authority()?;
        self.bootstrap.state = if self.bootstrap.active_generation.is_some() {
            ReplicaState::RefreshRequired
        } else {
            ReplicaState::Cold
        };
        Ok(())
    }

    pub(super) fn supersede_operation(
        &mut self,
        outcome: &ObservedOutcome,
    ) -> Result<(), RuntimeError> {
        self.operation_for(outcome)?;
        let operation = self
            .operations
            .get_mut(&outcome.operation_id)
            .filter(|operation| {
                operation.sealed_under.is_some() && outcome.result.is_vault_key_superseded()
            })
            .ok_or_else(|| replica_invariant("this work cannot be sealed again"))?;
        operation.superseded = true;
        operation.scheduling = OperationSchedulingState::default();
        self.require_refresh()?;
        self.bootstrap.validate()
    }

    /// The same work under another key. Only what the key changes may differ, and the hosts keep
    /// following the identity they were given.
    pub(super) fn replace_sealed_operation(
        &mut self,
        operation_id: &str,
        operation: OperationRecord,
        overlay: Option<ReplicaItemRecord>,
    ) -> Result<(), RuntimeError> {
        let refused = self
            .operations
            .remove(operation_id)
            .ok_or_else(|| replica_invariant("cannot seal an unknown Operation again"))?;
        let versions = [&refused, &operation]
            .map(|work| work.sealed_under.as_ref().map(|sealed| sealed.key_version));
        // A Vault that does not exist yet has only its first key. That key is wrapped again.
        let newer_key = match operation.kind {
            OperationKind::CreateVault => versions[1].is_some() && versions[0] == versions[1],
            _ => refused.superseded && versions[1] > versions[0],
        };
        let accepted_as = refused
            .accepted_as
            .as_ref()
            .unwrap_or(&refused.operation_id);
        if !newer_key
            || operation.superseded
            || operation.kind != refused.kind
            || operation.target != refused.target
            || operation.accepted_item_category != refused.accepted_item_category
            || operation.request.method != refused.request.method
            || operation.request.path != refused.request.path
            // A Move is repeated for the Item as it is now, which may have changed.
            || (operation.kind != OperationKind::MoveItem
                && operation.request.headers != refused.request.headers)
            || operation.accepted_as.as_ref() != Some(accepted_as)
            || self.receipts.contains_key(&operation.operation_id)
        {
            return Err(replica_invariant(
                "sealing work again cannot change what was accepted",
            ));
        }
        self.items
            .retain(|_, item| item.operation_id != refused.operation_id);
        self.apply(PlanMutation::AcceptOperation(operation))?;
        match overlay {
            Some(overlay) => self.apply(PlanMutation::PutOptimisticItem(overlay)),
            None => Ok(()),
        }
    }

    /// Ends refused work without losing what it says: a failed overlay keeps each Item visible.
    pub(super) fn keep_unsaved_work(
        &mut self,
        operation_id: &str,
        overlays: Vec<ReplicaItemRecord>,
    ) -> Result<(), RuntimeError> {
        let operation = self
            .operations
            .get(operation_id)
            .filter(|operation| operation.superseded)
            .cloned()
            .ok_or_else(|| replica_invariant("this work was not refused for its key"))?;
        let result = match operation.kind {
            OperationKind::ImportItems => OperationOutcomeResult::ImportRejected {
                code: ImportItemsOperationRejectionCode::VaultKeySuperseded,
            },
            _ => OperationOutcomeResult::Rejected {
                code: OperationRejectionCode::VaultKeySuperseded,
            },
        };
        self.retain_receipt(
            &operation,
            &ObservedOutcome {
                operation_id: operation.operation_id.clone(),
                request_fingerprint: operation.request_fingerprint,
                result,
            },
        )?;
        self.operations.remove(operation_id);
        if operation.kind == OperationKind::MoveItem {
            // Nothing was written. The Item is still in the Vault it should have left.
            self.items
                .retain(|_, item| item.operation_id != operation.operation_id);
        }
        for overlay in overlays {
            if self.items.contains_key(&overlay.item_id) {
                return Err(replica_invariant("unsaved work would hide another change"));
            }
            self.apply(PlanMutation::PutOptimisticItem(overlay))?;
        }
        Ok(())
    }
}
