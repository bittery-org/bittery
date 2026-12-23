//! Sealing accepted work again after its Vault got a new key.
//!
//! The Server refuses content under a replaced key once and for good, so nothing here guesses
//! whether the old request arrived. Accepted work keeps the key it is sealed under. Once the Vaults
//! are refreshed, Core opens the content with that key and seals it under the current one.
//!
//! The new key has to be confirmed first. An owner's wrapped key is authenticated and names its
//! version. A Member's comes from the Server as it is, so it has to open Items this Device already
//! had, to the same content. A refresh compares them, because only then both are here. Without that
//! proof the content stays here, visible as not saved.
use super::changes::AccountScope;
use super::create::ExistingItemIntent;
use super::item_content::{decode_item_plaintext, open_sealed_item, SealedItem};
use super::vault_key::{open_sealing_key, unwrap_vault_key, wrap_sealing_key, VaultKeyMaterial};
use super::*;
use crate::account_keys::{is_owner_vault_key, open_owner_vault_key};
use crate::authentication_installation::KeysOnServer;
use crate::replica::{
    AuthorityItemRecord, AuthorityVaultRecord, ItemOverlay, OperationKind,
    OperationSchedulingState, RejectionCode, SealedUnder,
};
use crate::server_contract::MoveItemBody;
use bittery_crypto_core::{
    encrypt_vault_key_with_muk, re_encrypt_item, AadContext, ItemData, VaultKeyWrapContext,
};
use serde_json::Value;

enum Resealed {
    Work(Box<OperationRecord>),
    /// The Vaults here are still older than the refusal.
    NotYet,
    /// The new key is not confirmed, or the content does not open.
    Impossible,
}

struct Keys {
    old: Zeroizing<Vec<u8>>,
    new: Zeroizing<Vec<u8>>,
}

/// Decides for every fetched Vault from which key on its work may be sealed again. Runs before the
/// fetched rows replace the old ones.
///
/// Without the keys of an unlocked Account nothing can be compared. Then a Vault that has sealed
/// work keeps its old rows, and the answer is that a refresh is still needed after the unlock.
pub(super) fn confirm_keys(
    state: &AccountState,
    vaults: &mut [AuthorityVaultRecord],
    items: &mut Vec<AuthorityItemRecord>,
    material: Option<&VaultKeyMaterial>,
) -> bool {
    let mut waits_for_unlock = false;
    for vault in vaults {
        let Some(stored) = state.vault(&vault.id) else {
            continue;
        };
        if stored.encrypted_vault_key == vault.encrypted_vault_key
            && stored.key_version == vault.key_version
        {
            vault.confirmed_from = stored.confirmed_from;
        } else if let Some(material) = material {
            vault.confirmed_from = confirmed_from(state, stored, vault, items, material);
        } else if state
            .waiting()
            .any(|operation| operation.sealed_under.is_some() && operation.vault_id() == vault.id)
        {
            let stored_items = state.items.values().map(Arc::as_ref);
            items.retain(|item| item.vault_id != vault.id);
            items.extend(
                stored_items
                    .filter(|item| item.vault_id == vault.id)
                    .cloned(),
            );
            *vault = stored.clone();
            waits_for_unlock = true;
        }
    }
    waits_for_unlock
}

fn confirmed_from(
    state: &AccountState,
    stored: &AuthorityVaultRecord,
    fetched: &AuthorityVaultRecord,
    items: &[AuthorityItemRecord],
    material: &VaultKeyMaterial,
) -> i32 {
    let open = |vault| unwrap_vault_key(vault, &state.user_id, material).map(Zeroizing::new);
    let is_confirmed = match (open(stored), open(fetched)) {
        (_, Err(_)) => false,
        (_, Ok(_)) if is_owner_vault_key(&fetched.encrypted_vault_key) => {
            fetched.key_version >= stored.key_version
        }
        (Ok(old), Ok(new)) => {
            *old == *new
                || (fetched.key_version > stored.key_version
                    && opens_the_same_items(state, items, &fetched.id, &Keys { old, new }))
        }
        (Err(_), Ok(_)) => false,
    };
    if is_confirmed {
        stored.confirmed_from
    } else {
        // A key that replaces another one of the same version confirms nothing about it.
        fetched
            .key_version
            .max(stored.key_version.saturating_add(1))
    }
}

/// Whether the new key says the same as the old one about the Items that this Device had. Nothing
/// to compare is no proof, and one difference is a refusal.
fn opens_the_same_items(
    state: &AccountState,
    items: &[AuthorityItemRecord],
    vault_id: &str,
    keys: &Keys,
) -> bool {
    let mut is_proved = false;
    for now in items.iter().filter(|item| item.vault_id == vault_id) {
        let Some(before) = state.item(&now.id).filter(|before| {
            before.vault_id == vault_id && before.encryption_version == now.encryption_version
        }) else {
            continue;
        };
        let Ok(content) = open_sealed_item(&keys.old, &SealedItem::from_authority(before)) else {
            continue;
        };
        match open_sealed_item(&keys.new, &SealedItem::from_authority(now)) {
            Ok(current) if current == content => is_proved = true,
            _ => return false,
        }
    }
    is_proved
}

