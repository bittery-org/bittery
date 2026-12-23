//! Sealing accepted work again after its Vault got a new key.
//!
//! The Server refuses content under a replaced key once and for good, so nothing here guesses
//! whether the old request arrived. Accepted work keeps the key it is sealed under. Once authority
//! is refreshed, Core opens the content with that key and seals it under the current one.
//!
//! The new key has to be confirmed first. An owner's wrapped key is authenticated and names its
//! version. A Member's comes from the Server as it is, so it has to open Items this Device already
//! had, to the same content. Without that proof the content stays here, visible as not saved.
use super::bootstrap::{open_sealed_item, SealedItem};
use super::create::{
    create_item_fingerprint, item_operation_fingerprint, rfc3339, ExistingItemIntent,
    UPDATE_ITEM_ROUTE,
};
use super::vault_key::{open_sealing_key, unwrap_vault_key, wrap_sealing_key, VaultKeyMaterial};
use super::*;
use crate::account_keys::{is_owner_vault_key, open_owner_vault_key};
use crate::replica::{
    create_vault_fingerprint, import_items_fingerprint, rewrapped_vault_creation,
    AuthorityItemCategory, AuthorityItemRecord, AuthorityVaultRecord, ImmutableHttpRequest,
    OperationKind, OperationSchedulingState, ReplicaItemRecord, SealedUnder, Sha256Fingerprint,
};
use crate::server_contract::MoveItemBody;
use bittery_crypto_core::{
    encrypt_vault_key_with_muk, re_encrypt_item, AadContext, ItemData, VaultKeyWrapContext,
};
use serde_json::Value;

pub(super) enum Resealed {
    Work(Box<OperationRecord>, Option<Box<ReplicaItemRecord>>),
    /// The authority here is still older than the refusal.
    NotYet,
    /// The new key is not confirmed, or the content does not open. Failed overlays keep it visible.
    Unsaved(Vec<ReplicaItemRecord>),
}

struct Keys {
    old: Zeroizing<Vec<u8>>,
    new: Zeroizing<Vec<u8>>,
}

impl Runtime {
    /// Seals work again that the Server refused because of its key.
    pub(super) fn seal_again(
        &self,
        snapshot: &ReplicaSnapshot,
        operation: &OperationRecord,
    ) -> Resealed {
        let overlay = snapshot
            .items
            .iter()
            .find(|overlay| overlay.operation_id == operation.operation_id);
        let unsaved = || Resealed::Unsaved(self.unsaved_import(snapshot, operation));
        let (Some(vault), Some(sealed_under)) = (
            visible_vault(snapshot, operation.vault_id()),
            &operation.sealed_under,
        ) else {
            return unsaved();
        };
        let Some(material) =
            self.copy_live_vault_key_material(&snapshot.account_id, &snapshot.incarnation)
        else {
            return Resealed::NotYet;
        };
        if vault.key_version <= sealed_under.key_version {
            return Resealed::NotYet;
        }
        let resealed = if operation.kind == OperationKind::MoveItem {
            self.repeat_move(snapshot, operation)
                .map(|(work, overlay)| {
                    let work = OperationRecord {
                        accepted_as: Some(accepted_as(operation)),
                        ..work
                    };
                    (work, Some(overlay))
                })
        } else {
            confirmed_keys(snapshot, vault, sealed_under, &material).and_then(|keys| {
                let (request, request_fingerprint) =
                    seal_request_again(snapshot, operation, overlay, vault.key_version, &keys)?;
                let sealed_under = Some(wrap_sealing_key(vault, &keys.new, &material)?);
                let work = OperationRecord {
                    request,
                    request_fingerprint,
                    sealed_under,
                    ..renewed(operation)
                };
                let overlay = match overlay {
                    Some(overlay) => Some(overlay_of(overlay, &work)?),
                    None => None,
                };
                Some((work, overlay))
            })
        };
        match resealed {
            Some((work, overlay)) => Resealed::Work(Box::new(work), overlay.map(Box::new)),
            None => unsaved(),
        }
    }

