//! Changes that the Server refused. They stay on this Device until the person decides about them.
use super::reseal::decrypt_overlay;
use super::shown_items::imported_overlays;
use super::vault_key::{unwrap_vault_key, VaultKeyMaterial};
use super::versions::{current_content, with_the_rest_of};
use super::*;
use super::{
    create::{prepare_create_as, ExistingItemIntent},
    import::prepare_import_as,
};
use crate::{
    replica::{ItemOverlay, RejectionCode},
    ImportItemDraft, UnsavedChange, UnsavedItem,
};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

/// In the order in which the person made them. Nothing about a hidden Vault is among them.
pub(super) fn unsaved_changes(
    state: &AccountState,
    material: &VaultKeyMaterial,
) -> Vec<UnsavedChange> {
    let mut refused: Vec<_> = state.undecided().collect();
    refused.sort_by_key(|operation| operation.position);
    refused
        .into_iter()
        .map(|operation| unsaved_change(state, material, operation))
        .collect()
}

impl Runtime {
    /// The person lets a refused change go. Work that still waits to be sent is never given up this way.
    pub(super) async fn dismiss_unsaved_change(
        &self,
        account_id: AccountId,
        operation_id: String,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let _storage = self.storage_of(&account_id).await?;
        let session = self.session(&account_id)?;
        self.change_account(&session.scope, |state| {
            end_waiting_for_a_key(state, &operation_id);
            if state
                .waiting()
                .any(|operation| operation.answers_for(&operation_id))
            {
                return Err(RuntimeError::new(
                    RuntimeErrorCode::InvariantViolation,
                    "this change still waits to be sent",
                ));
            }
            let mut unsaved = state.operations.values();
            let unsaved = unsaved.find(|operation| operation.answers_for(&operation_id));
            let Some(unsaved) = unsaved.cloned() else {
                return Ok(());
            };
            // The person cannot see it any more, so they do not know what they let go.
            if state.is_hidden(&unsaved) {
                return Err(no_such_change());
            }
            state.operations.remove(&unsaved.operation_id);
            Ok(())
        })
        .await?;
        Ok(RuntimeResponse::UnsavedChangeDismissed {
            account_id,
            operation_id,
        })
    }

    /// The refused change goes in the same step that accepts the new one, so its content is never in
    /// two places and never in none.
    pub(super) async fn save_unsaved_change(
        &self,
        account_id: AccountId,
        operation_id: String,
        vault_id: String,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let work = self
            .accept_work(&account_id, &cancellation, |state, session, now| {
                let material = &session.keys;
                end_waiting_for_a_key(state, &operation_id);
                let refused = state
                    .operations
                    .values()
                    .find(|it| it.rejected.is_some() && it.answers_for(&operation_id))
                    .filter(|it| it.has_content() && !state.is_hidden(it))
                    .cloned()
                    .ok_or_else(no_such_change)?;
                let drafts = refused_drafts(state, material, &refused)?;
                let ids = ids_for(state, &refused);
                let new = prepare_new_items(state, material, &vault_id, (&drafts[..], ids), now)?;
                state.operations.remove(&refused.operation_id);
                Ok(new)
            })
            .await?;
        Ok(RuntimeResponse::ImportBatchAccepted {
            operation_id: work.operation_id,
            vault_id,
            item_ids: work.value,
            replica_revision: work.replica_revision,
        })
    }

    /// Gives the Server everything back that it has lost. Each Item goes to its place and keeps its ID,
    /// so that several Devices that do this bring back one and not several. `vault_id` is for those whose
    /// own Vault is gone or takes nothing now. If somebody has changed an Item since then, both versions
    /// count, and it becomes a question like any other.
    pub(super) async fn save_newer_items(
        &self,
        account_id: AccountId,
        vault_id: Option<String>,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let _storage = self.storage_of(&account_id).await?;
        let session = self.session(&account_id)?;
        let now = super::create::rfc3339(self.clock.now_ms()?)?;
        let counted = self.change_account(&session.scope, |state| {
            let newer = state.unsaved();
            let newer = newer.filter(|it| it.rejected == Some(RejectionCode::ServerIsOlder));
            let mut newer: Vec<_> = newer.cloned().collect();
            newer.sort_by_key(|operation| operation.position);
            let (mut saved, mut left) = (0, 0);
            for operation in newer {
                if has_changed_since(state, &operation) {
                    let known = state.operations.get_mut(&operation.operation_id);
                    let question = Arc::make_mut(known.expect("it was listed just now"));
                    question.rejected = Some(RejectionCode::ItemVersionConflict);
                    continue;
                }
                let other = vault_id.as_deref();
                // An Import is one change and many Items.
                let items = overlays_of(state, &operation).len() as u32;
                match self.save_again(state, &session.keys, &operation, other, &now) {
                    Ok(()) => saved += items,
                    Err(_) => left += items,
                }
            }
            Ok((saved, left))
        });
        let (saved, left) = counted.await?;
        self.wake_workers();
        Ok(RuntimeResponse::NewerItemsSaved { saved, left })
    }

