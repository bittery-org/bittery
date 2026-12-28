//! Sealing accepted work again after its Vault got a new key.
//!
//! The Server refuses content under a replaced key once and for good, so nothing here guesses
//! whether the old request arrived. Accepted work keeps the key it is sealed under. Once the Vaults
//! are refreshed, Core opens the content with that key and seals it under the current one.
//!
//! The new key has to be confirmed first (`confirmed_keys.rs`). Until then the work waits.
use super::changes::AccountScope;
use super::create::ExistingItemIntent;
use super::item_content::{decode_item_plaintext, open_sealed_item, SealedItem};
use super::vault_key::{
    open_sealing_key, sealing_key, unwrap_vault_key, wrap_sealing_key, VaultKeyMaterial,
};
use super::*;
use crate::account_keys::{is_owner_vault_key, open_owner_vault_key};
use crate::authentication_installation::KeysOnServer;
use crate::replica::{
    AuthorityVaultRecord, ItemOverlay, OperationKind, RejectionCode, SealedUnder, TravelPolicy,
};
use crate::server_contract::MoveItemBody;
use bittery_crypto_core::{
    encrypt_vault_key_with_muk, re_encrypt_item, AadContext, ItemData, VaultKeyWrapContext,
};
use serde_json::Value;
use sha2::{Digest, Sha256};

