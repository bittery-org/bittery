#[path = "attachment_upload_reservation.rs"]
mod upload_reservation;

use std::{collections::HashMap, sync::LazyLock};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use hmac::{Hmac, KeyInit, Mac};
use rand::random;
use regex::Regex;
use sha2::Sha256;
use sqlx::{query, query_as, query_scalar, PgPool};
use time::OffsetDateTime;

use super::{
    access::{assert_item_write_access, insert_item_sync_event, load_item_row, load_vault_access},
    AttachmentDownloadResponse, AttachmentIdInput, CreateAttachmentInput, CreateAttachmentResponse,
    CreateAttachmentUploadInput, CreateAttachmentUploadResponse, ItemIdInput, SuccessResponse,
    UpdateAttachmentInput, VaultAttachmentResponse,
};

use crate::{
    config::DeploymentMode,
    db::events::{begin_sync_event_transaction, generate_resource_id},
    db::{
        enums::{SyncEventType, VaultRole},
        models::{DbBootstrapAttachmentRow, DbBootstrapItemRow},
    },
    domains::billing::entitlements::{
        load_team_billing_entitlement, resolve_attachment_entitlement,
    },
    error::AppError,
    integrations::storage,
    shared::transaction::{
        acquire_advisory_lock, acquire_item_attachment_writer_lock, database_error,
    },
};

const ATTACHMENT_ENVELOPE_VERSION: i32 = 1;
const ATTACHMENT_UPLOAD_KEY_TTL_MS: i64 = 15 * 60 * 1000;

type HmacSha256 = Hmac<Sha256>;

static ATTACHMENT_UPLOAD_KEY_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^attachments/([^/]+)/([^/]+)/(\d{13})-([0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})-([A-Za-z0-9_-]{43})-([A-Za-z0-9._-]{1,120})$")
        .expect("attachment upload key regex should compile")
});

#[derive(Debug, sqlx::FromRow)]
struct DbScopedAttachmentAccessRow {
    attachment_id: String,
    item_id: String,
    vault_id: String,
    blob_vault_id: String,
    storage_key: String,
    envelope_version: i32,
    encrypted_name: String,
    encrypted_content_type: String,
    encryption_iv: String,
    encrypted_content_type_iv: String,
    encryption_algorithm: String,
    file_size: i32,
    uploaded_by: String,
    role: VaultRole,
}

struct AttachmentActor {
    team_id: String,
    attachment_max_file_size_bytes: Option<i64>,
    attachment_storage_bytes: Option<i64>,
}

pub(crate) async fn create_vault_attachment_upload(
    pool: &PgPool,
    object_storage: &dyn storage::ObjectStorage,
    attachment_upload_secret: &str,
    deployment_mode: DeploymentMode,
    user_id: &str,
    input: CreateAttachmentUploadInput,
) -> Result<CreateAttachmentUploadResponse, AppError> {
    upload_reservation::grant(
        pool,
        object_storage,
        attachment_upload_secret,
        deployment_mode,
        user_id,
        input,
    )
    .await
}

pub(crate) async fn create_vault_attachment(
    pool: &PgPool,
    object_storage: &dyn storage::ObjectStorage,
    attachment_upload_secret: &str,
    deployment_mode: DeploymentMode,
    user_id: &str,
    request_client_id: Option<&str>,
    input: CreateAttachmentInput,
) -> Result<CreateAttachmentResponse, AppError> {
    upload_reservation::register(
        pool,
        object_storage,
        attachment_upload_secret,
        deployment_mode,
        user_id,
        request_client_id,
        input,
    )
    .await
}

