//! Replacing the key of one Vault.
//!
//! A plan records what the new key has to cover. The client reads that in pages, seals it again and
//! uploads the results; finalization compares the plan with the Vault and applies it in one
//! transaction. Rotation replaces keys, not content, so no Item or envelope version changes.
//!
//! Every step belongs to the User who created the plan, and every step checks again that this User
//! owns or administers the Vault.
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{PgPool, Postgres, Transaction};
use std::collections::HashMap;
use time::{Duration, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    access::load_vault_access,
    key::{
        is_storable_ciphertext, validate_own_vault_key, validate_vault_key_for_member,
        ENCRYPTED_VAULT_KEY_MAX_BYTES,
    },
};
use crate::{
    db::{
        enums::{SyncEventType, VaultKeyRotationManifestKind as RecordKind},
        events::{begin_sync_event_transaction, insert_sync_event, insert_vault_audit_event},
    },
    error::AppError,
    http::limits::ITEM_CIPHERTEXT_BYTES,
    shared::transaction::{acquire_advisory_lock, database_error},
};

const IDLE_LIFETIME: Duration = Duration::minutes(30);
const ABSOLUTE_LIFETIME: Duration = Duration::hours(24);
const MAX_PAGE_RECORDS: usize = 100;
/// What a page of several records may hold. A single record may be larger: an Item of the largest
/// allowed size is a page of its own.
const PAGE_BYTES: i64 = 512 * 1024;
pub(crate) const MAX_CLEANUP_BATCH: u32 = 500;

const FAILED: &str = "Vault key rotation failed";

fn failed(error: sqlx::Error) -> AppError {
    database_error(error, FAILED)
}

/// A transaction with a deadline for each statement. Without it, a request that nobody waits for any
/// more goes on in the database, and a large Vault can keep it busy for long.
async fn begin_bounded(pool: &PgPool) -> Result<Transaction<'_, Postgres>, AppError> {
    let mut transaction = pool.begin().await.map_err(failed)?;
    sqlx::query("SET LOCAL statement_timeout = '30s'")
        .execute(&mut *transaction)
        .await
        .map_err(failed)?;
    Ok(transaction)
}