    /// Repeats a refused Move for the Item, the files and the target key as they are now. There is
    /// nothing to repeat when the Item left its Vault or is in the Trash.
    fn repeat_move(
        &self,
        snapshot: &ReplicaSnapshot,
        refused: &OperationRecord,
    ) -> Option<(OperationRecord, ReplicaItemRecord)> {
        let body: MoveItemBody = serde_json::from_slice(&refused.request.body).ok()?;
        let generation = snapshot.bootstrap.active_generation.clone()?;
        let item = snapshot
            .bootstrap
            .items
            .get(&(generation, refused.item_id().to_owned()))
            .filter(|item| item.vault_id == body.source_vault_id && item.deleted_at.is_none())?;
        // Repeating a Move must not accept a key that the person did not move to.
        confirmed_keys(
            snapshot,
            visible_vault(snapshot, &body.target_vault_id)?,
            refused.sealed_under.as_ref()?,
            &self.copy_live_vault_key_material(&snapshot.account_id, &snapshot.incarnation)?,
        )?;
        self.prepare_existing_item_operation(
            &without_overlay(snapshot, &refused.operation_id),
            &item.id,
            ExistingItemIntent::Move {
                target_vault_id: body.target_vault_id,
            },
            &rfc3339(self.clock.now_ms().ok()?).ok()?,
        )
        .ok()
    }

    /// A Move that was refused because the Item or its files changed. The refused Operation is
    /// final, so this is a new one, unless it would only repeat what was refused.
    pub(super) fn repeat_changed_move(
        &self,
        captured: &ReplicaSnapshot,
        refused: &OperationRecord,
        item: &AuthorityItemRecord,
    ) -> Option<(OperationRecord, ReplicaItemRecord)> {
        if refused.kind != OperationKind::MoveItem {
            return None;
        }
        let mut current = captured.clone();
        let generation = current.bootstrap.active_generation.clone()?;
        current
            .bootstrap
            .items
            .insert((generation, item.id.clone()), item.clone());
        let (operation, overlay) = self.repeat_move(&current, refused)?;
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
        (operation.request.headers != refused.request.headers
            || files(&operation.request.body) != files(&refused.request.body))
        .then_some((operation, overlay))
    }

