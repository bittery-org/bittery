//! Durable Import batch acceptance.
//!
//! This module is production-reachable today: a host calls `importItems` and the request lands
//! here through ordinary dispatch of `RuntimeRequest::ImportItems`. Rust mints every Item ID,
//! encrypts every draft, freezes one ordered immutable request, and accepts it atomically, so an
//! accepted batch survives a restart from the moment this returns.
//!
//! It is sent like every other Operation.

use super::vault_key::{sealing_key, wrap_sealing_key, VaultKeyMaterial};
use super::*;
use crate::{
    http_transport::{HttpHeader, HttpMethod},
    replica::{ImmutableHttpRequest, OperationKind, OperationRecord, ResourceRef},
    ImportItemDraft,
};
use bittery_crypto_core::{encrypt_with_aad, AadContext};

/// The Server's published Import request body limit, mirrored from
/// `apps/server/src/http/limits.rs::BULK_IMPORT_BYTES`.
///
/// The two crates cannot share a constant, so both sides pin the literal instead:
/// `the_import_limits_are_those_of_the_server` guards it here and
/// `import_request_bounds_match_the_runtime_batch_derivation` guards it there.
///
/// `GET /api/meta` does publish this number, as `bulkImportBytes` alongside `bulkImportItems`,
/// and under ADR 0011 that document is the contract a self-hosted operator consumes. The Runtime
/// deliberately does not read it here: acceptance has to work offline, before any Server has been
/// reached, and the accepted request ceiling is a `const` so the arithmetic can fail
/// the build rather than a request. A self-hosted Server on a different release could publish a
/// smaller bound; consuming `/api/meta` to tighten the budget at run time is a separate decision,
/// not something this constant quietly assumes away.
pub(super) const SERVER_IMPORT_BODY_BYTES: usize = 16 * 1024 * 1024;

/// The existing offline Import body bound leaves one MiB below the Server's 16 MiB limit.
/// Item-count and per-Item ciphertext limits alone could admit an unsendable 200 MiB request.
pub(crate) const MAX_IMPORT_REQUEST_BYTES: usize = 15 * 1024 * 1024;
const _: () = assert!(MAX_IMPORT_REQUEST_BYTES < SERVER_IMPORT_BODY_BYTES);

pub(crate) use crate::wire::import::{ImportRequestBody, ImportRequestItem};

pub(crate) use crate::replica::MAX_IMPORT_ITEMS;

fn invalid_request(message: &str) -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::InvariantViolation, message)
}

impl Runtime {
    pub(super) async fn accept_import_items(
        &self,
        account_id: AccountId,
        vault_id: String,
        drafts: Vec<ImportItemDraft>,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        // Two bounds refuse a batch that could never be sent: the number of Items here, and the
        // size of the request once it is sealed.
        if drafts.len() > MAX_IMPORT_ITEMS {
            return Err(RuntimeError::new(
                RuntimeErrorCode::SizeRejected,
                "an Import batch exceeds its Item bound",
            ));
        }
        let work = self
            .accept_work(&account_id, &cancellation, |state, session, now| {
                prepare_import(state, &session.keys, &vault_id, &drafts, now)
            })
            .await?;
        Ok(RuntimeResponse::ImportBatchAccepted {
            operation_id: work.operation_id,
            vault_id,
            item_ids: work.value,
            replica_revision: work.replica_revision,
        })
    }
}

/// The Items of a batch are not shown before the Server has them. The waiting work is the progress.
pub(super) fn prepare_import(
    state: &AccountState,
    material: &VaultKeyMaterial,
    vault_id: &str,
    drafts: &[ImportItemDraft],
    accepted_at: &str,
) -> Result<(OperationRecord, Vec<String>), RuntimeError> {
    let ids = drafts.iter().map(|_| bittery_crypto_core::generate_uuid());
    let drafts = (drafts, ids.collect());
    prepare_import_as(state, material, vault_id, drafts, accepted_at)
}

/// The same for Items that had an ID before, one for each draft.
pub(super) fn prepare_import_as(
    state: &AccountState,
    material: &VaultKeyMaterial,
    vault_id: &str,
    (drafts, item_ids): (&[ImportItemDraft], Vec<String>),
    accepted_at: &str,
) -> Result<(OperationRecord, Vec<String>), RuntimeError> {
    state.require_vault_accepting_work(vault_id)?;
    let vault = state
        .vault(vault_id)
        .ok_or_else(|| invalid_request("the selected Vault is not visible"))?;
    let vault_key = sealing_key(state, vault, material)?;
    let mut items = Vec::with_capacity(drafts.len());
    for (draft, item_id) in drafts.iter().zip(&item_ids) {
        let plaintext = Zeroizing::new(
            super::create::item_plaintext(&draft.draft)
                .map_err(|_| invalid_request("Import Item draft could not be serialized"))?,
        );
        let sealed = encrypt_with_aad(
            &plaintext,
            &vault_key,
            &AadContext {
                vault_id: vault_id.to_owned(),
                entity_id: item_id.clone(),
                entity_type: "item".into(),
                version: 1,
                user_id: state.user_id.clone(),
            },
        )
        .map_err(|_| invalid_request("Import Item draft could not be encrypted"))?;
        // One oversized Item refuses the batch, so the host can split it out and keep the rest.
        super::create::require_storable_item(&sealed.ciphertext)?;
        items.push(ImportRequestItem {
            item_id: item_id.clone(),
            category: super::create::server_item_category(draft.draft.category()),
            favorite: draft.favorite,
            encrypted_data: sealed.ciphertext,
            encryption_iv: sealed.iv,
            encryption_algorithm: sealed.algorithm,
        });
    }
    let body = serde_json::to_vec(&ImportRequestBody {
        vault_key_version: vault.key_version,
        items,
    })
    .map_err(|_| invalid_request("Import request could not be serialized"))?;
    if body.len() > MAX_IMPORT_REQUEST_BYTES {
        return Err(RuntimeError::new(
            RuntimeErrorCode::SizeRejected,
            "an Import batch exceeds its byte bound",
        ));
    }
    let operation = OperationRecord {
        operation_id: bittery_crypto_core::generate_uuid(),
        accepted_as: None,
        stands_for: Vec::new(),
        accepted_at: accepted_at.to_owned(),
        kind: OperationKind::ImportItems,
        came_from: Vec::new(),
        target: ResourceRef::ImportBatch {
            vault_id: vault_id.to_owned(),
        },
        request: ImmutableHttpRequest {
            method: HttpMethod::Post,
            path: format!("/api/v1/vaults/{vault_id}/item-imports"),
            headers: vec![HttpHeader {
                name: "Content-Type".into(),
                value: "application/json".into(),
            }],
            body,
        },
        overlay: None,
        sealed_under: wrap_sealing_key(vault, &vault_key, material),
        superseded: false,
        applied: false,
        rejected: None,
        position: 0,
    };
    Ok((operation, item_ids))
}