/// Whether the current key of a Vault may take over from the one that content is sealed under.
fn may_take_over(vault: &AuthorityVaultRecord, sealed_under_version: i32) -> bool {
    vault.key_version > sealed_under_version && vault.confirmed_from <= sealed_under_version
}

impl Runtime {
    /// Seals again what the Server refused because of its key, as part of the change that made it
    /// possible. What cannot be sealed again ends here and stays visible as not saved.
    pub(super) fn seal_waiting_work_again(
        &self,
        state: &mut AccountState,
        material: Option<&VaultKeyMaterial>,
    ) {
        let Some(material) = material else {
            return;
        };
        let refused: Vec<_> = state
            .waiting()
            .filter(|operation| operation.superseded)
            .cloned()
            .collect();
        for refused in refused {
            match self.seal_again(state, &refused, material) {
                Resealed::NotYet => {}
                Resealed::Work(work) => replace_work(state, &refused, *work),
                Resealed::Impossible => {
                    state.change_waiting(&refused.operation_id, |operation| {
                        operation.superseded = false;
                        operation.rejected = Some(RejectionCode::VaultKeySuperseded);
                    });
                }
            }
        }
    }

    fn seal_again(
        &self,
        state: &AccountState,
        operation: &OperationRecord,
        material: &VaultKeyMaterial,
    ) -> Resealed {
        let (Some(vault), Some(sealed_under)) =
            (state.vault(operation.vault_id()), &operation.sealed_under)
        else {
            return Resealed::Impossible;
        };
        if vault.key_version <= sealed_under.key_version {
            return Resealed::NotYet;
        }
        if !may_take_over(vault, sealed_under.key_version) {
            return Resealed::Impossible;
        }
        let work = if operation.kind == OperationKind::MoveItem {
            self.repeat_move(state, operation, material)
        } else {
            seal_content_again(state, operation, vault, sealed_under, material)
        };
        work.map_or(Resealed::Impossible, |work| Resealed::Work(Box::new(work)))
    }

    /// Repeats a refused Move for the Item, the files and the target key as they are now. There is
    /// nothing to repeat when the Item left its Vault or is in the Trash.
    fn repeat_move(
        &self,
        state: &AccountState,
        refused: &OperationRecord,
        material: &VaultKeyMaterial,
    ) -> Option<OperationRecord> {
        let body: MoveItemBody = serde_json::from_slice(&refused.request.body).ok()?;
        let item = state
            .item(refused.target.item_id()?)
            .filter(|item| item.vault_id == body.source_vault_id && item.deleted_at.is_none())?;
        // Repeating a Move must not accept a key that the person did not move to.
        let sealed_under = refused.sealed_under.as_ref()?;
        state.vault(&body.target_vault_id).filter(|target| {
            target.key_version >= sealed_under.key_version
                && target.confirmed_from <= sealed_under.key_version
        })?;
        let work = self
            .prepare_existing_item_operation(
                state,
                material,
                &item.id,
                ExistingItemIntent::Move {
                    target_vault_id: body.target_vault_id,
                },
                &refused.accepted_at,
            )
            .ok()?;
        Some(OperationRecord {
            accepted_as: Some(refused.given_id().to_owned()),
            ..work
        })
    }

    /// A Move that was refused because the Item or its files changed. The refused Operation is
    /// final, so this is a new one, unless it would only repeat what was refused.
    pub(super) fn repeat_changed_move(
        &self,
        state: &mut AccountState,
        refused: &OperationRecord,
        material: Option<&VaultKeyMaterial>,
    ) -> bool {
        if refused.kind != OperationKind::MoveItem {
            return false;
        }
        let Some(work) = material.and_then(|material| self.repeat_move(state, refused, material))
        else {
            return false;
        };
        let files = |request: &[u8]| {
            let body: MoveItemBody = serde_json::from_slice(request).ok()?;
            let mut files: Vec<_> = body
                .attachments
                .into_iter()
                .map(|file| (file.attachment_id, file.expected_envelope_version))
                .collect();
            files.sort();
            Some(files)
        };
        if work.request.headers == refused.request.headers
            && files(&work.request.body) == files(&refused.request.body)
        {
            return false;
        }
        replace_work(state, refused, work);
        true
    }

