//! Two people changed the same Item. The one who came second is asked which version counts.
//!
//! Core never mixes the two: a wrong pair of user name and password would be worse than a question. Until
//! the person has answered, the list shows the version of the Server. Whatever they answer, the other
//! password is in the Password history afterwards, and no passkey is lost.
use super::create::{
    apply_login_password_history, edit_conflict, open_current, ExistingItemIntent,
};
use super::item_content::decode_item_plaintext;
use super::reseal::decrypt_overlay;
use super::vault_key::{unwrap_vault_key, VaultKeyMaterial};
use super::*;
use crate::{
    protocol::{ItemEditGuard, OwnVersion, PublicItemDraft, VersionToKeep},
    replica::{AuthorityVaultRole, OperationKind, RejectionCode},
    ItemDraft,
};
use std::collections::BTreeMap;

/// Whether the person has to say which version counts. If the Item, its Vault or the right to change it
/// is gone, there is nothing to compare, and the change can only be saved as a new Item or let go.
pub(super) fn is_question(state: &AccountState, operation: &OperationRecord) -> bool {
    let is_refused_edit = operation.kind == OperationKind::UpdateItem
        && matches!(
            operation.rejected,
            Some(RejectionCode::ItemVersionConflict | RejectionCode::ServerIsOlder)
        )
        && operation.has_content()
        && !state.is_hidden(operation);
    let vault = state.vault(operation.vault_id());
    let current = || state.current_item(operation.target.item_id()?);
    is_refused_edit
        && vault.is_some_and(|vault| vault.role != AuthorityVaultRole::ReadOnly)
        && current().is_some_and(|(item, _)| {
            item.vault_id == operation.vault_id() && item.deleted_at.is_none()
        })
}

/// What the person wrote last about each Item. An older question comes after its answer.
fn questions(state: &AccountState) -> BTreeMap<&str, &Arc<OperationRecord>> {
    let mut questions: BTreeMap<&str, &Arc<OperationRecord>> = BTreeMap::new();
    for operation in state.unsaved().filter(|it| is_question(state, it)) {
        let Some(item_id) = operation.target.item_id() else {
            continue;
        };
        let last = questions.entry(item_id).or_insert(operation);
        if operation.position > last.position {
            *last = operation;
        }
    }
    questions
}

/// Puts the own version beside each Item that has a question. Answers whether anything is new.
pub(super) fn show_own_versions(
    state: &AccountState,
    material: &VaultKeyMaterial,
    items: &mut [ItemProjection],
) -> bool {
    let questions = questions(state);
    let mut is_new = false;
    for item in items.iter_mut().filter(|item| item.unsaved.is_none()) {
        let question = questions.get(item.item_id.as_str());
        let own = question.and_then(|operation| {
            let mut own = PublicItemDraft::from(&own_content(state, material, operation)?);
            // The list leaves something out, so it is not enough to compare with it.
            let theirs = current_content(state, material, &item.item_id).ok()?;
            let differs = differing(&own, &PublicItemDraft::from(&theirs));
            let has_totp = own.hide_totp_key();
            (!differs.is_empty()).then(|| OwnVersion {
                operation_id: operation.given_id().to_owned(),
                changed_at: operation.accepted_at.clone(),
                data: own,
                has_totp,
                differs,
            })
        });
        is_new |= item.own_version != own;
        if let Some(mut before) = std::mem::replace(&mut item.own_version, own) {
            before.data.zeroize();
        }
    }
    is_new
}

fn own_content(
    state: &AccountState,
    material: &VaultKeyMaterial,
    operation: &OperationRecord,
) -> Option<ItemDraft> {
    let vault = state.vault(operation.vault_id())?;
    let key = unwrap_vault_key(vault, &state.user_id, material).ok();
    let key = key.as_ref().map(|key| key.as_slice());
    let (item_id, overlay) = (operation.target.item_id()?, operation.overlay.as_ref()?);
    decrypt_overlay(state, material, key, operation, item_id, overlay).ok()
}

/// The names of the fields that say something else. The history and the passkeys are no choice.
fn differing(one: &PublicItemDraft, other: &PublicItemDraft) -> Vec<String> {
    let fields = |draft: &PublicItemDraft| {
        let draft = serde_json::to_value(draft).unwrap_or_default();
        let fields = draft.get("data").and_then(|data| data.as_object());
        fields.cloned().unwrap_or_default()
    };
    let (one, other) = (fields(one), fields(other));
    let names = one.keys().chain(other.keys());
    let names: std::collections::BTreeSet<_> = names
        .filter(|name| !["passwordHistory", "passkeys"].contains(&name.as_str()))
        .filter(|name| one.get(*name) != other.get(*name))
        .collect();
    names.into_iter().cloned().collect()
}

pub(super) fn is_same(one: &ItemDraft, other: &ItemDraft) -> bool {
    let (one, other) = (PublicItemDraft::from(one), PublicItemDraft::from(other));
    differing(&one, &other).is_empty()
}

pub(super) fn current_content(
    state: &AccountState,
    material: &VaultKeyMaterial,
    item_id: &str,
) -> Result<ItemDraft, RuntimeError> {
    let gone = super::unsaved_changes::no_such_change;
    let (item, sealed_under) = state.current_item(item_id).ok_or_else(gone)?;
    let vault = state.vault(&item.vault_id).ok_or_else(gone)?;
    let content = open_current(state, material, vault, &item, sealed_under.as_ref())?;
    decode_item_plaintext(&content, &item.category)
}

