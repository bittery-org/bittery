//! The Items a person sees: what the Server confirmed, and on top of it what still waits.
use super::device_notes::OpenedNotes;
use super::former_members::former_members;
use super::item_content::{
    decode_item_plaintext, decrypt_attachment_projections, open_sealed_item, SealedItem,
};
use super::leaks::leak_check;
use super::reseal::decrypt_overlay;
use super::vault_key::{unwrap_vault_key, VaultKeyMaterial};
use super::versions::{is_question, show_own_versions};
use super::*;
use crate::{
    protocol::{
        DuplicateSourceGuard, ItemDuplicateGuard, ItemEditGuard, PublicItemDraft, UnsavedMark,
    },
    replica::{AuthorityVaultRecord, ItemOverlay},
    server_contract::VaultColor,
    FormerMember, ItemAuthor, LastUsed, LeakCheck, VaultProjection,
};
use std::collections::{BTreeMap, HashSet};

/// The decrypted Items of an unlocked Account, and the state that they show.
#[derive(Default)]
pub(super) struct ShownItems {
    pub(super) state: Option<Arc<AccountState>>,
    pub(super) items: Vec<ItemProjection>,
    /// Another number whenever `items`, `unreadable` or `unsaved` says something else than before.
    pub(super) items_number: u64,
    pub(super) unreadable: Vec<crate::UnreadableItem>,
    pub(super) unsaved: Vec<crate::UnsavedChange>,
    /// The same object until something about them changes, so nobody has to compare or send them
    /// with every change of an Item.
    pub(super) vaults: Arc<ShownVaults>,
    pub(super) notes: OpenedNotes,
    /// The same object until something in it changes, like the next one.
    pub(super) last_used: Arc<LastUsed>,
    pub(super) former_members: Arc<Vec<FormerMember>>,
    pub(super) leak_check: Arc<LeakCheck>,
}

#[derive(Default)]
pub(super) struct ShownVaults {
    pub(super) list: Vec<VaultProjection>,
    /// `None` only before anything is shown.
    pub(super) next_color: Option<VaultColor>,
    /// Those whose key is confirmed. Whoever made up the key of another one could have made up its Items too, so
    /// it is shown and nothing of it goes into a page or an app.
    pub(super) confirmed: HashSet<String>,
    /// Those that Bittery may propose for something new.
    pub(super) suggested: HashSet<String>,
}

impl ShownVaults {
    pub(super) fn is_confirmed(&self, vault_id: &str) -> bool {
        self.confirmed.contains(vault_id)
    }

    pub(super) fn may_be_suggested(&self, vault_id: &str) -> bool {
        self.suggested.contains(vault_id)
    }

    pub(super) fn only(&self, is_here: impl Fn(&VaultProjection) -> bool) -> Self {
        let list = self.list.iter().filter(|vault| is_here(vault));
        Self {
            list: list.cloned().collect(),
            next_color: self.next_color,
            confirmed: self.confirmed.clone(),
            suggested: self.suggested.clone(),
        }
    }

    pub(super) fn next_color(&self, state: &AccountState) -> VaultColor {
        let next = self.next_color;
        next.unwrap_or_else(|| state.least_used_color())
    }
}

impl Drop for ShownItems {
    fn drop(&mut self) {
        for item in &mut self.items {
            item.data.zeroize();
            if let Some(own) = &mut item.own_version {
                own.data.zeroize();
            }
        }
        for item in self.unsaved.iter_mut().flat_map(|change| &mut change.items) {
            item.title.zeroize();
        }
    }
}

type VaultKeys<'a> = HashMap<&'a str, Option<Zeroizing<Vec<u8>>>>;