fn stale(reason: &'static str) -> AppError {
    AppError::conflict(format!("The rotation plan is stale: {reason}"))
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RotationPlan {
    pub id: String,
    #[schema(minimum = 1)]
    pub expected_key_version: i32,
    /// The caller's own wrapped key of exactly that version.
    #[schema(max_length = 2048)]
    pub encrypted_vault_key: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PreparationRecord {
    pub id: String,
    pub expected_version: i32,
    pub payload: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PreparationPage {
    pub records: Vec<PreparationRecord>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct StagedOutput {
    pub id: String,
    pub payload: String,
}

#[derive(Debug, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RotationResult {
    pub vault_id: String,
    #[schema(minimum = 1)]
    pub key_version: i32,
}

/// What the client uploads for one record. Finalization reads exactly these fields, so all of them
/// have to be there, whatever is in them.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MemberOutput {
    encrypted_vault_key: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ItemOutput {
    encrypted_data: String,
    encryption_iv: String,
    encryption_algorithm: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AttachmentOutput {
    encrypted_attachment_key: String,
    attachment_key_iv: String,
    attachment_key_algorithm: String,
    envelope_version: i32,
}

struct PlanRow {
    vault_id: String,
    expected_key_version: i32,
    completed: bool,
}

/// Every step passes here: the plan exists, belongs to this User, and this User still manages the
/// Vault. The row stays locked, so the steps of one plan follow each other.
async fn load_plan(
    transaction: &mut Transaction<'_, Postgres>,
    plan_id: &str,
    user_id: &str,
) -> Result<PlanRow, AppError> {
    let plan = sqlx::query_as!(
        PlanRow,
        r#"SELECT vault_id, expected_key_version, completed_at IS NOT NULL AS "completed!"
           FROM vault_key_rotation_plan
           WHERE id = $1 AND initiator_user_id = $2 AND absolute_expires_at > now()
             AND (completed_at IS NOT NULL OR idle_expires_at > now())
           FOR UPDATE"#,
        plan_id,
        user_id,
    )
    .fetch_optional(&mut **transaction)
    .await
    .map_err(failed)?
    .ok_or_else(|| AppError::not_found("Rotation plan not found"))?;
    assert_manages_vault(transaction, &plan.vault_id, user_id).await?;
    Ok(plan)
}

async fn load_open_plan(
    transaction: &mut Transaction<'_, Postgres>,
    plan_id: &str,
    user_id: &str,
) -> Result<(), AppError> {
    if load_plan(transaction, plan_id, user_id).await?.completed {
        return Err(AppError::conflict("The rotation plan is completed"));
    }
    sqlx::query!(
        "UPDATE vault_key_rotation_plan SET idle_expires_at = LEAST($2, absolute_expires_at) WHERE id = $1",
        plan_id,
        OffsetDateTime::now_utc() + IDLE_LIFETIME,
    )
    .execute(&mut **transaction)
    .await
    .map_err(failed)?;
    Ok(())
}

async fn assert_manages_vault(
    transaction: &mut Transaction<'_, Postgres>,
    vault_id: &str,
    user_id: &str,
) -> Result<(), AppError> {
    let access = load_vault_access(&mut **transaction, vault_id, user_id).await?;
    if access.role.can_manage() {
        Ok(())
    } else {
        Err(AppError::forbidden(
            "Only the vault owner or an admin can replace its key",
        ))
    }
}

/// Copies what the new key has to cover. The copy may take long, so it does not hold up other writes:
/// it is one statement, which sees one state of the Vault, and finalization compares everything.
///
/// A User has one open plan for a Vault. A new one replaces it.
pub(crate) async fn create_plan(
    pool: &PgPool,
    user_id: &str,
    vault_id: &str,
) -> Result<RotationPlan, AppError> {
    let mut transaction = begin_bounded(pool).await?;
    acquire_advisory_lock(
        &mut *transaction,
        &format!("key-rotation-plan:{}:{user_id}:{vault_id}", user_id.len()),
        FAILED,
    )
    .await?;
    assert_manages_vault(&mut transaction, vault_id, user_id).await?;
    sqlx::query!(
        "DELETE FROM vault_key_rotation_plan WHERE initiator_user_id = $1 AND vault_id = $2 AND completed_at IS NULL",
        user_id,
        vault_id,
    )
    .execute(&mut *transaction)
    .await
    .map_err(failed)?;
    let id = Uuid::new_v4().to_string();
    let now = OffsetDateTime::now_utc();
    let current = sqlx::query!(
        r#"WITH current AS (
               SELECT v.key_version, vk.encrypted_vault_key
               FROM vault v JOIN vault_key vk ON vk.vault_id = v.id
               WHERE v.id = $2 AND vk.user_id = $3
           ), plan AS (
               INSERT INTO vault_key_rotation_plan (id, vault_id, initiator_user_id, expected_key_version, idle_expires_at, absolute_expires_at)
               SELECT $1, $2, $3, key_version, $4, $5 FROM current
           ), records AS (
           INSERT INTO vault_key_rotation_plan_record (plan_id, kind, entity_id, expected_version, input)
           SELECT $1, 'member'::vault_key_rotation_manifest_kind, vk.user_id, current.key_version,
                  json_build_object(
                      'userId', vk.user_id,
                      'publicKey', u.public_key,
                      'role', vk.role,
                      'ownWrappedKey', CASE WHEN vk.user_id = $3 THEN vk.encrypted_vault_key END
                  )::text
           FROM vault_key vk JOIN "user" u ON u.id = vk.user_id CROSS JOIN current
           WHERE vk.vault_id = $2
           UNION ALL
           SELECT $1, 'item', i.id, i.version,
                  json_build_object(
                      'id', i.id,
                      'vaultId', i.vault_id,
                      'encryptedData', i.encrypted_data,
                      'encryptionIv', i.encryption_iv,
                      'encryptionAlgorithm', i.encryption_algorithm,
                      'encryptionVersion', i.encryption_version,
                      'encryptedByUserId', i.encrypted_by_user_id
                  )::text
           FROM item i WHERE i.vault_id = $2
           UNION ALL
           SELECT $1, 'attachment', a.id, a.envelope_version,
                  json_build_object(
                      'attachmentId', a.id,
                      'vaultId', a.vault_id,
                      'uploadedBy', a.uploaded_by,
                      'encryptedAttachmentKey', a.encrypted_attachment_key,
                      'attachmentKeyIv', a.attachment_key_iv,
                      'attachmentKeyAlgorithm', a.attachment_key_algorithm,
                      'envelopeVersion', a.envelope_version
                  )::text
           FROM item_attachment a WHERE a.vault_id = $2
           )
           SELECT key_version, encrypted_vault_key FROM current"#,
        &id,
        vault_id,
        user_id,
        now + IDLE_LIFETIME,
        now + ABSOLUTE_LIFETIME,
    )
    .fetch_one(&mut *transaction)
    .await
    .map_err(failed)?;
    transaction.commit().await.map_err(failed)?;
    Ok(RotationPlan {
        id,
        expected_key_version: current.key_version,
        encrypted_vault_key: current.encrypted_vault_key,
    })
}

/// Pages are in byte order whatever language rules the database sorts by, because Core checks that.
pub(crate) async fn read_preparation_page(
    pool: &PgPool,
    user_id: &str,
    plan_id: &str,
    kind: RecordKind,
    cursor: Option<&str>,
    requested_limit: usize,
) -> Result<PreparationPage, AppError> {
    let mut transaction = pool.begin().await.map_err(failed)?;
    load_open_plan(&mut transaction, plan_id, user_id).await?;
    let records = sqlx::query_as!(
        PreparationRecord,
        r#"SELECT entity_id AS id, expected_version, input AS payload
           FROM (SELECT entity_id, expected_version, input,
                        octet_length(input) AS bytes,
                        SUM(octet_length(input)) OVER (ORDER BY entity_id COLLATE "C") AS total
                 FROM (SELECT entity_id, expected_version, input
                       FROM vault_key_rotation_plan_record
                       WHERE plan_id = $1 AND kind = $2::vault_key_rotation_manifest_kind AND entity_id COLLATE "C" > $3
                       ORDER BY entity_id COLLATE "C" LIMIT $4) candidate) page
           WHERE total <= $5 OR total = bytes
           ORDER BY entity_id COLLATE "C""#,
        plan_id,
        kind as _,
        cursor.unwrap_or(""),
        requested_limit.clamp(1, MAX_PAGE_RECORDS) as i64,
        PAGE_BYTES,
    )
    .fetch_all(&mut *transaction)
    .await
    .map_err(failed)?;
    let last = records.last().map(|record| record.id.clone());
    let more = sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM vault_key_rotation_plan_record WHERE plan_id = $1 AND kind = $2::vault_key_rotation_manifest_kind AND entity_id COLLATE "C" > $3) AS "more!""#,
        plan_id,
        kind as _,
        last.as_deref(),
    )
    .fetch_one(&mut *transaction)
    .await
    .map_err(failed)?;
    transaction.commit().await.map_err(failed)?;
    Ok(PreparationPage {
        next_cursor: last.filter(|_| more),
        records,
    })
}

/// Stores outputs. Sending the same output again is harmless; a different one is refused.
pub(crate) async fn stage_outputs(
    pool: &PgPool,
    user_id: &str,
    plan_id: &str,
    kind: RecordKind,
    outputs: &[StagedOutput],
) -> Result<(), AppError> {
    if outputs.is_empty() || outputs.len() > MAX_PAGE_RECORDS {
        return Err(AppError::bad_request("Invalid staged output page size"));
    }
    let mut transaction = pool.begin().await.map_err(failed)?;
    load_open_plan(&mut transaction, plan_id, user_id).await?;
    let ids: Vec<String> = outputs.iter().map(|output| output.id.clone()).collect();
    let planned: HashMap<String, i32> = sqlx::query!(
        "SELECT entity_id, expected_version FROM vault_key_rotation_plan_record WHERE plan_id = $1 AND kind = $2::vault_key_rotation_manifest_kind AND entity_id = ANY($3)",
        plan_id,
        kind as _,
        &ids,
    )
    .fetch_all(&mut *transaction)
    .await
    .map_err(failed)?
    .into_iter()
    .map(|record| (record.entity_id, record.expected_version))
    .collect();
    for output in outputs {
        let expected_version = *planned
            .get(&output.id)
            .ok_or_else(|| AppError::bad_request("Staged output is not part of the plan"))?;
        let is_own = output.id == user_id;
        validate_output(kind, &output.payload, expected_version, is_own)?;
    }
    if kind == RecordKind::Item {
        assert_no_larger(&mut transaction, outputs).await?;
    }
    let payloads: Vec<String> = outputs
        .iter()
        .map(|output| output.payload.clone())
        .collect();
    let stored = sqlx::query!(
        "UPDATE vault_key_rotation_plan_record record SET output = given.payload FROM unnest($3::text[], $4::text[]) AS given(id, payload) WHERE record.plan_id = $1 AND record.kind = $2::vault_key_rotation_manifest_kind AND record.entity_id = given.id AND (record.output IS NULL OR record.output = given.payload)",
        plan_id,
        kind as _,
        &ids,
        &payloads,
    )
    .execute(&mut *transaction)
    .await
    .map_err(failed)?;
    if stored.rows_affected() != outputs.len() as u64 {
        return Err(AppError::conflict(
            "Staged output conflicts with an earlier upload",
        ));
    }
    transaction.commit().await.map_err(failed)
}

/// Another key makes no content longer. So a rotation takes no room, and a Vault that is full can have one. An Item that
/// changes after this ends the plan.
async fn assert_no_larger(
    transaction: &mut Transaction<'_, Postgres>,
    outputs: &[StagedOutput],
) -> Result<(), AppError> {
    let (ids, payloads): (Vec<&str>, Vec<&str>) = outputs
        .iter()
        .map(|output| (&*output.id, &*output.payload))
        .unzip();
    let grows: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM unnest($1::text[], $2::text[]) AS given(id, payload) JOIN item ON item.id = given.id WHERE octet_length(given.payload::jsonb->>'encryptedData') > octet_length(item.encrypted_data))",
    )
    .bind(&ids)
    .bind(&payloads)
    .fetch_one(&mut **transaction)
    .await
    .map_err(failed)?;
    if grows {
        return Err(AppError::bad_request("Invalid staged output"));
    }
    Ok(())
}