/// The version that counts, with what must not get lost of the other one.
pub(super) fn with_the_rest_of(mut chosen: ItemDraft, other: &ItemDraft, now: &str) -> ItemDraft {
    if let (ItemDraft::Login(chosen), ItemDraft::Login(other)) = (&mut chosen, other) {
        let history = &mut chosen.password_history;
        history.extend(other.password_history.iter().cloned());
        history.sort_by(|left, right| right.changed_at.cmp(&left.changed_at));
        apply_login_password_history(chosen, other.password.as_deref(), now);
        for passkey in &other.passkeys {
            let is_it = |known: &crate::Passkey| known.credential_id == passkey.credential_id;
            if !chosen.passkeys.iter().any(is_it) {
                chosen.passkeys.push(passkey.clone());
            }
        }
    }
    chosen
}

impl Runtime {
    /// An ordinary edit on top of the current version. If somebody has changed the Item again since the
    /// person read the question, nothing happens and the question is about the new version.
    pub(super) async fn choose_version(
        &self,
        account_id: AccountId,
        operation_id: String,
        keep: VersionToKeep,
        guard: ItemEditGuard,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let _item = self
            .item_turn(&account_id, &guard.item_id, &cancellation)
            .await?;
        let _storage = self.storage_of(&account_id).await?;
        super::changes::require_not_cancelled(
            &cancellation,
            "cancelled before the answer counted",
        )?;
        let session = self.session(&account_id)?;
        let now = super::create::rfc3339(self.clock.now_ms()?)?;
        let is_answered = self
            .change_account(&session.scope, |state| {
                let question = questions(state)
                    .get(guard.item_id.as_str())
                    .copied()
                    .cloned();
                let question = question
                    .filter(|question| question.answers_for(&operation_id))
                    .ok_or_else(super::unsaved_changes::no_such_change)?;
                let keys = &session.keys;
                let current = state.current_item(&guard.item_id);
                if edit_conflict(state, keys, current.as_ref(), &guard)?.is_some() {
                    return Ok(false);
                }
                let own = own_content(state, keys, &question)
                    .ok_or_else(super::unsaved_changes::no_such_change)?;
                let theirs = current_content(state, keys, &guard.item_id)?;
                let answer = match keep {
                    VersionToKeep::Own => with_the_rest_of(own, &theirs, &now),
                    VersionToKeep::Theirs => with_the_rest_of(theirs.clone(), &own, &now),
                };
                state.operations.remove(&question.operation_id);
                self.store_content(state, keys, &guard.item_id, (answer, &theirs), &now)
                    .map(|()| true)
            })
            .await?;
        self.wake_workers();
        Ok(match is_answered {
            true => RuntimeResponse::VersionChosen {
                item_id: guard.item_id,
            },
            false => RuntimeResponse::ItemEditNotSaved {
                operation_id,
                rejection_code: spelled(RejectionCode::ItemVersionConflict),
            },
        })
    }

    /// Lets questions go that ask nothing, and new Items that another Device has brought back under the same
    /// ID. It runs with every change that brings a new version.
    pub(super) fn settle_equal_versions(
        &self,
        state: &mut AccountState,
        material: Option<&VaultKeyMaterial>,
    ) {
        let Some(material) = material else {
            return;
        };
        let brought_back = state.unsaved().filter_map(|operation| {
            let item_id = operation.target.item_id()?;
            let is_here = || {
                let item = state.item(item_id);
                item.is_some_and(|item| item.vault_id == operation.vault_id())
            };
            let is_new = match operation.rejected {
                Some(RejectionCode::ItemIdConflict) => true,
                Some(RejectionCode::ServerIsOlder) => operation.kind == OperationKind::CreateItem,
                _ => false,
            };
            (is_new && is_here()).then_some((item_id, operation))
        });
        let questions: Vec<_> = questions(state)
            .into_iter()
            .chain(brought_back)
            .map(|(item_id, question)| (item_id.to_owned(), Arc::clone(question)))
            .collect();
        for (item_id, question) in questions {
            let (Some(own), Ok(theirs)) = (
                own_content(state, material, &question),
                current_content(state, material, &item_id),
            ) else {
                continue;
            };
            if !is_same(&own, &theirs) {
                continue;
            }
            let answer = with_the_rest_of(theirs.clone(), &own, &question.accepted_at);
            let content = (answer, &theirs);
            if self
                .store_content(state, material, &item_id, content, &question.accepted_at)
                .is_ok()
            {
                state.operations.remove(&question.operation_id);
            }
        }
    }

    pub(super) fn store_content(
        &self,
        state: &mut AccountState,
        material: &VaultKeyMaterial,
        item_id: &str,
        (content, current): (ItemDraft, &ItemDraft),
        now: &str,
    ) -> Result<(), RuntimeError> {
        if content == *current {
            return Ok(());
        }
        let draft = Box::new(content);
        let intent = ExistingItemIntent::PrivateUpdate { draft };
        let edit = self.prepare_existing_item_operation(state, material, item_id, intent, now)?;
        state.accept(edit)
    }
}