    /// Either everything that the change contains is accepted, or it stays as it was.
    fn save_again(
        &self,
        state: &mut AccountState,
        material: &VaultKeyMaterial,
        operation: &OperationRecord,
        other_vault: Option<&str>,
        now: &str,
    ) -> Result<(), RuntimeError> {
        let mut changed = state.clone();
        let key = vault_key_of(state, material, operation);
        let key = key.as_ref().map(|key| key.as_slice());
        for (item_id, overlay) in overlays_of(state, operation) {
            let own = decrypt_overlay(state, material, key, operation, &item_id, &overlay)?;
            let current = changed.current_item(&item_id).map(|(item, _)| item);
            if current.is_some() && operation.target.item_id().is_none() {
                // It is there, and only others of its Import are lost.
                continue;
            }
            if let Some(item) = current.filter(|item| item.deleted_at.is_none()) {
                if item.vault_id == operation.vault_id() {
                    let theirs = current_content(&changed, material, &item_id)?;
                    let content = (with_the_rest_of(own, &theirs, now), &theirs);
                    self.store_content(&mut changed, material, &item_id, content, now)?;
                    continue;
                }
                // It leaves the other Vault and takes nothing along that somebody wrote there.
                let change = in_its_place(operation, other_vault, |vault_id| {
                    let content = Box::new(own.clone());
                    let intent = match item.vault_id == vault_id {
                        true => ExistingItemIntent::PrivateUpdate { draft: content },
                        false => ExistingItemIntent::Move {
                            target_vault_id: vault_id.to_owned(),
                            content: Some(content),
                        },
                    };
                    self.prepare_existing_item_operation(&changed, material, &item_id, intent, now)
                })?;
                device_notes::follow_item(&mut changed, material, &item_id, change.vault_id());
                changed.accept(change)?;
                continue;
            }
            // One in the Trash still has the ID.
            let item_id = match changed.item(&item_id) {
                Some(_) => bittery_crypto_core::generate_uuid(),
                None => item_id,
            };
            let creation = in_its_place(operation, other_vault, |vault_id| {
                let place = (vault_id, item_id.clone());
                prepare_create_as(&changed, material, place, &own, now)
            })?;
            changed.accept(creation)?;
        }
        changed.operations.remove(&operation.operation_id);
        *state = changed;
        Ok(())
    }
}

/// In the Vault where it was. The other one is only for what no longer has a place there.
fn in_its_place(
    lost: &OperationRecord,
    other_vault: Option<&str>,
    make: impl Fn(&str) -> Result<OperationRecord, RuntimeError>,
) -> Result<OperationRecord, RuntimeError> {
    match (make(lost.vault_id()), other_vault) {
        // Its own Vault is there and only waits for the person.
        (Err(error), _) if error.code == RuntimeErrorCode::VaultKeyUnconfirmed => Err(error),
        (Err(_), Some(other)) => make(other),
        (made, _) => made,
    }
}

/// Whether somebody may have written something else in the Item that was lost. Only two times of the Server
/// say which one is later. What this Device has sent has a time of its own clock, and so has what waits.
fn has_changed_since(state: &AccountState, operation: &OperationRecord) -> bool {
    let (Some(item_id), Some(lost)) = (operation.target.item_id(), &operation.overlay) else {
        return false;
    };
    let was_sent = !operation.request.path.is_empty();
    let read = |time: &str| OffsetDateTime::parse(time, &Rfc3339).ok();
    let item = state.item(item_id);
    state.waiting_change_of(item_id).is_some()
        || item.is_some_and(|item| was_sent || read(&item.updated_at) > read(&lost.updated_at))
}

