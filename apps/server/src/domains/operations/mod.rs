//! One retained answer per Operation, for the lifetime of the User.
//!
//! An Operation is identified by `(User, Operation ID)` and pinned to a fingerprint of the exact
//! bytes that asked for it. Everything the Server decided about it — the effect, the audit trail,
//! the entity Sync event, the outcome row and the `operation_resolved` event — commits in one
//! transaction, so a client that lost the response can ask again and get the same answer instead
//! of causing a second effect.
//!
//! The wire type is one union tagged on `kind`. A caller recovering from a lost response is
//! precisely the caller that does not yet know what happened, so it cannot pick a per-kind route;
//! it reads `kind`, checks it against its own durable record, and only then reads the result. A
//! `kind` it does not know fails to parse rather than being read as some other Operation's answer.

pub(crate) mod http;
pub(crate) mod rotation;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::{query, query_as, query_scalar, FromRow, PgPool, Postgres, Transaction};
use utoipa::ToSchema;

use crate::{
    config::DeploymentMode,
    db::{
        enums::{
            OperationKind, OperationOutcomeStatus, OperationRejectionCode, SyncEntityType,
            SyncEventType,
        },
        events::{
            begin_sync_event_transaction, generate_resource_id, insert_audit_event,
            insert_sync_event, insert_user_sync_event,
        },
    },
    domains::billing::entitlements::{load_team_billing_entitlement, resolve_share_links_policy},
    domains::vaults::{
        self, CreateItemEffectInput, FavoriteItemEffectInput, ItemEffect, ItemEffectInput,
        MoveItemEffectInput, UpdateItemEffectInput,
    },
    error::AppError,
    shared::transaction::{acquire_advisory_lock, acquire_operation_lock, database_error},
};

/// Pins every fingerprint to this protocol, so bytes hashed under a later one can never collide.
const OPERATION_DISCRIMINATOR: &[u8] = b"bittery.operation.v1";

/// What one Item Operation asked for, and which Domain effect answers it.
///
/// The variants carry the route identity and canonical path values the fingerprint needs, so a
/// handler cannot accidentally fingerprint one route's bytes under another route's name.
pub(crate) enum ItemOperationEffect {
    Create(CreateItemEffectInput),
    Update(UpdateItemEffectInput),
    SetFavorite(FavoriteItemEffectInput),
    Trash(ItemEffectInput),
    Restore(ItemEffectInput),
    Move(MoveItemEffectInput),
    PermanentlyDelete(ItemEffectInput),
}

impl ItemOperationEffect {
    pub(crate) fn kind(&self) -> OperationKind {
        match self {
            Self::Create(_) => OperationKind::CreateItem,
            Self::Update(_) => OperationKind::UpdateItem,
            Self::SetFavorite(_) => OperationKind::SetItemFavorite,
            Self::Trash(_) => OperationKind::TrashItem,
            Self::Restore(_) => OperationKind::RestoreItem,
            Self::Move(_) => OperationKind::MoveItem,
            Self::PermanentlyDelete(_) => OperationKind::PermanentlyDeleteItem,
        }
    }

