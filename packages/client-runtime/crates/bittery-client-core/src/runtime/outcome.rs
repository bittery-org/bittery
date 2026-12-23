//! What an answer of the Server means for accepted work.
//!
//! A status code is never a decision. Only an outcome that belongs to this Operation ends it, and
//! then one change stores everything that follows from it.
use super::changes::AccountScope;
use super::sync::take_item;
use super::*;
use crate::{
    platform_storage::CurrentSessionDocument,
    replica::{OperationKind, OperationSchedulingState, RejectionCode, ResourceRef},
    server_contract::{
        CreateVaultOperationResult, ImportItemsOperationResult, ItemOperationResult,
        OperationOutcome as WireOutcome, VaultMutationOperationResult,
    },
};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    Applied,
    Rejected(RejectionCode),
}

/// What one answer was worth.
pub(super) enum SemanticAnswer {
    Decided(Outcome),
    /// Nothing was decided yet. The identical bytes still have to be sent.
    Undecided,
    /// No usable answer. The same bytes go again later.
    Transient,
    ReauthenticationRequired,
    /// The Server knows this Operation ID for other bytes. Nothing here may guess which ones.
    IdentityReused,
}

/// One renewal of the Session for every exchange that belongs together.
#[derive(Default)]
pub(super) struct OutcomeResolutionAuthBudget {
    renewal_consumed: bool,
}

impl OutcomeResolutionAuthBudget {
    pub(super) fn consume_renewal(&mut self) -> bool {
        !std::mem::replace(&mut self.renewal_consumed, true)
    }
}

impl Runtime {
    /// Stores what one decision means. An error leaves the work as it was, and it is sent again.
    pub(super) async fn complete_operation(
        &self,
        scope: &AccountScope,
        operation: &OperationRecord,
        outcome: Outcome,
        http: &AuthHttpClient<'_>,
        session: &mut CurrentSessionDocument,
        renewal: &mut OutcomeResolutionAuthBudget,
    ) -> Result<(), RuntimeError> {
        let account_id = &scope.account_id;
        let operation_id = &operation.operation_id;
        let is_superseded = outcome == Outcome::Rejected(RejectionCode::VaultKeySuperseded)
            && operation.sealed_under.is_some();
        // Nothing of a refused creation ever existed, so there is nothing to look at.
        let changes_an_item = match outcome {
            Outcome::Applied => true,
            Outcome::Rejected(_) => operation.kind != OperationKind::CreateItem && !is_superseded,
        };
        let item_id = operation.target.item_id().filter(|_| changes_an_item);
        let fetched = match item_id {
            Some(item_id) => Some(
                self.fetch_item(account_id, http, session, renewal, item_id)
                    .await?
                    .ok_or_else(|| {
                        RuntimeError::new(
                            RuntimeErrorCode::RetryableTransport,
                            "the changed Item could not be read",
                        )
                    })?,
            ),
            None => None,
        };
        let material = self.copy_live_vault_key_material(account_id, &scope.incarnation);
        let needs_refresh = self
            .change_account(scope, |state| {
                if state.operation(operation_id).is_none() {
                    return Ok(state.needs_refresh);
                }
                if let (Some(item_id), Some(fetched)) = (item_id, &fetched) {
                    take_item(state, material.as_ref(), item_id, fetched);
                }
                match outcome {
                    Outcome::Applied => {
                        let created = operation.created_vault();
                        if let Some(vault) = created.filter(|_| !state.is_hidden(operation)) {
                            let row = state.vaults.entry(vault.id.clone());
                            row.or_insert_with(|| Arc::new(vault));
                        }
                        state.operations.remove(operation_id);
                        state.needs_refresh |= item_id.is_none();
                    }
                    Outcome::Rejected(_) if is_superseded => {
                        state.change_waiting(operation_id, |operation| {
                            operation.superseded = true;
                            operation.scheduling = OperationSchedulingState::default();
                        });
                        self.seal_waiting_work_again(state, material.as_ref());
                        state.needs_refresh |= state
                            .operation(operation_id)
                            .is_some_and(|operation| operation.rejected.is_none());
                    }
                    Outcome::Rejected(code) => {
                        let is_repeated =
                            matches!(
                                code,
                                RejectionCode::ItemVersionConflict
                                    | RejectionCode::AttachmentStateConflict
                            ) && self.repeat_changed_move(state, operation, material.as_ref());
                        if !is_repeated {
                            state.change_waiting(operation_id, |operation| {
                                operation.rejected = Some(code);
                            });
                        }
                        state.needs_refresh |= matches!(
                            operation.kind,
                            OperationKind::UpdateVault | OperationKind::DeleteVault
                        );
                    }
                }
                Ok(state.needs_refresh)
            })
            .await?;
        if needs_refresh {
            self.live_sync_wake.notify_waiters();
        }
        Ok(())
    }

    /// The Server answered this Operation ID for other bytes. The Account stops, because nothing
    /// says which change that answer is about.
    pub(super) async fn stop_account(&self, scope: &AccountScope) -> Result<(), RuntimeError> {
        self.change_account(scope, |state| {
            state.failure = Some(RuntimeErrorCode::InvariantViolation);
            Ok(())
        })
        .await
    }