async fn insert_registered_attachment(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    input: &CreateAttachmentInput,
    scoped_item: &DbBootstrapItemRow,
    user_id: &str,
    request_client_id: Option<&str>,
    reservation_id: &str,
    storage_size: i32,
) -> Result<(), AppError> {
    query(
		"INSERT INTO item_attachment (id, item_id, vault_id, blob_vault_id, storage_key, encrypted_attachment_key, attachment_key_iv, attachment_key_algorithm, envelope_version, encrypted_name, encrypted_content_type, encryption_iv, encrypted_content_type_iv, encryption_algorithm, file_size, storage_size, uploaded_by, created_at) VALUES ($1, $2, $3, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)",
	)
	.bind(&input.attachment_id)
	.bind(&input.item_id)
	.bind(&scoped_item.vault_id)
	.bind(&input.storage_key)
	.bind(&input.encrypted_attachment_key)
	.bind(&input.attachment_key_iv)
	.bind(&input.attachment_key_algorithm)
	.bind(input.envelope_version)
	.bind(&input.encrypted_name)
	.bind(&input.encrypted_content_type)
	.bind(&input.encryption_iv)
	.bind(&input.encrypted_content_type_iv)
	.bind(&input.encryption_algorithm)
	.bind(input.file_size)
	.bind(storage_size)
	.bind(user_id)
	.bind(OffsetDateTime::now_utc())
	.execute(&mut **transaction)
	.await
	.map_err(|error| database_error(error, "Failed to create attachment"))?;
    query("UPDATE pending_attachment_upload SET consumed_at = $1 WHERE id = $2")
        .bind(OffsetDateTime::now_utc())
        .bind(reservation_id)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to consume attachment reservation"))?;
    insert_item_sync_event(
        transaction,
        SyncEventType::ItemUpdated,
        &input.item_id,
        &scoped_item.vault_id,
        user_id,
        request_client_id,
        scoped_item.version,
    )
    .await?;
    Ok(())
}

fn now_unix_ms() -> i64 {
    (OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000) as i64
}

fn create_attachment_key(
    signing_secret: &str,
    user_id: &str,
    item_id: &str,
    file_name: &str,
) -> Result<String, storage::StorageError> {
    let safe_name = storage::sanitize_file_name(file_name);
    let upload_id = random_uuid_like();
    let expires_at_ms = now_unix_ms() + ATTACHMENT_UPLOAD_KEY_TTL_MS;
    let signature = sign_attachment_upload_intent(
        signing_secret,
        &format!("{user_id}:{item_id}:{upload_id}:{expires_at_ms}"),
    )?;
    Ok(format!(
        "attachments/{user_id}/{item_id}/{expires_at_ms}-{upload_id}-{signature}-{safe_name}"
    ))
}

fn is_valid_attachment_upload_key(
    signing_secret: &str,
    key: &str,
    user_id: &str,
    item_id: &str,
    now_ms: Option<i64>,
) -> Result<bool, storage::StorageError> {
    let Some(captures) = ATTACHMENT_UPLOAD_KEY_PATTERN.captures(key) else {
        return Ok(false);
    };
    let key_user_id = captures
        .get(1)
        .map(|value| value.as_str())
        .unwrap_or_default();
    let key_item_id = captures
        .get(2)
        .map(|value| value.as_str())
        .unwrap_or_default();
    if key_user_id != user_id || key_item_id != item_id {
        return Ok(false);
    }
    let Some(expires_at_ms) = captures
        .get(3)
        .and_then(|value| value.as_str().parse::<i64>().ok())
    else {
        return Ok(false);
    };
    if expires_at_ms < now_ms.unwrap_or_else(now_unix_ms) {
        return Ok(false);
    }
    let upload_id = captures
        .get(4)
        .map(|value| value.as_str())
        .unwrap_or_default();
    let signature = captures
        .get(5)
        .map(|value| value.as_str())
        .unwrap_or_default();
    verify_attachment_upload_intent(
        signing_secret,
        &format!("{key_user_id}:{key_item_id}:{upload_id}:{expires_at_ms}"),
        signature,
    )
}

fn attachment_upload_mac(
    signing_secret: &str,
    payload: &str,
) -> Result<HmacSha256, storage::StorageError> {
    let mut mac = HmacSha256::new_from_slice(signing_secret.as_bytes())
        .map_err(|error| storage::StorageError::InvalidConfig(error.to_string()))?;
    mac.update(payload.as_bytes());
    Ok(mac)
}

fn sign_attachment_upload_intent(
    signing_secret: &str,
    payload: &str,
) -> Result<String, storage::StorageError> {
    let mac = attachment_upload_mac(signing_secret, payload)?;
    Ok(URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes()))
}

fn verify_attachment_upload_intent(
    signing_secret: &str,
    payload: &str,
    signature: &str,
) -> Result<bool, storage::StorageError> {
    let mac = attachment_upload_mac(signing_secret, payload)?;
    // An undecodable signature is treated exactly like a wrong one.
    let Ok(tag) = URL_SAFE_NO_PAD.decode(signature) else {
        return Ok(false);
    };
    // `verify_slice` compares the tag in constant time, so validation timing does not depend on how
    // many leading bytes of a supplied signature happen to be correct.
    Ok(mac.verify_slice(&tag).is_ok())
}