    /// Runs an online request that gives Vault keys to somebody. The Server refuses replaced ones and
    /// changes nothing, so the request is repeated once with the current keys.
    pub(super) async fn with_current_vault_keys<Attempt>(
        &self,
        account_id: &AccountId,
        cancellation: &RequestCancellation,
        attempt: impl Fn() -> Attempt,
    ) -> Result<RuntimeResponse, RuntimeError>
    where
        Attempt: std::future::Future<Output = Result<RuntimeResponse, RuntimeError>>,
    {
        match attempt().await {
            Err(error) if error.code == RuntimeErrorCode::VaultKeySuperseded => {
                self.refresh_vault_keys(account_id, cancellation).await?;
                attempt().await
            }
            answer => answer,
        }
    }

    /// After the Server refused an online request because of its key. The request may go on with the
    /// answered Vault, because the new key is confirmed like for accepted work.
    pub(super) async fn read_replaced_vault_key(
        &self,
        before: &AccountState,
        vault_id: &str,
        cancellation: &RequestCancellation,
    ) -> Result<Arc<AccountState>, RuntimeError> {
        self.refresh_vault_keys(&before.account_id, cancellation)
            .await?;
        let state = self.require_snapshot(&before.account_id)?;
        let is_confirmed = match (before.vault(vault_id), state.vault(vault_id)) {
            (Some(old), Some(new)) => {
                may_take_over(new, old.key_version)
                    || (new.key_version == old.key_version
                        && new.encrypted_vault_key == old.encrypted_vault_key)
            }
            _ => false,
        };
        if state.incarnation != before.incarnation || !is_confirmed {
            return Err(RuntimeError::new(
                RuntimeErrorCode::VaultKeySuperseded,
                "the new Vault key could not be confirmed",
            ));
        }
        Ok(state)
    }

    async fn refresh_vault_keys(
        &self,
        account_id: &AccountId,
        cancellation: &RequestCancellation,
    ) -> Result<(), RuntimeError> {
        let execution_lock = self.account_execution_lock(account_id)?;
        let execution_guard = execution_lock.lock().await;
        self.require_authority_refresh(account_id).await?;
        drop(execution_guard);
        self.bootstrap_account(account_id, cancellation.clone())
            .await
    }

    /// A Vault creation that waits to be sent carries its key wrapped under the master unlock key of
    /// that time. The Server would accept it after the credentials changed, and nobody could ever open
    /// that Vault. So every sign-in wraps the key again when it does not open.
    ///
    /// The Vault keys stored here may no longer open either, and no event names them. The sign-in
    /// answered them as they are wrapped now. If one still does not open, everything is fetched again.
    pub(super) async fn adopt_master_unlock_key(
        &self,
        state: &AccountState,
        material: &VaultKeyMaterial,
        keys_on_server: &KeysOnServer,
        travel_policy: Option<&crate::platform_storage::VerifiedTravelModePolicy>,
    ) -> Result<Arc<AccountState>, RuntimeError> {
        self.change_account(&AccountScope::from(state), |state| {
            if let Some(policy) = travel_policy {
                state.apply_travel_policy(policy.clone());
            }
            state.needs_refresh |= !take_newly_wrapped_keys(state, keys_on_server, material);
            let creations: Vec<_> = state
                .waiting()
                .filter(|operation| operation.kind == OperationKind::CreateVault)
                // The Server applied this one, and whoever changed the credentials wrapped its key
                // again.
                .filter(|operation| !keys_on_server.contains_key(operation.vault_id()))
                .cloned()
                .collect();
            for creation in creations {
                if let Some(work) = wrap_creation_again(&creation, &state.user_id, material) {
                    replace_work(state, &creation, work);
                }
            }
            Ok(())
        })
        .await?;
        self.require_snapshot(&state.account_id)
    }
}

/// Answers whether every own Vault opens now. A key of another version came with other Items, so only
/// a refresh may bring it.
pub(super) fn take_newly_wrapped_keys(
    state: &mut AccountState,
    keys_on_server: &KeysOnServer,
    material: &VaultKeyMaterial,
) -> bool {
    let opens = |vault: &AuthorityVaultRecord| {
        !is_owner_vault_key(&vault.encrypted_vault_key)
            || unwrap_vault_key(vault, &state.user_id, material).is_ok()
    };
    let mut open_all = true;
    for vault in state.vaults.values_mut().filter(|vault| !opens(vault)) {
        let wrapped_now = keys_on_server
            .get(&vault.id)
            .map(|key| AuthorityVaultRecord {
                encrypted_vault_key: key.clone(),
                ..vault.as_ref().clone()
            });
        match wrapped_now.filter(|now| is_owner_vault_key(&now.encrypted_vault_key) && opens(now)) {
            Some(now) => *vault = Arc::new(now),
            None => open_all = false,
        }
    }
    open_all
}