/// Content that nobody can open comes back as it is stored.
fn validate_output(
    kind: RecordKind,
    payload: &str,
    expected_version: i32,
    is_own: bool,
) -> Result<(), AppError> {
    let invalid = || AppError::bad_request("Invalid staged output");
    let valid = match kind {
        RecordKind::Member => {
            let output: MemberOutput = serde_json::from_str(payload).map_err(|_| invalid())?;
            let key = &output.encrypted_vault_key;
            match is_own {
                true => validate_own_vault_key(key).is_ok(),
                false => validate_vault_key_for_member(key).is_ok(),
            }
        }
        RecordKind::Item => {
            let output: ItemOutput = serde_json::from_str(payload).map_err(|_| invalid())?;
            is_storable_ciphertext(
                &output.encrypted_data,
                ITEM_CIPHERTEXT_BYTES as usize,
                [&output.encryption_iv, &output.encryption_algorithm],
            )
        }
        // The envelope version is part of the encryption context. A key wrapped for another
        // version could never be opened again.
        RecordKind::Attachment => {
            let output: AttachmentOutput = serde_json::from_str(payload).map_err(|_| invalid())?;
            output.envelope_version == expected_version
                && is_storable_ciphertext(
                    &output.encrypted_attachment_key,
                    ENCRYPTED_VAULT_KEY_MAX_BYTES,
                    [&output.attachment_key_iv, &output.attachment_key_algorithm],
                )
        }
    };
    if valid {
        Ok(())
    } else {
        Err(invalid())
    }
}

