//! The Items a person sees: what the Server confirmed, and on top of it what still waits.
use super::item_content::{
    decode_item_plaintext, decrypt_attachment_projections, open_sealed_item, SealedItem,
};
use super::reseal::decrypt_overlay;
use super::vault_key::{unwrap_vault_key, VaultKeyMaterial};
use super::*;
use crate::{
    protocol::{
        DuplicateSourceGuard, ItemDuplicateGuard, ItemEditGuard, PublicItemDraft, UnsavedMark,
    },
    replica::ItemOverlay,
};
use std::collections::BTreeMap;

/// The decrypted Items of an unlocked Account, and the state that they show.
#[derive(Clone, Default)]
pub(super) struct ShownItems {
    pub(super) state: Option<Arc<AccountState>>,
    pub(super) items: Vec<ItemProjection>,
    pub(super) unreadable: Vec<crate::UnreadableItem>,
    pub(super) unsaved: Vec<crate::UnsavedChange>,
}

type VaultKeys<'a> = HashMap<&'a str, Option<Zeroizing<Vec<u8>>>>;

/// One change on top of the confirmed Items.
struct ShownChange<'a> {
    item_id: String,
    operation: &'a Arc<OperationRecord>,
    overlay: std::borrow::Cow<'a, ItemOverlay>,
}

/// The changes in the list, by the identity of their entry. Of the changes that wait, the last one of
/// an Item takes its place. A change that was not saved has an entry of its own while the Item is still
/// there, because the person needs both to decide.
fn shown_changes(state: &AccountState) -> BTreeMap<String, ShownChange<'_>> {
    let mut changes: BTreeMap<String, ShownChange<'_>> = BTreeMap::new();
    let mut operations: Vec<_> = state
        .operations
        .values()
        .filter(|operation| operation.rejected.is_none() || operation.has_content())
        .filter(|operation| !state.is_hidden(operation))
        .collect();
    operations.sort_by_key(|operation| (operation.rejected.is_some(), operation.position));
    for operation in operations {
        let is_unsaved = operation.rejected.is_some();
        if let (Some(item_id), Some(overlay)) = (operation.target.item_id(), &operation.overlay) {
            let is_taken = changes.contains_key(item_id) || state.items.contains_key(item_id);
            let entry = if is_unsaved && is_taken {
                operation.given_id()
            } else {
                item_id
            };
            let change = ShownChange {
                item_id: item_id.to_owned(),
                operation,
                overlay: std::borrow::Cow::Borrowed(overlay),
            };
            changes.insert(entry.to_owned(), change);
        } else if is_unsaved {
            for (item_id, overlay) in imported_overlays(operation, &state.user_id) {
                let change = ShownChange {
                    item_id: item_id.clone(),
                    operation,
                    overlay: std::borrow::Cow::Owned(overlay),
                };
                changes.insert(item_id, change);
            }
        }
    }
    changes
}

/// The Items of a refused Import, each as it would have been created.
pub(super) fn imported_overlays(
    operation: &OperationRecord,
    user_id: &str,
) -> Vec<(String, ItemOverlay)> {
    let items = operation.imported().map_or(Vec::new(), |body| body.items);
    let overlay = |item: crate::wire::import::ImportRequestItem| {
        let overlay = ItemOverlay {
            category: item.category.into(),
            encrypted_data: item.encrypted_data,
            encryption_iv: item.encryption_iv,
            encryption_algorithm: item.encryption_algorithm,
            encryption_version: 1,
            encrypted_by_user_id: user_id.to_owned(),
            favorite: item.favorite,
            version: 1,
            created_at: operation.accepted_at.clone(),
            updated_at: operation.accepted_at.clone(),
            deleted_at: None,
            attachments: Vec::new(),
            permanently_deleted: false,
        };
        (item.item_id, overlay)
    };
    items.into_iter().map(overlay).collect()
}