    /// Asks what the Server already decided. It names no bytes, so a decision has to be proved by
    /// sending the same request again.
    pub(super) async fn lookup_operation_outcome(
        &self,
        account_id: &AccountId,
        operation: &OperationRecord,
        http: &AuthHttpClient<'_>,
        session: &mut CurrentSessionDocument,
        renewal: &mut OutcomeResolutionAuthBudget,
    ) -> SemanticAnswer {
        let operation_id = operation.operation_id.as_str();
        let answer = self
            .with_renewal(account_id, http, session, renewal, |token| async move {
                http.fetch_operation_outcome(&token, operation_id, RequestCancellation::new())
                    .await
            })
            .await;
        match answer {
            Ok(Some(Some(outcome))) => read_outcome(operation, outcome),
            Ok(Some(None)) => SemanticAnswer::Undecided,
            Ok(None) => SemanticAnswer::Transient,
            Err(error) if error.code == RuntimeErrorCode::AuthenticationRequired => {
                SemanticAnswer::ReauthenticationRequired
            }
            Err(_) => SemanticAnswer::Transient,
        }
    }
}

pub(super) fn read_dispatch_answer(
    operation: &OperationRecord,
    status: u16,
    body: &[u8],
) -> SemanticAnswer {
    match status {
        200 => match serde_json::from_slice::<WireOutcome>(body) {
            Ok(outcome) => read_outcome(operation, outcome),
            Err(_) => SemanticAnswer::Transient,
        },
        422 if is_reused_operation_id(body) => SemanticAnswer::IdentityReused,
        _ => SemanticAnswer::Transient,
    }
}

/// The Server's one structured way of saying "this Operation ID belongs to other bytes".
fn is_reused_operation_id(body: &[u8]) -> bool {
    serde_json::from_slice::<serde_json::Value>(body)
        .is_ok_and(|problem| problem["code"] == "OPERATION_ID_REUSED")
}

/// An outcome of another kind, or about something else, is not the answer to this Operation.
fn read_outcome(operation: &OperationRecord, outcome: WireOutcome) -> SemanticAnswer {
    use OperationKind as Kind;
    let about_item = |result| match result {
        ItemOperationResult::Applied { item_id, .. } => {
            (Some(item_id.as_str()) == operation.target.item_id()).then_some(Ok(Outcome::Applied))
        }
        ItemOperationResult::Rejected { code, .. } => Some(rejected(code)),
    };
    let about_vault = |vault_id: &str| {
        let is_same = vault_id == operation.vault_id();
        (is_same && !matches!(operation.target, ResourceRef::Item { .. }))
            .then_some(Ok(Outcome::Applied))
    };
    let vault_change = |result| match result {
        VaultMutationOperationResult::Applied { vault_id } => about_vault(&vault_id),
        VaultMutationOperationResult::Rejected { code } => Some(rejected(code)),
    };
    let (operation_id, kind, result) = match outcome {
        WireOutcome::CreateItem {
            operation_id,
            result,
        } => (operation_id, Kind::CreateItem, about_item(result)),
        WireOutcome::UpdateItem {
            operation_id,
            result,
        } => (operation_id, Kind::UpdateItem, about_item(result)),
        WireOutcome::SetItemFavorite {
            operation_id,
            result,
        } => (operation_id, Kind::SetItemFavorite, about_item(result)),
        WireOutcome::TrashItem {
            operation_id,
            result,
        } => (operation_id, Kind::TrashItem, about_item(result)),
        WireOutcome::RestoreItem {
            operation_id,
            result,
        } => (operation_id, Kind::RestoreItem, about_item(result)),
        WireOutcome::MoveItem {
            operation_id,
            result,
        } => (operation_id, Kind::MoveItem, about_item(result)),
        WireOutcome::PermanentlyDeleteItem {
            operation_id,
            result,
        } => (
            operation_id,
            Kind::PermanentlyDeleteItem,
            about_item(result),
        ),
        // A share link is never accepted work of this Device.
        WireOutcome::CreateShare { .. } => return SemanticAnswer::IdentityReused,
        WireOutcome::UpdateVault {
            operation_id,
            result,
        } => (operation_id, Kind::UpdateVault, vault_change(result)),
        WireOutcome::DeleteVault {
            operation_id,
            result,
        } => (operation_id, Kind::DeleteVault, vault_change(result)),
        WireOutcome::CreateVault {
            operation_id,
            result,
        } => {
            let result = match result {
                CreateVaultOperationResult::Applied { vault_id } => about_vault(&vault_id),
                CreateVaultOperationResult::Rejected { code } => Some(rejected(code)),
            };
            (operation_id, Kind::CreateVault, result)
        }
        WireOutcome::ImportItems {
            operation_id,
            result,
        } => {
            let result = match result {
                ImportItemsOperationResult::Applied {
                    vault_id,
                    imported_count,
                } => about_vault(&vault_id).filter(|_| {
                    let sent = operation.imported().map(|body| body.items.len());
                    sent == usize::try_from(imported_count).ok()
                }),
                ImportItemsOperationResult::Rejected { code } => Some(rejected(code)),
            };
            (operation_id, Kind::ImportItems, result)
        }
    };
    if operation_id != operation.operation_id || kind != operation.kind {
        return SemanticAnswer::IdentityReused;
    }
    match result {
        Some(Ok(outcome)) => SemanticAnswer::Decided(outcome),
        Some(Err(())) => SemanticAnswer::Transient,
        None => SemanticAnswer::IdentityReused,
    }
}

/// The Server has one set of codes per kind of work. Here they are one set in the same spelling.
fn rejected(code: impl Serialize) -> Result<Outcome, ()> {
    serde_json::to_value(code)
        .and_then(serde_json::from_value)
        .map(Outcome::Rejected)
        .map_err(|_| ())
}