/// Applies a plan. Every other writer of the Vault takes the same Sync order, so each of them is
/// either visible here, which makes the plan stale, or comes after the new key.
pub(crate) async fn finalize_plan(
    pool: &PgPool,
    user_id: &str,
    plan_id: &str,
) -> Result<RotationResult, AppError> {
    let mut transaction = begin_sync_event_transaction(pool).await.map_err(failed)?;
    let plan = load_plan(&mut transaction, plan_id, user_id).await?;
    let result = RotationResult {
        key_version: plan.expected_key_version + 1,
        vault_id: plan.vault_id,
    };
    if plan.completed {
        return Ok(result);
    }
    if let Some(reason) = find_change(
        &mut transaction,
        plan_id,
        &result.vault_id,
        user_id,
        plan.expected_key_version,
    )
    .await?
    {
        delete_plan(&mut transaction, plan_id).await?;
        transaction.commit().await.map_err(failed)?;
        return Err(stale(reason));
    }
    let incomplete = sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM vault_key_rotation_plan_record WHERE plan_id = $1 AND output IS NULL) AS "incomplete!""#,
        plan_id,
    )
    .fetch_one(&mut *transaction)
    .await
    .map_err(failed)?;
    if incomplete {
        return Err(AppError::bad_request("The rotation plan is incomplete"));
    }
    apply_plan(&mut transaction, plan_id, &result).await?;
    insert_sync_event(
        &mut transaction,
        SyncEventType::VaultKeyRotated,
        &result.vault_id,
        Some(&result.vault_id),
        user_id,
    )
    .await?;
    insert_vault_audit_event(
        &mut *transaction,
        &result.vault_id,
        user_id,
        "vault_key_rotated",
        "vault",
        &result.vault_id,
        Some(json!({ "keyVersion": result.key_version })),
    )
    .await?;
    transaction.commit().await.map_err(failed)?;
    Ok(result)
}