impl Runtime {
    /// Decrypts what changed since the last time and puts it in place in one step.
    pub(super) fn decrypt_visible_items(&self, account_id: &AccountId) -> Result<(), RuntimeError> {
        let state = self.require_snapshot(account_id)?;
        if !self.shows_items_of(&state) {
            return Ok(());
        }
        let Some(material) = self.copy_live_vault_key_material(account_id, &state.incarnation)
        else {
            return Ok(());
        };
        let previous = self
            .unlocked_items
            .lock()
            .expect("unlocked projection lock poisoned")
            .get(account_id)
            .cloned()
            .unwrap_or_default();
        let has_lost_a_vault = previous.state.as_ref().is_some_and(|shown| {
            let mut shown = shown.vaults.keys();
            shown.any(|vault_id| !state.vaults.contains_key(vault_id))
        });
        let items = show(&state, &material, previous);
        #[cfg(test)]
        if let Some(hook) = self
            .before_plaintext_commit
            .lock()
            .expect("before plaintext commit hook lock poisoned")
            .clone()
        {
            hook();
        }
        let publication = self.publication.lock().expect("publication lock poisoned");
        let retirement_intent = self.account_access_retirement_intent(account_id);
        let pending_retirements = retirement_intent
            .lock()
            .expect("pending Account access retirement lock poisoned");
        // A Lock that started meanwhile has already removed the plaintext.
        if *pending_retirements > 0
            || !self.shows_items_of(&state)
            || self.require_snapshot(account_id)?.revision != state.revision
        {
            return Ok(());
        }
        self.unlocked_items
            .lock()
            .expect("unlocked projection lock poisoned")
            .insert(account_id.clone(), items);
        self.device_revision.fetch_add(1, Ordering::SeqCst);
        if has_lost_a_vault {
            // What is on its way to a host may still name it.
            let undelivered = self.invalidate_delivery(account_id);
            drop(pending_retirements);
            drop(publication);
            self.foreground_attachments.end_running_work(account_id);
            finish_generation_fence(undelivered);
        }
        Ok(())
    }

    fn shows_items_of(&self, state: &AccountState) -> bool {
        self.is_opened_as(state) && self.is_unlocked(&state.account_id)
    }

    #[cfg(test)]
    pub(crate) fn set_before_plaintext_commit_hook(
        &self,
        hook: Option<Arc<dyn Fn() + Send + Sync>>,
    ) {
        *self
            .before_plaintext_commit
            .lock()
            .expect("before plaintext commit hook lock poisoned") = hook;
    }
}

/// The content of one change that is in the list.
pub(super) fn open_shown_change(
    state: &AccountState,
    material: &VaultKeyMaterial,
    operation_id: &str,
    entry_id: &str,
) -> Option<crate::ItemDraft> {
    let changes = shown_changes(state);
    let change = changes.get(entry_id).filter(|change| {
        change.operation.operation_id == operation_id && !change.overlay.permanently_deleted
    })?;
    let mut keys = VaultKeys::new();
    let key = vault_key(&mut keys, state, material, change.operation.vault_id());
    let (operation, item_id) = (change.operation, &change.item_id);
    decrypt_overlay(material, key, operation, item_id, &change.overlay).ok()
}

fn show(
    state: &Arc<AccountState>,
    material: &VaultKeyMaterial,
    previous: ShownItems,
) -> ShownItems {
    let before = previous
        .state
        .filter(|before| before.vaults == state.vaults && before.user_id == state.user_id);
    let mut known: HashMap<String, ItemProjection> = match &before {
        Some(_) => previous
            .items
            .into_iter()
            .map(|item| (item.item_id.clone(), item))
            .collect(),
        None => HashMap::new(),
    };
    let changes = shown_changes(state);
    let changes_before = before.as_deref().map(shown_changes).unwrap_or_default();
    let mut keys = VaultKeys::new();
    let mut items = Vec::with_capacity(state.items.len() + changes.len());
    let mut unreadable = Vec::new();

    for (item_id, item) in &state.items {
        if changes.contains_key(item_id) {
            continue;
        }
        let is_unchanged = !changes_before.contains_key(item_id)
            && before
                .as_ref()
                .and_then(|before| before.items.get(item_id))
                .is_some_and(|before| Arc::ptr_eq(before, item));
        let shown = match known.remove(item_id).filter(|_| is_unchanged) {
            Some(shown) => Some(shown),
            None => show_confirmed(state, material, &mut keys, item),
        };
        // While a refresh is due, its key may only be older than the Item.
        if shown.is_none() && !state.needs_refresh {
            unreadable.push(crate::UnreadableItem {
                item_id: item_id.clone(),
                vault_id: item.vault_id.clone(),
            });
        }
        items.extend(shown);
    }
    for (entry_id, change) in &changes {
        if change.overlay.permanently_deleted {
            continue;
        }
        let is_unchanged = changes_before
            .get(entry_id)
            .is_some_and(|before| Arc::ptr_eq(before.operation, change.operation));
        let shown = match known.remove(entry_id).filter(|_| is_unchanged) {
            Some(shown) => Some(shown),
            None => show_change(state, material, &mut keys, entry_id, change),
        };
        items.extend(shown);
    }
    for item in &mut items {
        if let Some(guard) = &mut item.duplicate_source_guard {
            guard.replica_revision = state.revision;
            guard.lock_epoch = state.lock_epoch;
        }
        if let Some(guard) = &mut item.edit_guard {
            guard.lock_epoch = state.lock_epoch;
        }
    }
    items.sort_by(|left, right| left.item_id.cmp(&right.item_id));
    ShownItems {
        state: Some(state.clone()),
        items,
        unreadable,
        unsaved: super::unsaved_changes::unsaved_changes(state, material),
    }
}