/// One change on top of the confirmed Items.
struct ShownChange<'a> {
    item_id: String,
    operation: &'a Arc<OperationRecord>,
    overlay: std::borrow::Cow<'a, ItemOverlay>,
    /// How many Items the operation is about.
    item_count: usize,
    /// Only a refused Import says it this way. The stars of all others are in the Account.
    is_imported_star: bool,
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
        // The question stands at its Item.
        .filter(|operation| !is_question(state, operation))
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
                item_count: 1,
                is_imported_star: false,
            };
            changes.insert(entry.to_owned(), change);
        } else if is_unsaved {
            let imported = imported_overlays(operation, &state.user_id);
            let item_count = imported.len();
            let body = operation.imported().map_or(Vec::new(), |body| body.items);
            let stars: Vec<_> = body.iter().filter(|it| it.favorite).collect();
            for (item_id, overlay) in imported {
                let is_imported_star = stars.iter().any(|it| it.item_id == item_id);
                let change = ShownChange {
                    is_imported_star,
                    item_id: item_id.clone(),
                    operation,
                    overlay: std::borrow::Cow::Owned(overlay),
                    item_count,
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
    decrypt_overlay(state, material, key, operation, item_id, &change.overlay).ok()
}

/// Whether nothing about this Vault changed, neither its key nor the names of its Members.
fn is_same_vault(before: &AccountState, now: &AccountState, vault_id: &str) -> bool {
    let (before, now) = (before.vault(vault_id), now.vault(vault_id));
    before.is_some() && before == now
}

fn shown_vaults(
    before: Option<&AccountState>,
    state: &AccountState,
    previous: Arc<ShownVaults>,
) -> Arc<ShownVaults> {
    let next_color = Some(state.least_used_color());
    let is_same = previous.next_color == next_color
        && before.is_some_and(|before| {
            before.vaults == state.vaults
                && before.new_vaults == state.new_vaults
                && before.trusted_keys().eq(state.trusted_keys())
                && before.known_members == state.known_members
        });
    if is_same {
        return previous;
    }
    let vaults = || state.vaults.values().chain(state.new_vaults.values());
    let ids_of = |is_it: &dyn Fn(&AuthorityVaultRecord) -> bool| {
        let vaults = vaults().filter(|vault| is_it(vault));
        vaults.map(|vault| vault.id.clone()).collect()
    };
    Arc::new(ShownVaults {
        list: visible_vaults(state),
        next_color,
        confirmed: ids_of(&|vault| state.is_key_confirmed(vault)),
        suggested: ids_of(&|vault| state.may_be_suggested(vault)),
    })
}

/// Decrypts what changed since `previous`.
pub(super) fn show(
    state: &Arc<AccountState>,
    material: &VaultKeyMaterial,
    mut previous: ShownItems,
) -> ShownItems {
    let before = previous
        .state
        .take()
        .filter(|before| before.user_id == state.user_id);
    let mut known: HashMap<String, ItemProjection> = match &before {
        Some(_) => std::mem::take(&mut previous.items)
            .into_iter()
            .map(|item| (item.item_id.clone(), item))
            .collect(),
        None => HashMap::new(),
    };
    let changes = shown_changes(state);
    let changes_before = before.as_deref().map(shown_changes).unwrap_or_default();
    let is_same_vault = |vault_id: &str| {
        let before = before.as_deref();
        before.is_some_and(|before| is_same_vault(before, state, vault_id))
    };
    let mut is_same = before.is_some();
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
                .is_some_and(|before| Arc::ptr_eq(before, item))
            && is_same_vault(&item.vault_id);
        let shown = match known.remove(item_id).filter(|_| is_unchanged) {
            Some(shown) => Some(shown),
            None => {
                let shown = show_confirmed(state, material, &mut keys, item);
                is_same &= is_unchanged && shown.is_none();
                shown
            }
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
            .is_some_and(|before| Arc::ptr_eq(before.operation, change.operation))
            && is_same_vault(change.operation.vault_id());
        let shown = match known.remove(entry_id).filter(|_| is_unchanged) {
            Some(shown) => Some(shown),
            None => {
                let shown = show_change(state, material, &mut keys, entry_id, change);
                is_same &= is_unchanged && shown.is_none();
                shown
            }
        };
        items.extend(shown);
    }
    let waiting = state.waiting_favorites();
    for item in items.iter_mut().filter(|item| item.unsaved.is_none()) {
        let item_id = item.item_id.as_str();
        let confirmed = || state.item(item_id).is_some_and(|item| item.favorite);
        let favorite = waiting.get(item_id).copied().unwrap_or_else(confirmed);
        is_same &= std::mem::replace(&mut item.favorite, favorite) == favorite;
    }
    is_same &= !show_own_versions(state, material, &mut items);
    items.sort_by(|left, right| left.item_id.cmp(&right.item_id));
    let unsaved = super::unsaved_changes::unsaved_changes(state, material);
    is_same &= known.is_empty() && unreadable == previous.unreadable && unsaved == previous.unsaved;
    let notes = std::mem::take(&mut previous.notes).follow(state, material);
    let last_used = keep(&previous.last_used, notes.last_used(&items));
    let former_members = former_members(state, &items, &notes.handled());
    let former_members = keep(&previous.former_members, former_members);
    let leak_check = keep(&previous.leak_check, leak_check(state, &items, &notes));
    ShownItems {
        state: Some(state.clone()),
        items,
        items_number: previous.items_number + u64::from(!is_same),
        unreadable,
        unsaved,
        last_used,
        former_members,
        leak_check,
        notes,
        vaults: shown_vaults(
            before.as_deref(),
            state,
            std::mem::take(&mut previous.vaults),
        ),
    }
}

fn keep<T: PartialEq>(before: &Arc<T>, now: T) -> Arc<T> {
    if now == **before {
        return Arc::clone(before);
    }
    Arc::new(now)
}

/// Also remembers what does not open, so that it is tried once.
fn vault_key<'k, 'a>(
    keys: &'k mut VaultKeys<'a>,
    state: &'a AccountState,
    material: &VaultKeyMaterial,
    vault_id: &str,
) -> Option<&'k [u8]> {
    let vault = state.vault(vault_id)?;
    let open = || unwrap_vault_key(vault, &state.user_id, material).ok();
    let key = keys.entry(vault.id.as_str()).or_insert_with(open);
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
    let mut shown = PublicItemDraft::from(&data);
    let has_totp = shown.hide_totp_key();
    Some(ItemProjection {
        account_id: account_id.clone(),
        item_id: item.id.clone(),
        vault_id: item.vault_id.clone(),
        data: shown,
        has_totp,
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
        changed_by: author(state, item),
        status: ItemProjectionStatus::Authoritative,
        unsaved: None,
        own_version: None,
        edit_guard: Some(ItemEditGuard {
            item_id: item.id.clone(),
            vault_id: item.vault_id.clone(),
            content_id: super::create::content_id(&data),
        }),
        duplicate_source_guard: Some(ItemDuplicateGuard {
            account_id: account_id.clone(),
            incarnation_id: state.incarnation.clone(),
            lock_epoch: state.lock_epoch,
            source_item_id: item.id.clone(),
            vault_id: item.vault_id.clone(),
            source: DuplicateSourceGuard::Authoritative {
                item_version: item.version,
            },
        }),
    })
}

fn author(state: &AccountState, item: &crate::replica::AuthorityItemRecord) -> ItemAuthor {
    if item.last_modified_by == state.user_id {
        return ItemAuthor::You;
    }
    let vault = state.vault(&item.vault_id);
    let mut members = vault.into_iter().flat_map(|vault| &vault.members);
    let member = members.find(|member| member.user_id == item.last_modified_by);
    member.map_or(ItemAuthor::FormerMember, |member| ItemAuthor::Member {
        name: member.name.clone(),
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
    let data = decrypt_overlay(state, material, key, operation, &change.item_id, overlay).ok()?;
    let account_id = &state.account_id;
    let mut shown = PublicItemDraft::from(&data);
    let has_totp = shown.hide_totp_key();
    Some(ItemProjection {
        account_id: account_id.clone(),
        item_id: entry_id.to_owned(),
        vault_id: vault_id.to_owned(),
        data: shown,
        has_totp,
        favorite: change.is_imported_star,
        deleted_at: overlay.deleted_at.clone(),
        attachments: key.map_or(Vec::new(), |key| {
            decrypt_attachment_projections(account_id, vault_id, key, &overlay.attachments)
        }),
        created_at: overlay.created_at.clone(),
        updated_at: overlay.updated_at.clone(),
        changed_by: ItemAuthor::You,
        status: match operation.rejected {
            None => ItemProjectionStatus::Pending,
            Some(_) => ItemProjectionStatus::Failed,
        },
        unsaved: operation.rejected.map(|code| UnsavedMark {
            operation_id: operation.given_id().to_owned(),
            rejection_code: spelled(code),
            item_count: u32::try_from(change.item_count).unwrap_or(u32::MAX),
        }),
        own_version: None,
        edit_guard: operation.rejected.is_none().then(|| ItemEditGuard {
            item_id: change.item_id.clone(),
            vault_id: vault_id.to_owned(),
            content_id: super::create::content_id(&data),
        }),
        duplicate_source_guard: Some(ItemDuplicateGuard {
            account_id: account_id.clone(),
            incarnation_id: state.incarnation.clone(),
            lock_epoch: state.lock_epoch,
            source_item_id: entry_id.to_owned(),
            vault_id: vault_id.to_owned(),
            source: DuplicateSourceGuard::AcceptedOverlay {
                operation_id: operation.operation_id.clone(),
            },
        }),
    })
}