fn random_uuid_like() -> String {
    let bytes = random::<[u8; 16]>();
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0], bytes[1], bytes[2], bytes[3],
        bytes[4], bytes[5],
        bytes[6], bytes[7],
        bytes[8], bytes[9],
        bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
    )
}

pub(crate) async fn list_vault_attachments_page(
    pool: &PgPool,
    deployment_mode: DeploymentMode,
    user_id: &str,
    input: ItemIdInput,
    cursor: Option<(OffsetDateTime, String)>,
    limit: i64,
) -> Result<Vec<VaultAttachmentResponse>, AppError> {
    let _actor = load_attachment_actor(pool, user_id, deployment_mode).await?;
    let scoped_item = load_item_row(pool, &input.item_id).await?;
    let _access = load_vault_access(pool, &scoped_item.vault_id, user_id).await?;
    let cursor_timestamp = cursor.as_ref().map(|(timestamp, _)| *timestamp);
    let cursor_id = cursor.as_ref().map(|(_, id)| id.as_str());
    let attachment_rows = query_as::<_, DbBootstrapAttachmentRow>(
		"SELECT id, item_id, vault_id, blob_vault_id, storage_key, encrypted_attachment_key, attachment_key_iv, attachment_key_algorithm, envelope_version, encrypted_name, encrypted_content_type, encryption_iv, encrypted_content_type_iv, encryption_algorithm, file_size, uploaded_by, created_at FROM item_attachment WHERE item_id = $1 AND ($2::timestamptz IS NULL OR (created_at, id) > ($2, $3)) ORDER BY created_at ASC, id ASC LIMIT $4",
    )
    .bind(&input.item_id)
    .bind(cursor_timestamp)
    .bind(cursor_id)
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(|error| database_error(error, "Failed to load item attachment page"))?;
    Ok(attachment_rows.into_iter().map(map_attachment).collect())
}

pub(crate) async fn get_attachment_download_url(
    pool: &PgPool,
    object_storage: &dyn storage::ObjectStorage,
    deployment_mode: DeploymentMode,
    user_id: &str,
    input: AttachmentIdInput,
) -> Result<AttachmentDownloadResponse, AppError> {
    let _actor = load_attachment_actor(pool, user_id, deployment_mode).await?;
    let attachment = load_attachment_access(pool, &input.attachment_id, user_id).await?;
    let download_url = object_storage
        .presign_download(&attachment.storage_key, Some(300))
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "Internal error");
            AppError::internal("An internal error occurred")
        })?;
    Ok(AttachmentDownloadResponse {
        attachment_id: attachment.attachment_id,
        item_id: attachment.item_id,
        vault_id: attachment.vault_id,
        blob_vault_id: attachment.blob_vault_id,
        storage_key: attachment.storage_key,
        envelope_version: attachment.envelope_version,
        uploaded_by: attachment.uploaded_by,
        download_url,
        encrypted_name: attachment.encrypted_name,
        encrypted_content_type: attachment.encrypted_content_type,
        encryption_iv: attachment.encryption_iv.clone(),
        encrypted_content_type_iv: attachment.encrypted_content_type_iv,
        encryption_algorithm: attachment.encryption_algorithm,
        file_size: attachment.file_size,
    })
}

/// Opens an Attachment for a change once everything ahead in the write order has committed. Its name
/// and key are encrypted for one Vault and one envelope version, so a request that was made before
/// a Move or a new Vault key does not apply afterwards.
async fn begin_attachment_change<'a>(
    pool: &'a PgPool,
    deployment_mode: DeploymentMode,
    user_id: &str,
    attachment_id: &str,
) -> Result<
    (
        sqlx::Transaction<'a, sqlx::Postgres>,
        DbScopedAttachmentAccessRow,
    ),
    AppError,
> {
    let seen = load_attachment_access(pool, attachment_id, user_id).await?;
    let mut transaction = begin_sync_event_transaction(pool)
        .await
        .map_err(|error| database_error(error, "Failed to start attachment change"))?;
    acquire_item_attachment_writer_lock(
        &mut *transaction,
        &seen.item_id,
        "Failed to lock Item Attachment writer",
    )
    .await?;
    let _actor = load_attachment_actor(&mut *transaction, user_id, deployment_mode).await?;
    let current = load_attachment_access(&mut *transaction, attachment_id, user_id).await?;
    if (&current.vault_id, current.envelope_version) != (&seen.vault_id, seen.envelope_version) {
        return Err(AppError::conflict("Attachment authority changed"));
    }
    Ok((transaction, current))
}