    /// An Import has no overlays while it waits. Its Items get one each when it cannot be saved.
    fn unsaved_import(
        &self,
        snapshot: &ReplicaSnapshot,
        operation: &OperationRecord,
    ) -> Vec<ReplicaItemRecord> {
        if operation.kind != OperationKind::ImportItems || operation.sealed_under.is_none() {
            return Vec::new();
        }
        let Ok(body) = super::import::decode_import_request(operation) else {
            return Vec::new();
        };
        let now = self.clock.now_ms().and_then(rfc3339).unwrap_or_default();
        body.items
            .into_iter()
            .map(|item| ReplicaItemRecord {
                account_id: snapshot.account_id.clone(),
                item_id: item.item_id,
                vault_id: operation.vault_id().to_owned(),
                operation_id: operation.operation_id.clone(),
                category: AuthorityItemCategory::from(item.category),
                encrypted_data: item.encrypted_data,
                encryption_iv: item.encryption_iv,
                encryption_algorithm: item.encryption_algorithm,
                encryption_version: 1,
                encrypted_by_user_id: snapshot.user_id.clone(),
                favorite: item.favorite,
                version: 1,
                created_at: now.clone(),
                updated_at: now.clone(),
                deleted_at: None,
                attachments: Vec::new(),
                permanently_deleted: false,
                sealed_under: operation.sealed_under.clone(),
            })
            .collect()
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
    /// answered authority, because the new key is confirmed like for accepted work.
    pub(super) async fn read_replaced_vault_key(
        &self,
        before: &ReplicaSnapshot,
        vault_id: &str,
        cancellation: &RequestCancellation,
    ) -> Result<ReplicaSnapshot, RuntimeError> {
        self.refresh_vault_keys(&before.account_id, cancellation)
            .await?;
        let snapshot = self.require_snapshot(&before.account_id)?;
        let material = self.copy_live_vault_key_material(&before.account_id, &before.incarnation);
        let confirmed = material.is_some_and(|material| {
            let open = |vault: &AuthorityVaultRecord| {
                unwrap_vault_key(vault, &snapshot.user_id, &material).map(Zeroizing::new)
            };
            let vaults = (
                visible_vault(before, vault_id),
                visible_vault(&snapshot, vault_id),
            );
            let (Some(old), Some(new)) = vaults else {
                return false;
            };
            match (open(old), open(new)) {
                (Ok(old_key), Ok(new_key)) => is_confirmed(
                    &snapshot,
                    new,
                    old.key_version,
                    &Keys {
                        old: old_key,
                        new: new_key,
                    },
                ),
                _ => false,
            }
        });
        if snapshot.incarnation != before.incarnation || !confirmed {
            return Err(RuntimeError::new(
                RuntimeErrorCode::VaultKeySuperseded,
                "the new Vault key could not be confirmed",
            ));
        }
        Ok(snapshot)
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
    pub(super) async fn reseal_waiting_vault_creations(
        &self,
        snapshot: ReplicaSnapshot,
        material: &VaultKeyMaterial,
        vaults_on_server: &HashSet<String>,
    ) -> Result<ReplicaSnapshot, RuntimeError> {
        let mutations: Vec<_> = snapshot
            .operations
            .iter()
            .filter(|operation| operation.kind == OperationKind::CreateVault)
            // The Server applied this one, and whoever changed the credentials wrapped its key again.
            .filter(|operation| !vaults_on_server.contains(operation.vault_id()))
            .filter_map(|operation| {
                let request = rewrapped_vault_creation(operation, |encrypted_vault_key| {
                    let opened = open_owner_vault_key(
                        encrypted_vault_key,
                        operation.vault_id(),
                        &snapshot.user_id,
                        &material.master_unlock_key,
                    );
                    if opened.is_ok() {
                        return None;
                    }
                    let key = open_sealing_key(operation.sealed_under.as_ref()?, material).ok()?;
                    encrypt_vault_key_with_muk(
                        &key,
                        &*material.master_unlock_key,
                        &VaultKeyWrapContext::new(operation.vault_id(), &snapshot.user_id, 1),
                    )
                    .ok()
                })?;
                Some(PlanMutation::ReplaceSealedOperation {
                    operation_id: operation.operation_id.clone(),
                    operation: Box::new(OperationRecord {
                        request_fingerprint: create_vault_fingerprint(&request.path, &request.body),
                        request,
                        ..renewed(operation)
                    }),
                    overlay: None,
                })
            })
            .collect();
        if mutations.is_empty() {
            return Ok(snapshot);
        }
        match self
            .replica
            .execute_recomputing(GuardedCommitPlan::new(
                snapshot.account_id,
                snapshot.incarnation,
                snapshot.revision,
                snapshot.lock_epoch,
                mutations,
            ))
            .await?
        {
            RecomputedPlanResult::Applied { snapshot } => Ok(snapshot),
            RecomputedPlanResult::Missing | RecomputedPlanResult::Fenced { .. } => Err(
                startup_invariant("Account changed while its waiting work was sealed again"),
            ),
        }
    }
}

/// Opens accepted content with the current key of its Vault, or with the one it was sealed under.
pub(super) fn decrypt_overlay(
    material: &VaultKeyMaterial,
    user_id: &str,
    vault: &AuthorityVaultRecord,
    overlay: &ReplicaItemRecord,
) -> Result<crate::ItemDraft, RuntimeError> {
    let item = SealedItem::from_overlay(overlay);
    super::bootstrap::decrypt_item(material, user_id, vault, &item, &overlay.category).or_else(
        |error| {
            let sealed_under = overlay.sealed_under.as_ref().ok_or(error)?;
            let key = open_sealing_key(sealed_under, material)?;
            let content = open_sealed_item(&key, &item)?;
            super::bootstrap::decode_item_plaintext(&content, &overlay.category)
        },
    )
}

fn accepted_as(operation: &OperationRecord) -> String {
    let given = operation.accepted_as.as_ref();
    given.unwrap_or(&operation.operation_id).clone()
}

/// The same work under an identity the Server has not decided about.
fn renewed(operation: &OperationRecord) -> OperationRecord {
    OperationRecord {
        operation_id: bittery_crypto_core::generate_uuid(),
        superseded: false,
        accepted_as: Some(accepted_as(operation)),
        scheduling: OperationSchedulingState::default(),
        ..operation.clone()
    }
}

fn visible_vault<'a>(
    snapshot: &'a ReplicaSnapshot,
    vault_id: &str,
) -> Option<&'a AuthorityVaultRecord> {
    let generation = snapshot.bootstrap.active_generation.clone()?;
    let vaults = &snapshot.bootstrap.vaults;
    vaults.get(&(generation, vault_id.to_owned()))
}

