//! Sending accepted work, and what the answer means for it.
//!
//! A status code alone is never a decision. An outcome of the Server is, and so is its own refusal of
//! the request. Then one change stores everything that follows from it.
use super::failure::{react, About, Reaction};
use super::sync::{take_item, FetchedItem};
use super::worker::Link;
use super::*;
use crate::{
    auth_http::Failure,
    replica::{OperationKind, RejectionCode, ResourceRef},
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

impl Runtime {
    /// Sends one change and stores what the Server decided. After a failure the same bytes go again,
    /// and the Server answers them the same way for ever, so a lost reply never repeats an effect.
    pub(super) async fn send(
        &self,
        link: &Link<'_>,
        operation: &OperationRecord,
    ) -> Result<(), Failure> {
        if operation.superseded {
            return self.seal_again_now(link, operation).await;
        }
        let token = self.token(link).await?;
        let (id, request) = (&operation.operation_id, &operation.request);
        let answer = link
            .http
            .dispatch_operation(&token, id, request, link.cancellation.clone())
            .await;
        let outcome = match answer {
            Ok(outcome) => read_outcome(operation, outcome),
            Err(failure) => match react(&failure, About::Operation) {
                Reaction::Reject(code) => self
                    .earlier_outcome(link, operation, &failure)
                    .await?
                    .unwrap_or(Outcome::Rejected(code)),
                _ => return Err(failure),
            },
        };
        self.complete_operation(link, operation, outcome).await
    }

    /// The Server refuses somebody who lost the access before it looks at the Operation. An earlier
    /// attempt may have been decided all the same.
    async fn earlier_outcome(
        &self,
        link: &Link<'_>,
        operation: &OperationRecord,
        failure: &Failure,
    ) -> Result<Option<Outcome>, Failure> {
        if !matches!(failure, Failure::Refused { status, .. } if [403, 404].contains(status)) {
            return Ok(None);
        }
        let token = self.token(link).await?;
        let id = &operation.operation_id;
        let outcome = link
            .http
            .fetch_operation_outcome(&token, id, link.cancellation.clone())
            .await?;
        Ok(outcome.map(|outcome| read_outcome(operation, outcome)))
    }

    /// Stores what one decision means. An error leaves the work as it was, and it is sent again.
    async fn complete_operation(
        &self,
        link: &Link<'_>,
        operation: &OperationRecord,
        outcome: Outcome,
    ) -> Result<(), Failure> {
        let account_id = &link.scope.account_id;
        let operation_id = &operation.operation_id;
        let is_new_vault = operation.kind == OperationKind::CreateVault;
        if outcome == Outcome::Applied && operation.target.item_id().is_none() && !is_new_vault {
            let vaults = match operation.kind {
                OperationKind::UpdateVault => Some(self.fetch_vaults(link).await?),
                _ => None,
            };
            self.change_account(&link.scope, |state| {
                match &vaults {
                    Some(vaults) if state.has_vaults(vaults) => {
                        let vault_id = operation.vault_id();
                        let known = state.vaults.get(vault_id).cloned();
                        state.replace_vaults(vaults.clone());
                        if state.vaults.get(vault_id) != known.as_ref() {
                            state.unread.insert(vault_id.to_owned());
                        }
                        state.end_applied(operation_id);
                    }
                    _ => {
                        state.needs_refresh |= state
                            .change_waiting(operation_id, |operation| operation.applied = true);
                    }
                }
                Ok(())
            })
            .await?;
            return Ok(());
        }
        let is_superseded = outcome == Outcome::Rejected(RejectionCode::VaultKeySuperseded)
            && operation.sealed_under.is_some();
        // Nothing of a refused creation ever existed, so there is nothing to look at.
        let changes_an_item = match outcome {
            Outcome::Applied => true,
            Outcome::Rejected(_) => operation.kind != OperationKind::CreateItem && !is_superseded,
        };
        let item_id = operation.target.item_id().filter(|_| changes_an_item);
        loop {
            let before = self.require_snapshot(account_id)?;
            let fetched = match item_id {
                Some(item_id) => self.fetch_item(link, item_id).await?,
                None => FetchedItem::Gone,
            };
            let session = self.opened(account_id);
            let keys = session.as_ref().map(|session| &session.keys);
            let is_stored = self
                .change_account(&link.scope, |state| {
                    if state.operation(operation_id).is_none() {
                        return Ok(true);
                    }
                    let mut is_here = true;
                    if let Some(item_id) = item_id {
                        // Another tab may know something newer by now, such as that the Item is gone for good.
                        // Its Cursor is past that, so nobody would correct an older answer again.
                        if state.cursor != before.cursor
                            || state.item(item_id) != before.item(item_id)
                        {
                            return Ok(false);
                        }
                        let known = state.items.get(item_id).cloned();
                        let is_gone = matches!(fetched, FetchedItem::Gone);
                        if is_gone && operation.kind != OperationKind::PermanentlyDeleteItem {
                            // Somebody has deleted it, or the Server was restored from a backup and has lost
                            // it. Only a refresh can tell, and this may be the last copy.
                            state.needs_refresh = true;
                            is_here = false;
                        } else if outcome == Outcome::Applied && lacks(&fetched, operation) {
                            // It says that it has taken the change, and still has an older content. The refresh
                            // keeps the change, and the person decides.
                            state.needs_refresh = true;
                            is_here = false;
                        } else {
                            is_here = take_item(state, keys, item_id, &fetched);
                        }
                        // After a lost reply the log may have brought it already.
                        if state.items.get(item_id) != known.as_ref() {
                            state.unread.insert(item_id.to_owned());
                        }
                    }
                    match outcome {
                        Outcome::Applied => {
                            // Everything about a new Vault was made here, so it is ready at once.
                            let created = operation.created_vault();
                            if let Some(vault) = created.filter(|_| !state.is_hidden(operation)) {
                                let row = state.vaults.entry(vault.id.clone());
                                row.or_insert_with(|| Arc::new(vault));
                            }
                            if is_here {
                                state.end_applied(operation_id);
                            } else {
                                // Until the refresh, the change itself is all that shows the new content.
                                state.change_waiting(operation_id, |it| it.applied = true);
                            }
                            state.needs_refresh |= is_new_vault;
                        }
                        Outcome::Rejected(_) if is_superseded => {
                            state.change_waiting(operation_id, |operation| {
                                operation.superseded = true
                            });
                            self.seal_waiting_work_again(state, keys);
                            state.needs_refresh |= state
                                .operation(operation_id)
                                .is_some_and(|operation| operation.rejected.is_none());
                        }
                        Outcome::Rejected(code) => {
                            let is_a_conflict = matches!(
                                code,
                                RejectionCode::ItemVersionConflict
                                    | RejectionCode::AttachmentStateConflict
                            );
                            if !(is_a_conflict && self.repeat_changed_move(state, operation, keys))
                            {
                                state.refuse(operation_id, code);
                                // Without the version that won there is nothing to compare with yet.
                                if is_here {
                                    self.settle_equal_versions(state, keys);
                                }
                            }
                            state.needs_refresh |= matches!(
                                operation.kind,
                                OperationKind::UpdateVault | OperationKind::DeleteVault
                            );
                        }
                    }
                    Ok(true)
                })
                .await?;
            if is_stored {
                return Ok(());
            }
        }
    }

    /// Seals refused work again after an unlock, when its refresh is long over.
    async fn seal_again_now(
        &self,
        link: &Link<'_>,
        operation: &OperationRecord,
    ) -> Result<(), Failure> {
        let account_id = &link.scope.account_id;
        let session = self.opened(account_id);
        let keys = session.as_ref().map(|session| &session.keys);
        let is_waiting = self
            .change_account(&link.scope, |state| {
                self.seal_waiting_work_again(state, keys);
                let is_waiting = state
                    .operation(&operation.operation_id)
                    .is_some_and(|operation| operation.superseded);
                // Refused for a newer key that this Device has not seen.
                state.needs_refresh |= is_waiting;
                Ok(is_waiting)
            })
            .await?;
        if is_waiting {
            // The delay keeps a Server that contradicts itself from starting one refresh after the
            // other.
            return Err(Failure::Local(RuntimeError::new(
                RuntimeErrorCode::VaultKeySuperseded,
                "the new Vault key is not here yet",
            )));
        }
        Ok(())
    }
}

/// An outcome of another kind, or about something else, means that the Operation ID is taken. Nothing
/// here may guess what for, so this change was not saved.
fn read_outcome(operation: &OperationRecord, outcome: WireOutcome) -> Outcome {
    use OperationKind as Kind;
    let about_item = |result| match result {
        ItemOperationResult::Applied { item_id, .. } => {
            (Some(item_id.as_str()) == operation.target.item_id()).then_some(Outcome::Applied)
        }
        ItemOperationResult::Rejected { code, .. } => Some(rejected(code)),
    };
    let about_vault = |vault_id: &str| {
        let is_same = vault_id == operation.vault_id();
        (is_same && !matches!(operation.target, ResourceRef::Item { .. }))
            .then_some(Outcome::Applied)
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
        WireOutcome::CreateShare { .. } => return Outcome::Rejected(RejectionCode::Refused),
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
    let is_about_this = operation_id == operation.operation_id && kind == operation.kind;
    result
        .filter(|_| is_about_this)
        .unwrap_or(Outcome::Rejected(RejectionCode::Refused))
}

/// The Server has one set of codes per kind of work. Here they are one set in the same spelling.
fn rejected(code: impl Serialize) -> Outcome {
    let code = serde_json::to_value(code).and_then(serde_json::from_value);
    Outcome::Rejected(code.unwrap_or(RejectionCode::Refused))
}

fn lacks(fetched: &FetchedItem, operation: &OperationRecord) -> bool {
    match (fetched, &operation.overlay) {
        (FetchedItem::Here(item), Some(own)) => {
            let (version, encryption_version) = (own.version, own.encryption_version);
            item.is_older_than(version, encryption_version)
                || operation.has_content()
                    && item.is_another_under(version, encryption_version, &own.encrypted_data)
        }
        _ => false,
    }
}