pub(crate) async fn update_vault_attachment(
    pool: &PgPool,
    deployment_mode: DeploymentMode,
    user_id: &str,
    request_client_id: Option<&str>,
    input: UpdateAttachmentInput,
) -> Result<SuccessResponse, AppError> {
    let (mut transaction, attachment) =
        begin_attachment_change(pool, deployment_mode, user_id, &input.attachment_id).await?;
    assert_item_write_access(attachment.role, "Access denied")?;
    // The new name is encrypted for the Vault that the request names.
    if attachment.vault_id != input.vault_id {
        return Err(AppError::conflict("Attachment authority changed"));
    }
    // Rename changes the Item's authoritative Attachment metadata, not either ciphertext AAD
    // version. Advance only its concurrency revision so an already prepared Move cannot overwrite
    // the new name. The Item and Attachment writes share this transaction and writer lock.
    let item_version = query_scalar::<_, i32>(
        "UPDATE item SET version = version + 1, last_modified_by = $1, updated_at = $2 WHERE id = $3 AND vault_id = $4 RETURNING version",
    )
    .bind(user_id)
    .bind(OffsetDateTime::now_utc())
    .bind(&attachment.item_id)
    .bind(&attachment.vault_id)
    .fetch_optional(&mut *transaction)
    .await
    .map_err(|error| database_error(error, "Failed to advance Attachment Item authority"))?
    .ok_or_else(|| AppError::conflict("Attachment authority changed"))?;
    let updated = query(
		"UPDATE item_attachment SET encrypted_name = $1, encryption_iv = $2, encryption_algorithm = $3 WHERE id = $4 AND vault_id = $5 AND envelope_version = $6",
	)
	.bind(&input.encrypted_name)
	.bind(&input.encryption_iv)
	.bind(&input.encryption_algorithm)
	.bind(&input.attachment_id)
	.bind(&attachment.vault_id)
	.bind(attachment.envelope_version)
	.execute(&mut *transaction)
	.await
	.map_err(|error| database_error(error, "Failed to update attachment"))?;
    if updated.rows_affected() != 1 {
        return Err(AppError::conflict("Attachment authority changed"));
    }
    insert_item_sync_event(
        &mut transaction,
        SyncEventType::ItemUpdated,
        &attachment.item_id,
        &attachment.vault_id,
        user_id,
        request_client_id,
        item_version,
    )
    .await?;
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to commit attachment update"))?;
    Ok(SuccessResponse { success: true })
}

pub(crate) async fn delete_vault_attachment(
    pool: &PgPool,
    object_storage: &dyn storage::ObjectStorage,
    deployment_mode: DeploymentMode,
    user_id: &str,
    request_client_id: Option<&str>,
    input: AttachmentIdInput,
) -> Result<SuccessResponse, AppError> {
    let (mut transaction, attachment) =
        begin_attachment_change(pool, deployment_mode, user_id, &input.attachment_id).await?;
    match attachment.role {
        VaultRole::Owner | VaultRole::Admin => {}
        VaultRole::Member if attachment.uploaded_by == user_id => {}
        VaultRole::Member => {
            return Err(AppError::forbidden(
                "You can only delete your own attachments",
            ))
        }
        VaultRole::ReadOnly => return Err(AppError::forbidden("Access denied")),
    }
    let item_version = load_item_row(&mut *transaction, &attachment.item_id)
        .await?
        .version;
    let deleted =
        query("DELETE FROM item_attachment WHERE id = $1 AND vault_id = $2 AND storage_key = $3")
            .bind(&input.attachment_id)
            .bind(&attachment.vault_id)
            .bind(&attachment.storage_key)
            .execute(&mut *transaction)
            .await
            .map_err(|error| database_error(error, "Failed to delete attachment"))?;
    if deleted.rows_affected() != 1 {
        return Err(AppError::conflict("Attachment authority changed"));
    }
    insert_item_sync_event(
        &mut transaction,
        SyncEventType::ItemUpdated,
        &attachment.item_id,
        &attachment.vault_id,
        user_id,
        request_client_id,
        item_version,
    )
    .await?;
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to commit attachment delete"))?;
    // The deletion has queued the file. If this first attempt fails, the cleanup job repeats it.
    let _ =
        super::stored_object_cleanup::cleanup_key(pool, object_storage, &attachment.storage_key)
            .await;
    Ok(SuccessResponse { success: true })
}