/// The person decides about a change that waits for a key. What they did to the same Item afterwards
/// builds on it and goes the same way.
fn end_waiting_for_a_key(state: &mut AccountState, operation_id: &str) {
    let is_it =
        |it: &&Arc<OperationRecord>| it.answers_for(operation_id) && state.waits_for_a_key(it);
    let waiting = state.waiting().find(is_it).cloned();
    if let Some(operation_id) = waiting.map(|it| it.operation_id.clone()) {
        state.refuse(&operation_id, RejectionCode::VaultKeyUnconfirmed);
    }
}

pub(super) fn no_such_change() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthorityMissing,
        "there is no such change to decide about",
    )
}

/// Everything that the person wrote with this change.
fn refused_drafts(
    state: &AccountState,
    material: &VaultKeyMaterial,
    refused: &OperationRecord,
) -> Result<Vec<ImportItemDraft>, RuntimeError> {
    let key = vault_key_of(state, material, refused);
    let imported = refused.imported().map_or(Vec::new(), |body| body.items);
    let starred = |item_id: &str| {
        imported
            .iter()
            .any(|it| it.item_id == item_id && it.favorite)
    };
    overlays_of(state, refused)
        .into_iter()
        .map(|(item_id, overlay)| {
            let key = key.as_ref().map(|key| key.as_slice());
            Ok(ImportItemDraft {
                sealed_passkeys: None,
                draft: decrypt_overlay(state, material, key, refused, &item_id, &overlay)?,
                favorite: starred(&item_id),
            })
        })
        .collect()
}

/// What the Server does not have any more keeps its ID. The other Devices know it by that, and one of them
/// may bring it back as well.
fn ids_for(state: &AccountState, refused: &OperationRecord) -> Vec<String> {
    let is_missing = matches!(
        refused.rejected,
        Some(RejectionCode::ServerIsOlder | RejectionCode::ItemNotFound)
    );
    let overlays = overlays_of(state, refused).into_iter();
    let ids: Vec<_> = overlays.map(|(item_id, _)| item_id).collect();
    if is_missing && ids.iter().all(|id| state.current_item(id).is_none()) {
        return ids;
    }
    let new = ids.iter().map(|_| bittery_crypto_core::generate_uuid());
    new.collect()
}

/// One Item is in the list at once, like any other new one. Several are an Import.
fn prepare_new_items(
    state: &AccountState,
    material: &VaultKeyMaterial,
    vault_id: &str,
    (drafts, ids): (&[ImportItemDraft], Vec<String>),
    now: &str,
) -> Result<(OperationRecord, Vec<String>), RuntimeError> {
    let ([only], [id]) = (drafts, &ids[..]) else {
        return prepare_import_as(state, material, vault_id, (drafts, ids), now);
    };
    let place = (vault_id, id.clone());
    let creation = prepare_create_as(state, material, place, &only.draft, now)?;
    Ok((creation, ids))
}

fn vault_key_of(
    state: &AccountState,
    material: &VaultKeyMaterial,
    operation: &OperationRecord,
) -> Option<Zeroizing<Vec<u8>>> {
    let vault = state.vault(operation.vault_id())?;
    unwrap_vault_key(vault, &state.user_id, material).ok()
}

fn overlays_of(state: &AccountState, operation: &OperationRecord) -> Vec<(String, ItemOverlay)> {
    match (operation.target.item_id(), &operation.overlay) {
        (Some(item_id), Some(overlay)) => vec![(item_id.to_owned(), overlay.clone())],
        _ => imported_overlays(operation, &state.user_id),
    }
}

fn unsaved_change(
    state: &AccountState,
    material: &VaultKeyMaterial,
    operation: &OperationRecord,
) -> UnsavedChange {
    let key = vault_key_of(state, material, operation);
    let overlays = overlays_of(state, operation);
    let item = |(item_id, overlay): (String, ItemOverlay)| {
        let key = key.as_ref().map(|key| key.as_slice());
        let content = decrypt_overlay(state, material, key, operation, &item_id, &overlay);
        UnsavedItem {
            title: content.ok().map(|content| content.title().to_owned()),
            item_id,
        }
    };
    let shown = shown_operation(operation);
    UnsavedChange {
        operation_id: shown.operation_id,
        kind: shown.kind,
        vault_id: operation.vault_id().to_owned(),
        accepted_at: operation.accepted_at.clone(),
        rejection_code: spelled(
            operation
                .rejected
                .unwrap_or(RejectionCode::VaultKeyUnconfirmed),
        ),
        has_content: operation.has_content(),
        items: overlays.into_iter().map(item).collect(),
        is_question: super::versions::is_question(state, operation),
    }
}