enum Resealed {
    Work(Box<OperationRecord>),
    /// The Vaults here are still older than the refusal, or the new key is not confirmed.
    NotYet,
    /// The Vault is gone, or the content does not open.
    Impossible,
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
                    state.refuse(&refused.operation_id, RejectionCode::VaultKeySuperseded);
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
        if vault.key_version <= sealed_under.key_version || !state.is_key_confirmed(vault) {
            return Resealed::NotYet;
        }
        let work = if operation.kind == OperationKind::MoveItem {
            self.repeat_move(state, operation, material)
        } else {
            seal_content_again(state, operation, vault, sealed_under, material)
        };
        work.map_or(Resealed::Impossible, |work| Resealed::Work(Box::new(work)))
    }

    /// Repeats a refused Move for the Item, the files and the target key as they are now. There is
    /// nothing to repeat when the Item left its Vault or is in the Trash. What the person wrote belongs to
    /// the version that they saw, so it goes again only for that one.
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
        let content = if refused.has_content() {
            let overlay = refused.overlay.as_ref()?;
            if item.version.checked_add(1) != Some(overlay.version) {
                return None;
            }
            let draft = decrypt_overlay(state, material, None, refused, &item.id, overlay);
            Some(Box::new(draft.ok()?))
        } else {
            None
        };
        let work = self
            .prepare_change_of(
                state,
                material,
                (item, None),
                ExistingItemIntent::Move {
                    target_vault_id: body.target_vault_id,
                    content,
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
    pub(super) async fn with_current_vault_keys<T, Attempt>(
        &self,
        account_id: &AccountId,
        cancellation: &RequestCancellation,
        attempt: impl Fn() -> Attempt,
    ) -> Result<T, RuntimeError>
    where
        Attempt: std::future::Future<Output = Result<T, RuntimeError>>,
    {
        match attempt().await {
            Err(error) if error.code == RuntimeErrorCode::VaultKeySuperseded => {
                self.refresh_vault_keys(account_id, cancellation).await?;
                attempt().await
            }
            answer => answer,
        }
    }

    pub(super) async fn refresh_vault_keys(
        &self,
        account_id: &AccountId,
        cancellation: &RequestCancellation,
    ) -> Result<(), RuntimeError> {
        self.require_authority_refresh(account_id).await?;
        self.fetch_now(account_id, cancellation).await
    }

    /// Stores what a sign-in means for the Vaults here, before anybody works with its keys.
    ///
    /// New credentials bring a new master unlock key, and another tab may still work with the old
    /// one. The next lock number makes it lock before it stores anything.
    ///
    /// A Vault creation that waits to be sent carries its key wrapped under the master unlock key of
    /// that time. The Server would accept it after the credentials changed, and nobody could ever open
    /// that Vault. So every sign-in wraps the key again when it does not open.
    ///
    /// The Vault keys stored here may no longer open either, and no event names them. The sign-in
    /// answered them as they are wrapped now. If one still does not open, everything is fetched again.
    pub(super) async fn adopt_sign_in(
        &self,
        scope: &AccountScope,
        keys: &VaultKeyMaterial,
        keys_on_server: &KeysOnServer,
        travel_policy: &TravelPolicy,
    ) -> Result<(), RuntimeError> {
        let opened_with = hex::encode(Sha256::digest(&keys.encrypted_private_key));
        let adopted = self.replica.update(&scope.account_id, |state| {
            scope.require(state)?;
            state.apply_travel_policy(travel_policy.clone());
            let opened_before = state.opened_with.replace(opened_with.clone());
            if opened_before.is_some_and(|before| before != opened_with) {
                state.lock_epoch += 1;
            }
            state.needs_refresh |= !take_newly_wrapped_keys(state, keys_on_server, keys);
            let creations: Vec<_> = state
                .waiting()
                .filter(|operation| operation.kind == OperationKind::CreateVault)
                // The Server applied this one, and whoever changed the credentials wrapped its key
                // again.
                .filter(|operation| !keys_on_server.contains_key(operation.vault_id()))
                .cloned()
                .collect();
            for creation in creations {
                if let Some(work) = wrap_creation_again(&creation, &state.user_id, keys) {
                    if let Some(vault) = work.created_vault() {
                        let (version, wrapped) = (vault.key_version, &vault.encrypted_vault_key);
                        state.note_new_wrapping(&vault.id, version, wrapped);
                    }
                    replace_work(state, &creation, work);
                }
            }
            Ok(())
        });
        let adopted = adopted.await;
        if adopted.is_err() {
            // Another tab has locked or replaced the Account.
            let _ = self.follow_stored(&scope.account_id);
            self.publish_change();
        }
        adopted
    }
}

/// Answers whether every own Vault opens now. A key of another version came with other Items, so only
/// a refresh may bring it.
fn take_newly_wrapped_keys(
    state: &mut AccountState,
    keys_on_server: &KeysOnServer,
    material: &VaultKeyMaterial,
) -> bool {
    let open = |state: &AccountState, vault: &AuthorityVaultRecord| {
        let is_own = is_owner_vault_key(&vault.encrypted_vault_key);
        is_own.then(|| unwrap_vault_key(vault, &state.user_id, material))
    };
    let closed = state.vaults.values();
    let closed = closed.filter(|vault| matches!(open(state, vault), Some(Err(_))));
    let mut open_all = true;
    for vault in closed.cloned().collect::<Vec<_>>() {
        let wrapped_now = keys_on_server
            .get(&vault.id)
            .map(|key| AuthorityVaultRecord {
                encrypted_vault_key: key.clone(),
                ..vault.as_ref().clone()
            });
        // The Server may name another key than the one that this Device trusts. The refresh asks about that.
        let wrapped_now = wrapped_now.filter(|now| {
            let key = open(state, now).and_then(Result::ok);
            key.is_some_and(|key| state.takes_own_key(&now.id, now.key_version, &key))
        });
        match wrapped_now {
            Some(now) => {
                state.note_new_wrapping(&now.id, now.key_version, &now.encrypted_vault_key);
                state.vaults.insert(now.id.clone(), Arc::new(now));
            }
            None => open_all = false,
        }
    }
    open_all
}

fn replace_work(state: &mut AccountState, refused: &OperationRecord, mut work: OperationRecord) {
    work.position = refused.position;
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
    let sealed_under = creation.sealed_under.as_ref()?;
    let key = open_sealing_key(sealed_under, vault_id, user_id, material).ok()?;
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
    state: &AccountState,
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
            let vault_id = operation.vault_id();
            let key = open_sealing_key(sealed_under, vault_id, &state.user_id, material)?;
            open_sealed_item(&key, &item)?
        }
    };
    decode_item_plaintext(&content, &overlay.category)
}

/// The same work under an identity the Server has not decided about.
fn renewed(operation: &OperationRecord) -> OperationRecord {
    OperationRecord {
        operation_id: bittery_crypto_core::generate_uuid(),
        superseded: false,
        applied: false,
        accepted_as: Some(operation.given_id().to_owned()),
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
    let vault_id = operation.vault_id();
    let old_key = open_sealing_key(sealed_under, vault_id, &state.user_id, material).ok()?;
    let new_key = sealing_key(state, vault, material).ok()?;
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
            &old_key,
            &new_key,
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
    work.sealed_under = Some(wrap_sealing_key(vault, &state.user_id, &new_key, material)?);
    if let Some(overlay) = &mut work.overlay {
        overlay.encrypted_data = body["encryptedData"].as_str()?.to_owned();
        overlay.encryption_iv = body["encryptionIv"].as_str()?.to_owned();
    }
    Some(work)
}