fn map_attachment(attachment: DbBootstrapAttachmentRow) -> VaultAttachmentResponse {
    VaultAttachmentResponse::compose(attachment.into())
}
pub(super) async fn load_item_attachments(
    pool: &PgPool,
    items: &[DbBootstrapItemRow],
) -> Result<HashMap<String, Vec<VaultAttachmentResponse>>, AppError> {
    if items.is_empty() {
        return Ok(HashMap::new());
    }
    let item_ids: Vec<String> = items.iter().map(|item| item.id.clone()).collect();
    let attachment_rows = query_as::<_, DbBootstrapAttachmentRow>(
		"SELECT id, item_id, vault_id, blob_vault_id, storage_key, encrypted_attachment_key, attachment_key_iv, attachment_key_algorithm, envelope_version, encrypted_name, encrypted_content_type, encryption_iv, encrypted_content_type_iv, encryption_algorithm, file_size, uploaded_by, created_at FROM item_attachment WHERE item_id = ANY($1) ORDER BY created_at ASC",
	)
	.bind(&item_ids)
	.fetch_all(pool)
	.await
	.map_err(|error| database_error(error, "Failed to load item attachments"))?;

    let mut grouped = HashMap::<String, Vec<VaultAttachmentResponse>>::new();
    for attachment in attachment_rows {
        grouped
            .entry(attachment.item_id.clone())
            .or_default()
            .push(map_attachment(attachment));
    }
    Ok(grouped)
}

async fn load_attachment_actor<'e>(
    executor: impl sqlx::Executor<'e, Database = sqlx::Postgres>,
    user_id: &str,
    deployment_mode: DeploymentMode,
) -> Result<AttachmentActor, AppError> {
    let actor =
        load_team_billing_entitlement(executor, user_id, "Failed to load attachment entitlements")
            .await?;
    resolve_attachment_actor(actor, deployment_mode, user_id)
}

fn resolve_attachment_actor(
    actor: Option<crate::db::models::DbTeamBillingEntitlementRow>,
    deployment_mode: DeploymentMode,
    user_id: &str,
) -> Result<AttachmentActor, AppError> {
    let mode = deployment_mode.as_str();
    let Some(actor) = actor else {
        if mode == "self-hosted" {
            return Ok(AttachmentActor {
                team_id: format!("self-hosted:{user_id}"),
                attachment_max_file_size_bytes: None,
                attachment_storage_bytes: None,
            });
        }
        return Err(AppError::forbidden(
            "Attachments are only available on paid plans with active billing.",
        ));
    };
    let Some(team_id) = actor.team_id else {
        if mode == "self-hosted" {
            return Ok(AttachmentActor {
                team_id: format!("self-hosted:{user_id}"),
                attachment_max_file_size_bytes: None,
                attachment_storage_bytes: None,
            });
        }
        return Err(AppError::forbidden(
            "Attachments are only available on paid plans with active billing.",
        ));
    };
    if mode == "self-hosted" {
        return Ok(AttachmentActor {
            team_id,
            attachment_max_file_size_bytes: None,
            attachment_storage_bytes: None,
        });
    }
    let entitlement =
        resolve_attachment_entitlement(mode, actor.billing_plan, actor.billing_status);
    if !entitlement.enabled {
        return Err(AppError::forbidden(
            "Attachments are only available on paid plans with active billing.",
        ));
    }
    Ok(AttachmentActor {
        team_id,
        attachment_max_file_size_bytes: entitlement.max_file_size_bytes,
        attachment_storage_bytes: entitlement.storage_bytes,
    })
}

pub(super) fn attachment_quota_lock_key(team_id: &str) -> String {
    format!("attachment-quota:{team_id}")
}

pub(super) fn base64_encoded_length(byte_length: i64) -> i64 {
    ((byte_length + 2) / 3) * 4
}

pub(super) fn encrypted_attachment_storage_size(file_size: i32) -> i64 {
    let base64_plaintext_length = base64_encoded_length(i64::from(file_size));
    let ciphertext_length = base64_encoded_length(base64_plaintext_length + 16);
    let iv_length = base64_encoded_length(12);
    40 + ciphertext_length + iv_length + "AES-GCM-AAD-V1".len() as i64
}

pub(super) fn pending_attachment_upload_expiry(now: OffsetDateTime) -> OffsetDateTime {
    now + time::Duration::minutes(15)
}

