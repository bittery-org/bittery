#[path = "attachment_upload_reservation.rs"]
mod upload_reservation;
pub(crate) use upload_reservation::{
    grant as create_vault_attachment_upload, register as create_vault_attachment,
};

use std::collections::HashMap;

use sqlx::{query, query_as, query_scalar, PgPool};
use time::OffsetDateTime;

use super::{
    access::{assert_item_write_access, assert_read_access, insert_item_sync_event, load_item_row},
    key::{is_storable_ciphertext, require_current_vault_key, FILE_NAME_CIPHERTEXT_MAX_BYTES},
    AttachmentDownloadResponse, AttachmentIdInput, CreateAttachmentInput, CreateAttachmentResponse,
    CreateAttachmentUploadInput, CreateAttachmentUploadResponse, ItemIdInput, SuccessResponse,
    UpdateAttachmentInput, VaultAttachmentResponse,
};

use crate::{
    db::events::{begin_sync_event_transaction, generate_resource_id},
    db::{
        enums::{SyncEventType, VaultRole},
        models::{DbBootstrapAttachmentRow, DbBootstrapItemRow},
    },
    error::AppError,
    integrations::storage,
    shared::transaction::{acquire_item_attachment_writer_lock, database_error},
};

const ATTACHMENT_ENVELOPE_VERSION: i32 = 1;
/// An Item comes with the names of all its files, so together they have to fit into one answer.
const FILES_PER_ITEM: i64 = 100;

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

async fn insert_registered_attachment(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    input: &CreateAttachmentInput,
    scoped_item: &DbBootstrapItemRow,
    user_id: &str,
    request_client_id: Option<&str>,
    reservation_id: &str,
) -> Result<(), AppError> {
    query(
		"INSERT INTO item_attachment (id, item_id, vault_id, blob_vault_id, storage_key, encrypted_attachment_key, attachment_key_iv, attachment_key_algorithm, envelope_version, encrypted_name, encrypted_content_type, encryption_iv, encrypted_content_type_iv, encryption_algorithm, file_size, uploaded_by, created_at) VALUES ($1, $2, $3, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)",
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

pub(crate) async fn list_vault_attachments_page(
    pool: &PgPool,
    user_id: &str,
    input: ItemIdInput,
    cursor: Option<(OffsetDateTime, String)>,
    limit: i64,
) -> Result<Vec<VaultAttachmentResponse>, AppError> {
    let scoped_item = load_item_row(pool, &input.item_id, user_id).await?;
    assert_read_access(pool, &scoped_item.vault_id, user_id).await?;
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
    user_id: &str,
    input: AttachmentIdInput,
) -> Result<AttachmentDownloadResponse, AppError> {
    let attachment = load_attachment_access(pool, &input.attachment_id, user_id).await?;
    assert_read_access(pool, &attachment.vault_id, user_id).await?;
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
    let current = load_attachment_access(&mut *transaction, attachment_id, user_id).await?;
    if (&current.vault_id, current.envelope_version) != (&seen.vault_id, seen.envelope_version) {
        return Err(AppError::conflict("Attachment authority changed"));
    }
    Ok((transaction, current))
}

pub(crate) async fn update_vault_attachment(
    pool: &PgPool,
    user_id: &str,
    request_client_id: Option<&str>,
    input: UpdateAttachmentInput,
) -> Result<SuccessResponse, AppError> {
    let (mut transaction, attachment) =
        begin_attachment_change(pool, user_id, &input.attachment_id).await?;
    assert_item_write_access(attachment.role, "Access denied")?;
    if !is_storable_ciphertext(
        &input.encrypted_name,
        FILE_NAME_CIPHERTEXT_MAX_BYTES,
        [&input.encryption_iv, &input.encryption_algorithm],
    ) {
        return Err(AppError::bad_request("Invalid encrypted attachment name"));
    }
    // The new name is encrypted for the Vault that the request names.
    if attachment.vault_id != input.vault_id {
        return Err(AppError::conflict("Attachment authority changed"));
    }
    require_current_vault_key(&mut transaction, &input.vault_id, input.vault_key_version).await?;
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
    user_id: &str,
    request_client_id: Option<&str>,
    input: AttachmentIdInput,
) -> Result<SuccessResponse, AppError> {
    let (mut transaction, attachment) =
        begin_attachment_change(pool, user_id, &input.attachment_id).await?;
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
    let item_version = load_item_row(&mut *transaction, &attachment.item_id, user_id)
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

pub(super) fn base64_encoded_length(byte_length: i64) -> i64 {
    ((byte_length + 2) / 3) * 4
}

pub(super) fn encrypted_attachment_storage_size(file_size: i32) -> i64 {
    let base64_plaintext_length = base64_encoded_length(i64::from(file_size));
    let ciphertext_length = base64_encoded_length(base64_plaintext_length + 16);
    let iv_length = base64_encoded_length(12);
    40 + ciphertext_length + iv_length + "AES-GCM-AAD-V1".len() as i64
}

/// How long an upload may take, by its encrypted size. The clients allow a slow line one second for
/// every 32 KiB, so nobody has sent everything and hears then that it was too late.
pub(super) fn attachment_upload_lifetime(storage_size: i64) -> time::Duration {
    time::Duration::minutes(15) + time::Duration::seconds(storage_size / (32 * 1024))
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