    /// The canonical route identity, method included: `DELETE` and `PATCH` on one path are two
    /// different Operations and must never share a fingerprint.
    fn route(&self) -> &'static str {
        match self {
            Self::Create(_) => "PUT /api/v1/vaults/{vaultId}/items/{itemId}",
            Self::Update(_) => "PATCH /api/v1/items/{itemId}",
            Self::SetFavorite(_) => "PATCH /api/v1/items/{itemId}/favorite",
            Self::Trash(_) => "DELETE /api/v1/items/{itemId}",
            Self::Restore(_) => "POST /api/v1/items/{itemId}/restore",
            Self::Move(_) => "POST /api/v1/items/{itemId}/moves",
            Self::PermanentlyDelete(_) => "DELETE /api/v1/items/{itemId}/permanent",
        }
    }

    /// The path values, in route order.
    fn path_values(&self) -> Vec<&str> {
        match self {
            Self::Create(input) => vec![input.vault_id.as_str(), input.item_id.as_str()],
            Self::Update(input) => vec![input.item_id.as_str()],
            Self::SetFavorite(input) => vec![input.item_id.as_str()],
            Self::Trash(input) => vec![input.item_id.as_str()],
            Self::Restore(input) => vec![input.item_id.as_str()],
            Self::Move(input) => vec![input.item_id.as_str()],
            Self::PermanentlyDelete(input) => vec![input.item_id.as_str()],
        }
    }

    /// The normalized concurrency precondition, or none where the route has none.
    fn precondition(&self) -> Option<i32> {
        match self {
            Self::Create(_) => None,
            Self::Update(input) => Some(input.expected_version),
            Self::SetFavorite(input) => Some(input.expected_version),
            Self::Trash(input) => Some(input.expected_version),
            Self::Restore(input) => Some(input.expected_version),
            Self::Move(input) => Some(input.expected_version),
            Self::PermanentlyDelete(input) => Some(input.expected_version),
        }
    }

    fn client_id(&self) -> Option<&str> {
        match self {
            Self::Create(input) => input.client_id.as_deref(),
            Self::Update(input) => input.client_id.as_deref(),
            Self::SetFavorite(input) => input.client_id.as_deref(),
            Self::Trash(input) => input.client_id.as_deref(),
            Self::Restore(input) => input.client_id.as_deref(),
            Self::Move(input) => input.client_id.as_deref(),
            Self::PermanentlyDelete(input) => input.client_id.as_deref(),
        }
    }
}

/// What one Item Operation left behind.
///
/// `Applied` retains the affected Item and the version it reached. That is exactly enough for a
/// client that lost its response to tell an applied Operation from a rejected one, and to line the
/// answer up with its own record, without replaying the effect to find out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "status", rename_all = "snake_case")]
pub(crate) enum ItemOperationResult {
    Applied {
        #[serde(rename = "itemId")]
        item_id: String,
        version: i32,
    },
    Rejected {
        code: ItemOperationRejectionCode,
        #[serde(skip_serializing_if = "Option::is_none")]
        details: Option<Value>,
    },
}

/// The Item-only rejection vocabulary. Its OpenAPI name stays stable because Client Runtime has
/// already generated this contract; Share-only failures belong to the Share result instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = OperationRejectionCode)]
pub(crate) enum ItemOperationRejectionCode {
    InvalidCiphertext,
    VaultAccessDenied,
    VaultReadOnly,
    ItemIdConflict,
    ItemNotFound,
    ItemVersionConflict,
    ItemTrashed,
    ItemNotTrashed,
    SourceVaultMismatch,
    TargetVaultAccessDenied,
    TargetVaultReadOnly,
    AttachmentStateConflict,
}