/// A refused Move does not own its Item any more.
fn without_overlay(snapshot: &ReplicaSnapshot, operation_id: &str) -> ReplicaSnapshot {
    let mut snapshot = snapshot.clone();
    let owned = |id: &str| id == operation_id;
    snapshot.items.retain(|item| !owned(&item.operation_id));
    snapshot
}

/// The key that content is sealed under, and the current key of its Vault if it is confirmed.
fn confirmed_keys(
    snapshot: &ReplicaSnapshot,
    vault: &AuthorityVaultRecord,
    sealed_under: &SealedUnder,
    material: &VaultKeyMaterial,
) -> Option<Keys> {
    let keys = Keys {
        old: open_sealing_key(sealed_under, material).ok()?,
        new: Zeroizing::new(unwrap_vault_key(vault, &snapshot.user_id, material).ok()?),
    };
    is_confirmed(snapshot, vault, sealed_under.key_version, &keys).then_some(keys)
}

/// Whether the current key of a Vault may take over from the one this Device used before.
fn is_confirmed(
    snapshot: &ReplicaSnapshot,
    vault: &AuthorityVaultRecord,
    old_version: i32,
    keys: &Keys,
) -> bool {
    match vault.key_version.cmp(&old_version) {
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => keys.old == keys.new,
        std::cmp::Ordering::Greater => {
            is_owner_vault_key(&vault.encrypted_vault_key)
                || opens_the_same_items(snapshot, &vault.id, keys)
        }
    }
}

/// Compares the Items of the current authority with those of the generations before it. A refresh
/// keeps these, and they are the only thing here that the old key still opens.
fn opens_the_same_items(snapshot: &ReplicaSnapshot, vault_id: &str, keys: &Keys) -> bool {
    let bootstrap = &snapshot.bootstrap;
    let Some(active) = &bootstrap.active_generation else {
        return false;
    };
    let mut same = false;
    for ((generation, item_id), before) in &bootstrap.items {
        if generation == active || before.vault_id != vault_id {
            continue;
        }
        let Some(now) = bootstrap
            .items
            .get(&(active.clone(), item_id.clone()))
            .filter(|now| {
                now.vault_id == vault_id && now.encryption_version == before.encryption_version
            })
        else {
            continue;
        };
        let Ok(content) = open_sealed_item(&keys.old, &SealedItem::from_authority(before)) else {
            continue;
        };
        match open_sealed_item(&keys.new, &SealedItem::from_authority(now)) {
            Ok(current) if current == content => same = true,
            _ => return false,
        }
    }
    same
}

fn seal_request_again(
    snapshot: &ReplicaSnapshot,
    operation: &OperationRecord,
    overlay: Option<&ReplicaItemRecord>,
    key_version: i32,
    keys: &Keys,
) -> Option<(ImmutableHttpRequest, Sha256Fingerprint)> {
    let mut body: Value = serde_json::from_slice(&operation.request.body).ok()?;
    let encryption_version = overlay.map_or(1, |overlay| overlay.encryption_version);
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
                    user_id: snapshot.user_id.clone(),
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
        seal(&mut body, operation.item_id())?;
    }
    body["vaultKeyVersion"] = key_version.into();
    let body = serde_json::to_vec(&body).ok()?;
    let fingerprint = match operation.kind {
        OperationKind::CreateItem => {
            create_item_fingerprint(operation.vault_id(), operation.item_id(), &body)
        }
        OperationKind::UpdateItem => item_operation_fingerprint(
            operation.kind,
            UPDATE_ITEM_ROUTE,
            operation.item_id(),
            &body,
            encryption_version.checked_sub(1)?,
        ),
        OperationKind::ImportItems => import_items_fingerprint(operation.vault_id(), &body),
        _ => return None,
    };
    let request = ImmutableHttpRequest {
        body,
        ..operation.request.clone()
    };
    Some((request, fingerprint))
}

/// The overlay shows exactly what the new request carries.
fn overlay_of(overlay: &ReplicaItemRecord, work: &OperationRecord) -> Option<ReplicaItemRecord> {
    let body: Value = serde_json::from_slice(&work.request.body).ok()?;
    Some(ReplicaItemRecord {
        operation_id: work.operation_id.clone(),
        encrypted_data: body["encryptedData"].as_str()?.to_owned(),
        encryption_iv: body["encryptionIv"].as_str()?.to_owned(),
        sealed_under: work.sealed_under.clone(),
        ..overlay.clone()
    })
}