/// Each Vault key is opened once, because a Member's is wrapped with RSA.
fn vault_key<'k, 'a>(
    keys: &'k mut VaultKeys<'a>,
    state: &'a AccountState,
    material: &VaultKeyMaterial,
    vault_id: &str,
) -> Option<&'k [u8]> {
    let (id, vault) = state.vaults.get_key_value(vault_id)?;
    let open = || {
        let key = unwrap_vault_key(vault, &state.user_id, material);
        key.ok().map(Zeroizing::new)
    };
    let key = keys.entry(id.as_str()).or_insert_with(open);
    key.as_ref().map(|key| key.as_slice())
}

fn show_confirmed<'a>(
    state: &'a AccountState,
    material: &VaultKeyMaterial,
    keys: &mut VaultKeys<'a>,
    item: &crate::replica::AuthorityItemRecord,
) -> Option<ItemProjection> {
    let key = vault_key(keys, state, material, &item.vault_id)?;
    let content = open_sealed_item(key, &SealedItem::from_authority(item)).ok()?;
    let data = decode_item_plaintext(&content, &item.category).ok()?;
    let account_id = &state.account_id;
    Some(ItemProjection {
        account_id: account_id.clone(),
        item_id: item.id.clone(),
        vault_id: item.vault_id.clone(),
        data: PublicItemDraft::from(&data),
        favorite: item.favorite,
        deleted_at: item.deleted_at.clone(),
        attachments: decrypt_attachment_projections(
            account_id,
            &item.vault_id,
            key,
            &item.attachments,
        ),
        created_at: item.created_at.clone(),
        updated_at: item.updated_at.clone(),
        status: ItemProjectionStatus::Authoritative,
        unsaved: None,
        edit_guard: Some(ItemEditGuard {
            account_id: account_id.clone(),
            incarnation: state.incarnation.clone(),
            lock_epoch: state.lock_epoch,
            item_id: item.id.clone(),
            vault_id: item.vault_id.clone(),
            item_version: item.version,
        }),
        duplicate_source_guard: Some(ItemDuplicateGuard {
            account_id: account_id.clone(),
            incarnation_id: state.incarnation.clone(),
            lock_epoch: state.lock_epoch,
            source_item_id: item.id.clone(),
            vault_id: item.vault_id.clone(),
            replica_revision: state.revision,
            source: DuplicateSourceGuard::Authoritative {
                item_version: item.version,
            },
        }),
    })
}

fn show_change<'a>(
    state: &'a AccountState,
    material: &VaultKeyMaterial,
    keys: &mut VaultKeys<'a>,
    entry_id: &str,
    change: &ShownChange<'_>,
) -> Option<ItemProjection> {
    let (operation, overlay) = (change.operation, &*change.overlay);
    let vault_id = operation.vault_id();
    state.vault(vault_id)?;
    let key = vault_key(keys, state, material, vault_id);
    let data = decrypt_overlay(material, key, operation, &change.item_id, overlay).ok()?;
    let account_id = &state.account_id;
    Some(ItemProjection {
        account_id: account_id.clone(),
        item_id: entry_id.to_owned(),
        vault_id: vault_id.to_owned(),
        data: PublicItemDraft::from(&data),
        favorite: overlay.favorite,
        deleted_at: overlay.deleted_at.clone(),
        attachments: key.map_or(Vec::new(), |key| {
            decrypt_attachment_projections(account_id, vault_id, key, &overlay.attachments)
        }),
        created_at: overlay.created_at.clone(),
        updated_at: overlay.updated_at.clone(),
        status: match operation.rejected {
            None => ItemProjectionStatus::Pending,
            Some(_) => ItemProjectionStatus::Failed,
        },
        unsaved: operation.rejected.map(|code| UnsavedMark {
            operation_id: operation.given_id().to_owned(),
            rejection_code: spelled(code),
        }),
        // Its version is the one that the Item reaches with this change, and the next one builds on it.
        edit_guard: operation.rejected.is_none().then(|| ItemEditGuard {
            account_id: account_id.clone(),
            incarnation: state.incarnation.clone(),
            lock_epoch: state.lock_epoch,
            item_id: change.item_id.clone(),
            vault_id: vault_id.to_owned(),
            item_version: overlay.version,
        }),
        duplicate_source_guard: Some(ItemDuplicateGuard {
            account_id: account_id.clone(),
            incarnation_id: state.incarnation.clone(),
            lock_epoch: state.lock_epoch,
            source_item_id: entry_id.to_owned(),
            vault_id: vault_id.to_owned(),
            replica_revision: state.revision,
            source: DuplicateSourceGuard::AcceptedOverlay {
                operation_id: operation.operation_id.clone(),
            },
        }),
    })
}