async fn load_attachment_access<'e>(
    executor: impl sqlx::Executor<'e, Database = sqlx::Postgres>,
    attachment_id: &str,
    user_id: &str,
) -> Result<DbScopedAttachmentAccessRow, AppError> {
    query_as::<_, DbScopedAttachmentAccessRow>(
		"SELECT ia.id AS attachment_id, ia.item_id, ia.vault_id, ia.blob_vault_id, ia.storage_key, ia.encrypted_attachment_key, ia.attachment_key_iv, ia.attachment_key_algorithm, ia.envelope_version, ia.encrypted_name, ia.encrypted_content_type, ia.encryption_iv, ia.encrypted_content_type_iv, ia.encryption_algorithm, ia.file_size, ia.uploaded_by, ia.created_at, vk.role::text AS role FROM item_attachment ia INNER JOIN vault_key vk ON vk.vault_id = ia.vault_id AND vk.user_id = $2 WHERE ia.id = $1 LIMIT 1",
	)
	.bind(attachment_id)
	.bind(user_id)
	.fetch_optional(executor)
	.await
	.map_err(|error| database_error(error, "Failed to load attachment"))?
        .ok_or_else(|| AppError::not_found("Attachment not found"))
}

#[cfg(test)]
mod capability_token_tests {
    use super::{
        create_attachment_key, is_valid_attachment_upload_key, now_unix_ms,
        sign_attachment_upload_intent,
    };

    const ATTACHMENT_TEST_SECRET: &str = "attachment-test-secret";

    #[test]
    fn attachment_upload_key_validation_round_trips() {
        let key = create_attachment_key(
            ATTACHMENT_TEST_SECRET,
            "user_123",
            "item_456",
            "secret file.enc",
        )
        .expect("attachment key should be created");

        assert!(is_valid_attachment_upload_key(
            ATTACHMENT_TEST_SECRET,
            &key,
            "user_123",
            "item_456",
            None,
        )
        .expect("validation should succeed"));
        assert!(!is_valid_attachment_upload_key(
            ATTACHMENT_TEST_SECRET,
            &key,
            "user_123",
            "other_item",
            None,
        )
        .expect("validation should succeed"));
    }

    #[test]
    fn attachment_upload_key_signature_checks_accept_only_the_expected_tag() {
        const UPLOAD_ID: &str = "00000000-0000-0000-0000-000000000000";

        let now_ms = now_unix_ms();
        let expires_at_ms = now_ms + 60_000;
        let build_key = |signature: &str| {
            format!(
                "attachments/user_123/item_456/{expires_at_ms}-{UPLOAD_ID}-{signature}-file.enc"
            )
        };

        let valid_signature = sign_attachment_upload_intent(
            ATTACHMENT_TEST_SECRET,
            &format!("user_123:item_456:{UPLOAD_ID}:{expires_at_ms}"),
        )
        .expect("signature should be created");
        assert!(is_valid_attachment_upload_key(
            ATTACHMENT_TEST_SECRET,
            &build_key(&valid_signature),
            "user_123",
            "item_456",
            Some(now_ms),
        )
        .expect("validation should succeed"));

        let foreign_signature = sign_attachment_upload_intent(
            ATTACHMENT_TEST_SECRET,
            &format!("user_123:other_item:{UPLOAD_ID}:{expires_at_ms}"),
        )
        .expect("signature should be created");
        assert!(!is_valid_attachment_upload_key(
            ATTACHMENT_TEST_SECRET,
            &build_key(&foreign_signature),
            "user_123",
            "item_456",
            Some(now_ms),
        )
        .expect("validation should succeed"));

        // Set the discarded trailing bits of the final base64url symbol: the tag bytes would be
        // unchanged, so this only fails validation because decoding rejects it.
        const URL_SAFE_ALPHABET: &[u8] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let last_symbol = valid_signature.as_bytes()[valid_signature.len() - 1];
        let last_index = URL_SAFE_ALPHABET
            .iter()
            .position(|symbol| *symbol == last_symbol)
            .expect("signature should be base64url");
        let malformed_signature = format!(
            "{}{}",
            &valid_signature[..valid_signature.len() - 1],
            URL_SAFE_ALPHABET[last_index + 1] as char,
        );
        assert!(!is_valid_attachment_upload_key(
            ATTACHMENT_TEST_SECRET,
            &build_key(&malformed_signature),
            "user_123",
            "item_456",
            Some(now_ms),
        )
        .expect("malformed signatures should not error"));
    }
}