fn replace_work(state: &mut AccountState, refused: &OperationRecord, work: OperationRecord) {
    state.operations.remove(&refused.operation_id);
    state
        .operations
        .insert(work.operation_id.clone(), Arc::new(work));
}

fn wrap_creation_again(
    creation: &OperationRecord,
    user_id: &str,
    material: &VaultKeyMaterial,
) -> Option<OperationRecord> {
    let vault_id = creation.vault_id();
    let mut body: Value = serde_json::from_slice(&creation.request.body).ok()?;
    let wrapped = body["encryptedVaultKey"].as_str()?;
    if open_owner_vault_key(wrapped, vault_id, user_id, &material.master_unlock_key).is_ok() {
        return None;
    }
    let key = open_sealing_key(creation.sealed_under.as_ref()?, material).ok()?;
    body["encryptedVaultKey"] = encrypt_vault_key_with_muk(
        &key,
        &*material.master_unlock_key,
        &VaultKeyWrapContext::new(vault_id, user_id, 1),
    )
    .ok()?
    .into();
    let mut work = renewed(creation);
    work.request.body = serde_json::to_vec(&body).ok()?;
    Some(work)
}

/// Opens accepted content with the current key of its Vault, or with the one it was sealed under.
pub(super) fn decrypt_overlay(
    material: &VaultKeyMaterial,
    vault_key: Option<&[u8]>,
    operation: &OperationRecord,
    item_id: &str,
    overlay: &ItemOverlay,
) -> Result<crate::ItemDraft, RuntimeError> {
    let item = SealedItem::from_overlay(item_id, operation.vault_id(), overlay);
    let content = match vault_key.and_then(|key| open_sealed_item(key, &item).ok()) {
        Some(content) => content,
        None => {
            let sealed_under = operation.sealed_under.as_ref().ok_or_else(|| {
                RuntimeError::new(
                    RuntimeErrorCode::AuthenticationRequired,
                    "no key on this Device opens this change",
                )
            })?;
            open_sealed_item(&open_sealing_key(sealed_under, material)?, &item)?
        }
    };
    decode_item_plaintext(&content, &overlay.category)
}

/// The same work under an identity the Server has not decided about.
fn renewed(operation: &OperationRecord) -> OperationRecord {
    OperationRecord {
        operation_id: bittery_crypto_core::generate_uuid(),
        superseded: false,
        accepted_as: Some(operation.given_id().to_owned()),
        scheduling: OperationSchedulingState::default(),
        ..operation.clone()
    }
}

/// The same content under the current key of its Vault, in the request and in what the person sees.
fn seal_content_again(
    state: &AccountState,
    operation: &OperationRecord,
    vault: &AuthorityVaultRecord,
    sealed_under: &SealedUnder,
    material: &VaultKeyMaterial,
) -> Option<OperationRecord> {
    let keys = Keys {
        old: open_sealing_key(sealed_under, material).ok()?,
        new: Zeroizing::new(unwrap_vault_key(vault, &state.user_id, material).ok()?),
    };
    let mut body: Value = serde_json::from_slice(&operation.request.body).ok()?;
    let encryption_version = operation
        .overlay
        .as_ref()
        .map_or(1, |overlay| overlay.encryption_version);
    let seal = |sealed: &mut Value, item_id: &str| {
        let field = |name: &str| sealed[name].as_str().map(str::to_owned);
        let again = re_encrypt_item(
            &ItemData {
                id: item_id.to_owned(),
                encrypted_data: field("encryptedData")?,
                encryption_iv: field("encryptionIv")?,
                encryption_algorithm: field("encryptionAlgorithm")?,
                context: AadContext {
                    vault_id: operation.vault_id().to_owned(),
                    entity_id: item_id.to_owned(),
                    entity_type: "item".into(),
                    version: u64::try_from(encryption_version).ok()?,
                    user_id: state.user_id.clone(),
                },
            },
            &keys.old,
            &keys.new,
        )
        .ok()?;
        sealed["encryptedData"] = again.encrypted_data.into();
        sealed["encryptionIv"] = again.encryption_iv.into();
        Some(())
    };
    if operation.kind == OperationKind::ImportItems {
        for item in body["items"].as_array_mut()? {
            let item_id = item["itemId"].as_str()?.to_owned();
            seal(item, &item_id)?;
        }
    } else {
        seal(&mut body, operation.target.item_id()?)?;
    }
    body["vaultKeyVersion"] = vault.key_version.into();
    let mut work = renewed(operation);
    work.request.body = serde_json::to_vec(&body).ok()?;
    work.sealed_under = Some(wrap_sealing_key(vault, &keys.new, material)?);
    if let Some(overlay) = &mut work.overlay {
        overlay.encrypted_data = body["encryptedData"].as_str()?.to_owned();
        overlay.encryption_iv = body["encryptionIv"].as_str()?.to_owned();
    }
    Some(work)
}