/// The first difference between the plan and the Vault as it is now. The initiator's own wrapped key
/// counts too: after a password change the plan holds one that they could not open any more.
async fn find_change(
    transaction: &mut Transaction<'_, Postgres>,
    plan_id: &str,
    vault_id: &str,
    user_id: &str,
    expected_key_version: i32,
) -> Result<Option<&'static str>, AppError> {
    let changed = sqlx::query!(
        r#"SELECT
             (SELECT key_version FROM vault WHERE id = $2) <> $3 AS "key!",
             EXISTS(
                 SELECT 1
                 FROM (SELECT entity_id, input::jsonb->>'publicKey' AS public_key, input::jsonb->>'role' AS role,
                              input::jsonb->>'ownWrappedKey' AS own_wrapped_key
                       FROM vault_key_rotation_plan_record WHERE plan_id = $1 AND kind = 'member') planned
                 FULL JOIN (SELECT vk.user_id, u.public_key, vk.role::text AS role,
                                   CASE WHEN vk.user_id = $4 THEN vk.encrypted_vault_key END AS own_wrapped_key
                            FROM vault_key vk JOIN "user" u ON u.id = vk.user_id WHERE vk.vault_id = $2) current
                   ON current.user_id = planned.entity_id
                 WHERE (planned.public_key, planned.role, planned.own_wrapped_key)
                       IS DISTINCT FROM (current.public_key, current.role, current.own_wrapped_key)
             ) AS "members!",
             EXISTS(
                 SELECT 1
                 FROM (SELECT entity_id, expected_version FROM vault_key_rotation_plan_record WHERE plan_id = $1 AND kind = 'item') planned
                 FULL JOIN (SELECT id, version FROM item WHERE vault_id = $2) current ON current.id = planned.entity_id
                 WHERE planned.expected_version IS DISTINCT FROM current.version
             ) AS "items!",
             EXISTS(
                 SELECT 1
                 FROM (SELECT entity_id, expected_version FROM vault_key_rotation_plan_record WHERE plan_id = $1 AND kind = 'attachment') planned
                 FULL JOIN (SELECT id, envelope_version FROM item_attachment WHERE vault_id = $2) current ON current.id = planned.entity_id
                 WHERE planned.expected_version IS DISTINCT FROM current.envelope_version
             ) AS "attachments!""#,
        plan_id,
        vault_id,
        expected_key_version,
        user_id,
    )
    .fetch_one(&mut **transaction)
    .await
    .map_err(failed)?;
    Ok(if changed.key {
        Some("the key was replaced")
    } else if changed.members {
        Some("the members changed")
    } else if changed.items {
        Some("an item changed")
    } else if changed.attachments {
        Some("an attachment changed")
    } else {
        None
    })
}

