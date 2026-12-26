//! Accepts a batch of imported Items as one Operation: an ID for each, everything sealed, and one
//! request that never changes. It is stored at once, so it survives a restart from the moment this
//! returns.

use super::vault_key::{sealing_key, wrap_sealing_key, VaultKeyMaterial};
use super::*;
use crate::protocol::ImportBatchAction;
use crate::{
    http_transport::{HttpHeader, HttpMethod},
    replica::{ImmutableHttpRequest, OperationKind, OperationRecord, ResourceRef},
    ImportItemDraft,
};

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

/// Only IDs go into the resume token. No source file, chosen password or Item contents.
struct Batch {
    operation: String,
    items: Vec<String>,
}

impl Batch {
    const PURPOSE: &'static str = "import-batch";
    fn new(count: usize) -> Self {
        Self {
            operation: bittery_crypto_core::generate_uuid(),
            items: (0..count)
                .map(|_| bittery_crypto_core::generate_uuid())
                .collect(),
        }
    }

    fn open(
        state: &AccountState,
        keys: &VaultKeyMaterial,
        count: usize,
        token: &String,
    ) -> Result<Self, RuntimeError> {
        let (operation, items) = sealed_notes::open::<Option<(String, Vec<String>)>>(
            state,
            keys,
            Self::PURPOSE,
            Some(token),
        )
        .filter(|(_, items)| items.len() == count)
        .ok_or_else(|| RuntimeError::invariant("invalid import reservation"))?;
        Ok(Self { operation, items })
    }

    /// The Operation may have aged out or been sealed again. A partial set is
    /// ambiguous and must never cause the whole batch to be sent a second time.
    fn action(&self, state: &AccountState) -> ImportBatchAction {
        use ImportBatchAction::*;
        if state.operation(&self.operation).is_some()
            || state
                .operations
                .values()
                .any(|op| op.accepted_as.as_ref() == Some(&self.operation))
        {
            return Follow;
        }
        let present = self
            .items
            .iter()
            .filter(|id| state.item(id).is_some())
            .count();
        if present == 0 {
            Send
        } else if present == self.items.len() {
            Follow
        } else {
            Unclear
        }
    }
}

impl Runtime {
    pub(super) fn plan_import_batch(
        &self,
        account_id: &AccountId,
        count: usize,
        reservation: Option<String>,
    ) -> Result<RuntimeResponse, RuntimeError> {
        if !(1..=MAX_IMPORT_ITEMS).contains(&count) {
            return Err(RuntimeError::new(
                RuntimeErrorCode::SizeRejected,
                "invalid import size",
            ));
        }
        let session = self.session(account_id)?;
        let state = self.require_snapshot(account_id)?;
        let (batch, reservation, action) = if let Some(token) = reservation {
            let batch = Batch::open(&state, &session.keys, count, &token)?;
            let action = batch.action(&state);
            (batch, token, action)
        } else {
            let batch = Batch::new(count);
            let token = sealed_notes::seal(
                &state,
                &session.keys,
                Batch::PURPOSE,
                &(&batch.operation, &batch.items),
            )?;
            (batch, token, ImportBatchAction::Send)
        };
        Ok(RuntimeResponse::ImportBatchPlanned {
            action,
            operation_id: batch.operation,
            item_ids: batch.items,
            reservation,
        })
    }

    pub(super) async fn accept_import_items(
        &self,
        account_id: AccountId,
        vault_id: String,
        mut drafts: Vec<ImportItemDraft>,
        reservation: Option<String>,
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
                for item in &mut drafts {
                    if let Some(sealed) = item.sealed_passkeys.take() {
                        let crate::ItemDraft::Login(login) = &mut item.draft else {
                            return Err(RuntimeError::invariant("only a Login holds Passkeys"));
                        };
                        login.passkeys =
                            sealed_notes::open::<Option<Vec<crate::protocol::Passkey>>>(
                                state,
                                &session.keys,
                                import_formats::PASSKEYS,
                                Some(&sealed),
                            )
                            .ok_or_else(|| {
                                RuntimeError::invariant("the imported Passkeys could not be opened")
                            })?;
                    }
                }
                let batch = if let Some(token) = &reservation {
                    let batch = Batch::open(state, &session.keys, drafts.len(), token)?;
                    if batch.action(state) != ImportBatchAction::Send {
                        return Err(RuntimeError::invariant("the import was already accepted"));
                    }
                    batch
                } else {
                    Batch::new(drafts.len())
                };
                let (mut operation, ids) = prepare_import_as(
                    state,
                    &session.keys,
                    &vault_id,
                    (&drafts, batch.items),
                    now,
                )?;
                operation.operation_id = batch.operation;
                Ok((operation, ids))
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

/// Seal one batch with the IDs assigned to its drafts.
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
        .ok_or_else(|| RuntimeError::invariant("the selected Vault is not visible"))?;
    let vault_key = sealing_key(state, vault, material)?;
    let mut items = Vec::with_capacity(drafts.len());
    for (draft, item_id) in drafts.iter().zip(&item_ids) {
        // One oversized Item refuses the batch, so the host can split it out and keep the rest.
        let sealed =
            super::create::seal_new_item(state, &vault_key, (vault_id, item_id), &draft.draft)?;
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
    .map_err(|_| RuntimeError::invariant("Import request could not be serialized"))?;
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
        sealed_under: wrap_sealing_key(vault, &state.user_id, &vault_key, material),
        superseded: false,
        applied: false,
        rejected: None,
        position: 0,
    };
    Ok((operation, item_ids))
}