/// The non-secret answer retained for Share creation. The raw token and Share key exist only in
/// the Account-protected Client Replica and can never be reconstructed from this value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "status", rename_all = "snake_case")]
pub(crate) enum CreateShareOperationResult {
    Applied {
        #[serde(rename = "shareLinkId")]
        share_link_id: String,
        #[serde(rename = "baseShareUrl")]
        base_share_url: String,
        #[serde(rename = "expiresAt")]
        expires_at: String,
    },
    Rejected {
        code: CreateShareOperationRejectionCode,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CreateShareOperationRejectionCode {
    ItemNotFound,
    VaultReadOnly,
    ShareEntitlementDenied,
    ShareLimitReached,
}

/// The closed, non-secret answer retained for Vault creation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "status", rename_all = "snake_case")]
pub(crate) enum CreateVaultOperationResult {
    Applied {
        #[serde(rename = "vaultId")]
        vault_id: String,
    },
    Rejected {
        code: CreateVaultOperationRejectionCode,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CreateVaultOperationRejectionCode {
    VaultIdConflict,
    TeamMembershipRequired,
    VaultSharingEntitlementDenied,
    SharedVaultLimitReached,
}

/// Vault mutations retain identity, never a stale metadata snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "status", rename_all = "snake_case")]
pub(crate) enum VaultMutationOperationResult {
    Applied {
        #[serde(rename = "vaultId")]
        vault_id: String,
    },
    Rejected {
        code: VaultMutationOperationRejectionCode,
    },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum VaultMutationOperationRejectionCode {
    VaultAccessDenied,
}

/// The closed retained answer for one Import batch. Runtime dispatch remains gated until Ticket 57.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "status", rename_all = "snake_case")]
pub(crate) enum ImportItemsOperationResult {
    Applied {
        #[serde(rename = "vaultId")]
        vault_id: String,
        #[serde(rename = "importedCount")]
        #[schema(minimum = 0, maximum = 200)]
        imported_count: i32,
    },
    Rejected {
        code: ImportItemsOperationRejectionCode,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ImportItemsOperationRejectionCode {
    InvalidCiphertext,
    VaultAccessDenied,
    VaultReadOnly,
    ItemIdConflict,
}

/// The one retained outcome shape, discriminated by Operation kind.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
// The field rename is spelled out per variant because the OpenAPI generator reads `rename`, not
// serde's `rename_all_fields`, and a schema that disagrees with the wire is worse than no schema.
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum OperationOutcome {
    CreateItem {
        #[serde(rename = "operationId")]
        operation_id: String,
        result: ItemOperationResult,
    },
    UpdateItem {
        #[serde(rename = "operationId")]
        operation_id: String,
        result: ItemOperationResult,
    },
    SetItemFavorite {
        #[serde(rename = "operationId")]
        operation_id: String,
        result: ItemOperationResult,
    },
    TrashItem {
        #[serde(rename = "operationId")]
        operation_id: String,
        result: ItemOperationResult,
    },
    RestoreItem {
        #[serde(rename = "operationId")]
        operation_id: String,
        result: ItemOperationResult,
    },
    MoveItem {
        #[serde(rename = "operationId")]
        operation_id: String,
        result: ItemOperationResult,
    },
    PermanentlyDeleteItem {
        #[serde(rename = "operationId")]
        operation_id: String,
        result: ItemOperationResult,
    },
    CreateShare {
        #[serde(rename = "operationId")]
        operation_id: String,
        result: CreateShareOperationResult,
    },
    CreateVault {
        #[serde(rename = "operationId")]
        operation_id: String,
        result: CreateVaultOperationResult,
    },
    UpdateVault {
        #[serde(rename = "operationId")]
        operation_id: String,
        result: VaultMutationOperationResult,
    },
    DeleteVault {
        #[serde(rename = "operationId")]
        operation_id: String,
        result: VaultMutationOperationResult,
    },
    ImportItems {
        #[serde(rename = "operationId")]
        operation_id: String,
        result: ImportItemsOperationResult,
    },
    CreateVaultMemberRemovalRotationPlans {
        #[serde(rename = "operationId")]
        operation_id: String,
        result: rotation::CreateVaultMemberRemovalRotationPlansResult,
    },
    FinalizeVaultMemberRemovalRotationPlans {
        #[serde(rename = "operationId")]
        operation_id: String,
        result: rotation::FinalizeVaultMemberRemovalRotationPlansResult,
    },
    CreateTeamLeaveRotationPlans {
        #[serde(rename = "operationId")]
        operation_id: String,
        result: rotation::CreateTeamLeaveRotationPlansResult,
    },
    FinalizeTeamLeaveRotationPlans {
        #[serde(rename = "operationId")]
        operation_id: String,
        result: rotation::FinalizeTeamLeaveRotationPlansResult,
    },
    CreateTeamMemberRemovalRotationPlans {
        #[serde(rename = "operationId")]
        operation_id: String,
        result: rotation::CreateTeamMemberRemovalRotationPlansResult,
    },
    FinalizeTeamMemberRemovalRotationPlans {
        #[serde(rename = "operationId")]
        operation_id: String,
        result: rotation::FinalizeTeamMemberRemovalRotationPlansResult,
    },
}

/// What the Server decided about one Operation.
pub(crate) enum Decision {
    AppliedItem {
        item_id: String,
        version: i32,
    },
    /// The fields that the outcome's applied result adds to its status.
    Applied(Value),
    Rejected {
        code: OperationRejectionCode,
        details: Option<Value>,
    },
}

impl Decision {
    pub(crate) fn rejected(code: OperationRejectionCode) -> Self {
        Self::Rejected {
            code,
            details: None,
        }
    }

    pub(crate) fn is_applied(&self) -> bool {
        !matches!(self, Self::Rejected { .. })
    }

    /// The closed result type of the kind refuses a payload or a rejection of another kind.
    fn into_outcome(
        self,
        kind: OperationKind,
        operation_id: &str,
    ) -> Result<OperationOutcome, AppError> {
        let result = match self {
            Self::AppliedItem { item_id, version } => {
                json!({ "status": "applied", "itemId": item_id, "version": version })
            }
            Self::Applied(mut fields) => {
                fields["status"] = json!("applied");
                fields
            }
            Self::Rejected {
                code,
                details: None,
            } => json!({ "status": "rejected", "code": code }),
            Self::Rejected { code, details } => {
                json!({ "status": "rejected", "code": code, "details": details })
            }
        };
        serde_json::from_value(
            json!({ "kind": kind, "operationId": operation_id, "result": result }),
        )
        .map_err(|_| AppError::internal("Operation outcome violates the contract of its kind"))
    }
}

pub(crate) struct ItemOperationInput {
    pub(crate) operation_id: String,
    pub(crate) user_id: String,
    pub(crate) effect: ItemOperationEffect,
    pub(crate) raw_body: Vec<u8>,
}

pub(crate) struct CreateShareOperationInput {
    pub(crate) operation_id: String,
    pub(crate) user_id: String,
    pub(crate) item_id: String,
    pub(crate) raw_body: Vec<u8>,
    pub(crate) token_hash: String,
    pub(crate) access_mode: crate::db::enums::ShareLinkAccessMode,
    pub(crate) is_one_time_use: bool,
    pub(crate) expires_at: time::OffsetDateTime,
    pub(crate) allowed_emails: Option<Vec<String>>,
    pub(crate) encrypted_item_data: String,
    pub(crate) encryption_iv: String,
    pub(crate) encrypted_share_key: String,
    pub(crate) share_key_iv: String,
    pub(crate) client_id: Option<String>,
    pub(crate) deployment_mode: DeploymentMode,
    pub(crate) base_share_url: String,
}

#[derive(FromRow)]
struct ShareItemAccessRow {
    item_id: String,
    vault_id: String,
    role: crate::db::enums::VaultRole,
    version: i32,
}

#[derive(FromRow)]
struct StoredOutcomeRow {
    operation_kind: OperationKind,
    request_fingerprint: Vec<u8>,
    result_status: OperationOutcomeStatus,
    entity_id: Option<String>,
    entity_version: Option<i32>,
    rejection_code: Option<OperationRejectionCode>,
    rejection_details: Option<Value>,
    applied_payload: Option<Value>,
}

pub(crate) enum OperationResolution {
    Outcome {
        outcome: OperationOutcome,
        newly_committed: bool,
    },
    IdReused,
}

/// Hashes the immutable request: protocol, kind, route, path values, exact body bytes, and the
/// concurrency precondition. Bearer token, Session, client ID and tracing headers are excluded,
/// because the same work sent from a renewed Session is the same work.
pub(crate) fn operation_fingerprint(
    kind: OperationKind,
    route: &str,
    path_values: &[&str],
    body: &[u8],
    precondition: Option<i32>,
) -> [u8; 32] {
    let precondition = precondition.map(|version| version.to_string());
    let mut hasher = Sha256::new();
    let mut part = |value: &[u8]| {
        hasher.update((value.len() as u64).to_be_bytes());
        hasher.update(value);
    };
    part(OPERATION_DISCRIMINATOR);
    part(kind.as_str().as_bytes());
    part(route.as_bytes());
    for value in path_values {
        part(value.as_bytes());
    }
    part(body);
    part(precondition.unwrap_or_default().as_bytes());
    hasher.finalize().into()
}

/// Hashes one Import batch: protocol, kind, the concrete route, and the exact ordered body bytes.
///
impl StoredOutcomeRow {
    fn into_outcome(self, operation_id: &str) -> Result<OperationOutcome, AppError> {
        let decision = match (self.result_status, self.entity_id, self.entity_version) {
            (OperationOutcomeStatus::Applied, Some(item_id), Some(version)) => {
                Decision::AppliedItem { item_id, version }
            }
            (OperationOutcomeStatus::Applied, ..) => {
                Decision::Applied(self.applied_payload.unwrap_or_else(|| json!({})))
            }
            (OperationOutcomeStatus::Rejected, ..) => Decision::Rejected {
                code: self
                    .rejection_code
                    .ok_or_else(|| AppError::internal("Stored rejected Operation has no code"))?,
                details: self.rejection_details,
            },
        };
        decision.into_outcome(self.operation_kind, operation_id)
    }
}

async fn load_outcome<'e>(
    executor: impl sqlx::Executor<'e, Database = sqlx::Postgres>,
    user_id: &str,
    operation_id: &str,
) -> Result<Option<StoredOutcomeRow>, AppError> {
    query_as::<_, StoredOutcomeRow>(
        "SELECT operation_kind::text AS operation_kind, request_fingerprint, result_status::text AS result_status, entity_id, entity_version, rejection_code::text AS rejection_code, rejection_details, applied_payload FROM operation_outcome WHERE user_id = $1 AND operation_id = $2",
    )
    .bind(user_id)
    .bind(operation_id)
    .fetch_optional(executor)
    .await
    .map_err(|error| database_error(error, "Failed to load Operation outcome"))
}

pub(crate) async fn get_operation_outcome(
    pool: &PgPool,
    user_id: &str,
    operation_id: &str,
) -> Result<Option<OperationOutcome>, AppError> {
    load_outcome(pool, user_id, operation_id)
        .await?
        .map(|row| row.into_outcome(operation_id))
        .transpose()
}

/// Who asks, under which ID, and for exactly what.
pub(crate) struct Operation<'a> {
    pub(crate) id: &'a str,
    pub(crate) user_id: &'a str,
    pub(crate) kind: OperationKind,
    pub(crate) fingerprint: [u8; 32],
    pub(crate) client_id: Option<&'a str>,
}

/// Opens an Operation that has no decision yet, or answers with the one it has.
///
/// The given transaction already holds the Sync order. Whoever gets it back applies the effect and
/// calls [`finish_operation`]. Dropping it instead undoes everything, so the same request may be
/// sent again: the effect happens at most once per `(User, Operation ID)`.
pub(crate) async fn begin_operation<'t>(
    mut transaction: Transaction<'t, Postgres>,
    operation: &Operation<'_>,
) -> Result<Result<Transaction<'t, Postgres>, OperationResolution>, AppError> {
    acquire_operation_lock(
        &mut *transaction,
        operation.user_id,
        operation.id,
        "Failed to serialize Operation",
    )
    .await?;
    let Some(row) = load_outcome(&mut *transaction, operation.user_id, operation.id).await? else {
        return Ok(Ok(transaction));
    };
    // Nothing was written. Ending the transaction here releases the Sync order at once.
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to replay Operation outcome"))?;
    Ok(Err(if row.request_fingerprint != operation.fingerprint {
        OperationResolution::IdReused
    } else {
        OperationResolution::Outcome {
            outcome: row.into_outcome(operation.id)?,
            newly_committed: false,
        }
    }))
}

/// Commits the effect together with the retained decision and the event about it.
pub(crate) async fn finish_operation(
    mut transaction: Transaction<'_, Postgres>,
    operation: &Operation<'_>,
    decision: Decision,
) -> Result<OperationResolution, AppError> {
    retain_decision(&mut transaction, operation, &decision).await?;
    insert_user_sync_event(
        &mut transaction,
        SyncEventType::OperationResolved,
        operation.id,
        SyncEntityType::Operation,
        operation.user_id,
        1,
        operation.client_id,
        None,
    )
    .await?;
    let outcome = decision.into_outcome(operation.kind, operation.id)?;
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to commit Operation outcome"))?;
    Ok(OperationResolution::Outcome {
        outcome,
        newly_committed: true,
    })
}

async fn retain_decision(
    transaction: &mut Transaction<'_, Postgres>,
    operation: &Operation<'_>,
    decision: &Decision,
) -> Result<(), AppError> {
    let mut row = StoredOutcomeRow {
        operation_kind: operation.kind,
        request_fingerprint: operation.fingerprint.to_vec(),
        result_status: OperationOutcomeStatus::Applied,
        entity_id: None,
        entity_version: None,
        rejection_code: None,
        rejection_details: None,
        applied_payload: None,
    };
    match decision {
        Decision::AppliedItem { item_id, version } => {
            row.entity_id = Some(item_id.clone());
            row.entity_version = Some(*version);
        }
        Decision::Applied(fields) => row.applied_payload = Some(fields.clone()),
        Decision::Rejected { code, details } => {
            row.result_status = OperationOutcomeStatus::Rejected;
            row.rejection_code = Some(*code);
            row.rejection_details = details.clone();
        }
    }
    query("INSERT INTO operation_outcome (user_id, operation_id, operation_kind, request_fingerprint, result_status, entity_id, entity_version, rejection_code, rejection_details, applied_payload) VALUES ($1, $2, $3::operation_kind, $4, $5::operation_outcome_status, $6, $7, $8::operation_rejection_code, $9, $10)")
        .bind(operation.user_id)
        .bind(operation.id)
        .bind(row.operation_kind)
        .bind(row.request_fingerprint)
        .bind(row.result_status)
        .bind(row.entity_id)
        .bind(row.entity_version)
        .bind(row.rejection_code)
        .bind(row.rejection_details)
        .bind(row.applied_payload)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to retain Operation outcome"))?;
    Ok(())
}

/// Audits a refusal that has no other row to hang on than the Operation itself.
pub(crate) async fn reject_operation(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
    operation_id: &str,
    audit_action: &str,
    code: OperationRejectionCode,
) -> Result<Decision, AppError> {
    insert_audit_event(
        &mut **transaction,
        &generate_resource_id("audit"),
        user_id,
        audit_action,
        "operation",
        operation_id,
        Some(json!({ "code": code })),
    )
    .await?;
    Ok(Decision::rejected(code))
}

pub(crate) async fn execute_item_operation(
    pool: &PgPool,
    deployment_mode: DeploymentMode,
    input: ItemOperationInput,
) -> Result<OperationResolution, AppError> {
    let ItemOperationInput {
        operation_id,
        user_id,
        effect,
        raw_body,
    } = input;
    let transaction = begin_sync_event_transaction(pool)
        .await
        .map_err(|error| database_error(error, "Failed to start Item Operation"))?;
    let client_id = effect.client_id().map(str::to_owned);
    let operation = Operation {
        id: &operation_id,
        user_id: &user_id,
        kind: effect.kind(),
        fingerprint: operation_fingerprint(
            effect.kind(),
            effect.route(),
            &effect.path_values(),
            &raw_body,
            effect.precondition(),
        ),
        client_id: client_id.as_deref(),
    };
    let mut transaction = match begin_operation(transaction, &operation).await? {
        Ok(transaction) => transaction,
        Err(decided) => return Ok(decided),
    };
    let effect = match effect {
        ItemOperationEffect::Create(input) => {
            vaults::apply_create_item(&mut transaction, &user_id, input).await?
        }
        ItemOperationEffect::Update(input) => {
            vaults::apply_update_item(&mut transaction, &user_id, input).await?
        }
        ItemOperationEffect::SetFavorite(input) => {
            vaults::apply_set_item_favorite(&mut transaction, &user_id, input).await?
        }
        ItemOperationEffect::Trash(input) => {
            vaults::apply_trash_item(&mut transaction, &user_id, input).await?
        }
        ItemOperationEffect::Restore(input) => {
            vaults::apply_restore_item(&mut transaction, &user_id, input).await?
        }
        ItemOperationEffect::Move(input) => {
            vaults::apply_move_item(&mut transaction, deployment_mode, &user_id, input).await?
        }
        ItemOperationEffect::PermanentlyDelete(input) => {
            vaults::apply_permanently_delete_item(&mut transaction, &user_id, input).await?
        }
    };
    let decision = match effect {
        ItemEffect::Applied { item_id, version } => Decision::AppliedItem { item_id, version },
        ItemEffect::Rejected(code) => Decision::rejected(code),
    };
    finish_operation(transaction, &operation, decision).await
}

/// Creates a Share from hashes and ciphertext. The retained answer holds no secret.
pub(crate) async fn execute_create_share_operation(
    pool: &PgPool,
    input: CreateShareOperationInput,
) -> Result<OperationResolution, AppError> {
    let transaction = begin_sync_event_transaction(pool)
        .await
        .map_err(|error| database_error(error, "Failed to start Share Operation"))?;
    let operation = Operation {
        id: &input.operation_id,
        user_id: &input.user_id,
        kind: OperationKind::CreateShare,
        fingerprint: operation_fingerprint(
            OperationKind::CreateShare,
            "POST /api/v1/items/{itemId}/share-links",
            &[&input.item_id],
            &input.raw_body,
            None,
        ),
        client_id: input.client_id.as_deref(),
    };
    let mut transaction = match begin_operation(transaction, &operation).await? {
        Ok(transaction) => transaction,
        Err(decided) => return Ok(decided),
    };
    let decision = apply_create_share(&mut transaction, &input).await?;
    finish_operation(transaction, &operation, decision).await
}

async fn reject_share(
    transaction: &mut Transaction<'_, Postgres>,
    input: &CreateShareOperationInput,
    code: OperationRejectionCode,
) -> Result<Decision, AppError> {
    reject_operation(
        transaction,
        &input.user_id,
        &input.operation_id,
        "share_create_rejected",
        code,
    )
    .await
}

async fn apply_create_share(
    transaction: &mut Transaction<'_, Postgres>,
    input: &CreateShareOperationInput,
) -> Result<Decision, AppError> {
    let access = query_as::<_, ShareItemAccessRow>(
        "SELECT i.id AS item_id, i.vault_id, vk.role::text AS role, i.version FROM item i INNER JOIN vault_key vk ON vk.vault_id = i.vault_id AND vk.user_id = $1 WHERE i.id = $2 LIMIT 1",
    )
    .bind(&input.user_id)
    .bind(&input.item_id)
    .fetch_optional(&mut **transaction)
    .await
    .map_err(|error| database_error(error, "Failed to load Share Item access"))?;
    let Some(access) = access else {
        return reject_share(transaction, input, OperationRejectionCode::ItemNotFound).await;
    };
    if !access.role.can_write() {
        return reject_share(transaction, input, OperationRejectionCode::VaultReadOnly).await;
    }
    if !input.deployment_mode.is_self_hosted() {
        let actor = load_team_billing_entitlement(
            &mut **transaction,
            &input.user_id,
            "Failed to load Share entitlements",
        )
        .await?;
        let Some((team_id, policy)) = actor.and_then(|actor| {
            let policy = resolve_share_links_policy(
                input.deployment_mode.as_str(),
                actor.billing_plan,
                actor.billing_status,
            );
            Some((actor.team_id?, policy)).filter(|(_, policy)| policy.enabled)
        }) else {
            return reject_share(
                transaction,
                input,
                OperationRejectionCode::ShareEntitlementDenied,
            )
            .await;
        };
        if let Some(limit) = policy.max_active_links {
            acquire_advisory_lock(
                &mut **transaction,
                &format!("share-links:{team_id}"),
                "Failed to lock Share link scope",
            )
            .await?;
            let active = query_scalar::<_, i64>(
                "SELECT COUNT(*)::bigint FROM share_link sl INNER JOIN \"user\" u ON sl.created_by_id = u.id WHERE u.team_id = $1 AND sl.status = 'active' AND sl.expires_at > $2 AND (sl.max_access_count IS NULL OR sl.access_count < sl.max_access_count)",
            )
            .bind(&team_id)
            .bind(time::OffsetDateTime::now_utc())
            .fetch_one(&mut **transaction)
            .await
            .map_err(|error| database_error(error, "Failed to count active Share links"))?;
            if active >= limit {
                return reject_share(
                    transaction,
                    input,
                    OperationRejectionCode::ShareLimitReached,
                )
                .await;
            }
        }
    }

    let share_link_id = generate_resource_id("share_link");
    query(
        "INSERT INTO share_link (id, item_id, created_by_id, token_hash, access_mode, is_one_time_use, encrypted_item_data, encryption_iv, encrypted_share_key, share_key_iv, max_access_count, expires_at) VALUES ($1, $2, $3, $4, $5::share_link_access_mode, $6, $7, $8, $9, $10, $11, $12)",
    )
    .bind(&share_link_id)
    .bind(&access.item_id)
    .bind(&input.user_id)
    .bind(&input.token_hash)
    .bind(input.access_mode)
    .bind(input.is_one_time_use)
    .bind(&input.encrypted_item_data)
    .bind(&input.encryption_iv)
    .bind(&input.encrypted_share_key)
    .bind(&input.share_key_iv)
    .bind(if input.is_one_time_use { Some(1_i32) } else { None })
    .bind(input.expires_at)
    .execute(&mut **transaction)
    .await
    .map_err(|error| database_error(error, "Failed to insert Share link"))?;
    if input.access_mode == crate::db::enums::ShareLinkAccessMode::EmailRestricted {
        for email in input.allowed_emails.as_ref().into_iter().flatten() {
            query("INSERT INTO share_link_allowed_email (id, share_link_id, email) VALUES ($1, $2, $3)")
                .bind(generate_resource_id("share_email"))
                .bind(&share_link_id)
                .bind(email.to_ascii_lowercase())
                .execute(&mut **transaction)
                .await
                .map_err(|error| database_error(error, "Failed to insert Share allowed email"))?;
        }
    }
    insert_audit_event(
        &mut **transaction,
        &generate_resource_id("audit"),
        &input.user_id,
        "share_created",
        "share_link",
        &share_link_id,
        None,
    )
    .await?;
    insert_sync_event(
        transaction,
        SyncEventType::ItemUpdated,
        &access.item_id,
        SyncEntityType::Item,
        &access.vault_id,
        &input.user_id,
        access.version,
        input.client_id.as_deref(),
        None,
    )
    .await?;
    Ok(Decision::Applied(json!({
        "shareLinkId": share_link_id,
        "baseShareUrl": input.base_share_url,
        "expiresAt": crate::config::format_timestamp(input.expires_at),
    })))
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