async fn apply_plan(
    transaction: &mut Transaction<'_, Postgres>,
    plan_id: &str,
    result: &RotationResult,
) -> Result<(), AppError> {
    // The Member set still matches the plan, so everybody who lost access did so before it.
    sqlx::query!(
        "UPDATE vault SET key_version = $2, key_rotation_due = false WHERE id = $1",
        &result.vault_id,
        result.key_version,
    )
    .execute(&mut **transaction)
    .await
    .map_err(failed)?;
    sqlx::query!(
        "UPDATE vault_key vk SET encrypted_vault_key = r.output::jsonb->>'encryptedVaultKey' FROM vault_key_rotation_plan_record r WHERE r.plan_id = $1 AND r.kind = 'member' AND vk.vault_id = $2 AND vk.user_id = r.entity_id",
        plan_id,
        &result.vault_id,
    )
    .execute(&mut **transaction)
    .await
    .map_err(failed)?;
    sqlx::query!(
        r#"UPDATE item i
           SET encrypted_data = r.output::jsonb->>'encryptedData',
               encryption_iv = r.output::jsonb->>'encryptionIv',
               encryption_algorithm = r.output::jsonb->>'encryptionAlgorithm'
           FROM vault_key_rotation_plan_record r
           WHERE r.plan_id = $1 AND r.kind = 'item' AND i.vault_id = $2 AND i.id = r.entity_id"#,
        plan_id,
        &result.vault_id,
    )
    .execute(&mut **transaction)
    .await
    .map_err(failed)?;
    sqlx::query!(
        r#"UPDATE item_attachment a
           SET encrypted_attachment_key = r.output::jsonb->>'encryptedAttachmentKey',
               attachment_key_iv = r.output::jsonb->>'attachmentKeyIv',
               attachment_key_algorithm = r.output::jsonb->>'attachmentKeyAlgorithm'
           FROM vault_key_rotation_plan_record r
           WHERE r.plan_id = $1 AND r.kind = 'attachment' AND a.vault_id = $2 AND a.id = r.entity_id"#,
        plan_id,
        &result.vault_id,
    )
    .execute(&mut **transaction)
    .await
    .map_err(failed)?;
    // The result is all a repeated finalization needs. The old ciphertext need not wait for cleanup.
    sqlx::query!(
        "UPDATE vault_key_rotation_plan SET completed_at = now() WHERE id = $1",
        plan_id,
    )
    .execute(&mut **transaction)
    .await
    .map_err(failed)?;
    sqlx::query!(
        "DELETE FROM vault_key_rotation_plan_record WHERE plan_id = $1",
        plan_id,
    )
    .execute(&mut **transaction)
    .await
    .map_err(failed)?;
    Ok(())
}

async fn delete_plan(
    transaction: &mut Transaction<'_, Postgres>,
    plan_id: &str,
) -> Result<(), AppError> {
    sqlx::query!("DELETE FROM vault_key_rotation_plan WHERE id = $1", plan_id)
        .execute(&mut **transaction)
        .await
        .map_err(failed)?;
    Ok(())
}

/// Ends the open plans of a User whose master unlock key changes. Their outputs hold this User's
/// own wrapped key under the old one, which nobody could open afterwards.
pub(crate) async fn abandon_open_plans(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
) -> Result<(), AppError> {
    sqlx::query!(
        "DELETE FROM vault_key_rotation_plan WHERE initiator_user_id = $1 AND completed_at IS NULL",
        user_id,
    )
    .execute(&mut **transaction)
    .await
    .map_err(failed)?;
    Ok(())
}

/// Deletes plans nobody can use any more. A completed plan keeps its result for a full day.
pub(crate) async fn cleanup_rotation_plans(
    pool: &PgPool,
    requested_limit: u32,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query!(
        r#"DELETE FROM vault_key_rotation_plan WHERE id IN (
               SELECT id FROM vault_key_rotation_plan
               WHERE absolute_expires_at <= now() OR (completed_at IS NULL AND idle_expires_at <= now())
               ORDER BY absolute_expires_at, id
               LIMIT $1
               FOR UPDATE SKIP LOCKED
           )"#,
        i64::from(requested_limit.clamp(1, MAX_CLEANUP_BATCH)),
    )
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}
