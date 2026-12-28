//! One reservation holds the scope and the size of one Attachment upload until it is registered. It is the
//! only proof that an upload belongs to this person, Item and Vault.
use super::*;
use crate::domains::vaults::key::{
    is_storable_ciphertext, ENCRYPTED_VAULT_KEY_MAX_BYTES, FILE_NAME_CIPHERTEXT_MAX_BYTES,
};
use crate::{
    db::models::DbBootstrapItemRow, http::limits::FILE_BYTES,
    shared::rate_limit::rate_limited_error,
};
use sqlx::{Postgres, Transaction};

struct UploadAuthority<'a> {
    transaction: Transaction<'a, Postgres>,
    item: DbBootstrapItemRow,
}

/// Both steps of an upload name the Vault and the key that wraps the file key. If the Item is in
/// another Vault by now, that is a conflict.
///
/// Sync -> Vault membership/Item -> reservation.
async fn authority<'a>(
    pool: &'a PgPool,
    user_id: &str,
    item_id: &str,
    vault_id: &str,
    vault_key_version: i32,
) -> Result<UploadAuthority<'a>, AppError> {
    let mut transaction = begin_sync_event_transaction(pool)
        .await
        .map_err(|e| database_error(e, "Failed to begin Attachment reservation"))?;
    let item = load_item_row(&mut *transaction, item_id, user_id).await?;
    let role = query_scalar::<_, VaultRole>(
        "SELECT vk.role FROM vault v JOIN vault_key vk ON vk.vault_id=v.id WHERE v.id=$1 AND vk.user_id=$2 FOR UPDATE OF v,vk",
    )
    .bind(&item.vault_id)
    .bind(user_id)
    .fetch_optional(&mut *transaction)
    .await
    .map_err(|e| database_error(e, "Failed to lock Attachment Vault authority"))?
    .ok_or_else(|| AppError::forbidden("Access denied to this vault"))?;
    assert_item_write_access(role, "Access denied")?;
    acquire_item_attachment_writer_lock(
        &mut *transaction,
        item_id,
        "Failed to lock Attachment Item writer",
    )
    .await?;
    let current_vault =
        query_scalar::<_, String>("SELECT vault_id FROM item WHERE id=$1 FOR UPDATE")
            .bind(item_id)
            .fetch_optional(&mut *transaction)
            .await
            .map_err(|e| database_error(e, "Failed to lock Attachment Item"))?;
    if current_vault.as_deref() != Some(vault_id) {
        return Err(AppError::conflict("Item authority changed"));
    }
    require_current_vault_key(&mut transaction, vault_id, vault_key_version).await?;
    let files: i64 = query_scalar("SELECT COUNT(*) FROM item_attachment WHERE item_id = $1")
        .bind(item_id)
        .fetch_one(&mut *transaction)
        .await
        .map_err(|e| database_error(e, "Failed to count the files of an Item"))?;
    if files >= FILES_PER_ITEM {
        return Err(AppError::bad_request("This item has as many files as fit"));
    }
    let item = load_item_row(&mut *transaction, item_id, user_id).await?;
    Ok(UploadAuthority { transaction, item })
}

#[derive(sqlx::FromRow)]
struct Reservation {
    id: String,
    attachment_id: String,
    storage_key: String,
    file_size: i32,
    storage_size: i32,
    created_by: String,
    item_id: String,
    vault_id: String,
    expires_at: OffsetDateTime,
    consumed_at: Option<OffsetDateTime>,
}

async fn load(
    transaction: &mut Transaction<'_, Postgres>,
    attachment_id: &str,
) -> Result<Option<Reservation>, AppError> {
    query_as::<_, Reservation>("SELECT id,attachment_id,storage_key,file_size,storage_size,created_by,item_id,vault_id,expires_at,consumed_at FROM pending_attachment_upload WHERE attachment_id=$1 FOR UPDATE")
        .bind(attachment_id).fetch_optional(&mut **transaction).await
        .map_err(|e| database_error(e, "Failed to load Attachment reservation"))
}

/// So many files of one person can be on their way at the same time.
const OPEN_UPLOADS: i64 = 20;

/// An upload that nobody finishes keeps its place until it runs out.
async fn assert_can_open_another(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
) -> Result<(), AppError> {
    let (open, first_ends_at): (i64, Option<OffsetDateTime>) = query_as(
        "SELECT COUNT(*), MIN(expires_at) FROM pending_attachment_upload WHERE created_by = $1 AND consumed_at IS NULL AND expires_at > now()",
    )
    .bind(user_id)
    .fetch_one(&mut **transaction)
    .await
    .map_err(|e| database_error(e, "Failed to count the open uploads"))?;
    match first_ends_at {
        Some(ends_at) if open >= OPEN_UPLOADS => {
            let again_in = (ends_at - OffsetDateTime::now_utc()).try_into();
            Err(rate_limited_error(again_in.unwrap_or_default()))
        }
        _ => Ok(()),
    }
}

/// A file takes the space of whoever uploaded it, wherever its Item is by now. It counts from the grant until
/// the storage service has deleted it. The size is the one that people see, before the encryption.
///
/// Every grant holds the Sync order, so two of them never count at the same time.
async fn assert_has_space(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
    file_size: i32,
    limit_megabytes: u32,
) -> Result<(), AppError> {
    // One statement, because a file goes from one of these to the next.
    let used: i64 = query_scalar(
        "SELECT COALESCE(SUM(file_size), 0) FROM (
             SELECT file_size FROM item_attachment WHERE uploaded_by = $1
             UNION ALL
             SELECT file_size FROM pending_attachment_upload WHERE created_by = $1 AND consumed_at IS NULL
             UNION ALL
             SELECT file_size FROM stored_object_cleanup WHERE uploaded_by = $1
         ) AS own",
    )
    .bind(user_id)
    .fetch_one(&mut **transaction)
    .await
    .map_err(|e| database_error(e, "Failed to add up the files of a person"))?;
    if used + i64::from(file_size) > i64::from(limit_megabytes) * 1024 * 1024 {
        return Err(AppError::file_limit_reached(limit_megabytes));
    }
    Ok(())
}

const SEALED_FILE: &str = "application/octet-stream";

pub(crate) async fn grant(
    pool: &PgPool,
    object_storage: &dyn storage::ObjectStorage,
    limit_megabytes: u32,
    user_id: &str,
    input: CreateAttachmentUploadInput,
) -> Result<CreateAttachmentUploadResponse, AppError> {
    // The file is ciphertext. Some storage would serve it as whatever it is called here, also as a page.
    if input.content_type != SEALED_FILE || input.file_size <= 0 {
        return Err(AppError::bad_request("Invalid attachment upload request"));
    }
    if input.file_size > FILE_BYTES {
        return Err(AppError::payload_too_large("The file is too large"));
    }
    let size = encrypted_attachment_storage_size(input.file_size);
    let mut scope = authority(
        pool,
        user_id,
        &input.item_id,
        &input.vault_id,
        input.vault_key_version,
    )
    .await?;
    assert_can_open_another(&mut scope.transaction, user_id).await?;
    assert_has_space(
        &mut scope.transaction,
        user_id,
        input.file_size,
        limit_megabytes,
    )
    .await?;
    let lifetime = attachment_upload_lifetime(size);
    let key = format!(
        "attachments/{user_id}/{}/{}",
        input.item_id,
        uuid::Uuid::new_v4()
    );
    let upload_url = object_storage
        .presign_upload(
            &key,
            &input.content_type,
            Some(size),
            Some(lifetime.whole_seconds().unsigned_abs()),
        )
        .await
        .map_err(|_| AppError::internal("Attachment upload signing failed"))?;
    let attachment_id = generate_resource_id("attachment");
    // Signing may await the provider, so the lease starts after it.
    let now = OffsetDateTime::now_utc();
    query("INSERT INTO pending_attachment_upload (id,attachment_id,vault_id,item_id,storage_key,file_size,storage_size,created_by,expires_at,created_at) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)")
        .bind(generate_resource_id("attachment_pending")).bind(&attachment_id)
        .bind(&scope.item.vault_id).bind(&input.item_id).bind(&key).bind(input.file_size).bind(size)
        .bind(user_id).bind(now + lifetime).bind(now)
        .execute(&mut *scope.transaction).await
        .map_err(|e| database_error(e, "Failed to retain Attachment reservation"))?;
    scope
        .transaction
        .commit()
        .await
        .map_err(|e| database_error(e, "Failed to commit Attachment reservation"))?;
    Ok(CreateAttachmentUploadResponse {
        attachment_id,
        storage_key: key,
        upload_url,
    })
}

struct SeenUpload {
    reservation_id: String,
    expires_at: OffsetDateTime,
    size: Option<i64>,
}

/// Asks the storage service about an upload before anything is locked, because that may take long.
async fn look_at_upload(
    pool: &PgPool,
    object_storage: &dyn storage::ObjectStorage,
    user_id: &str,
    attachment_id: &str,
) -> Result<Option<SeenUpload>, AppError> {
    let Some((reservation_id, expires_at, storage_key)) = query_as::<_, (String, OffsetDateTime, String)>(
        "SELECT id,expires_at,storage_key FROM pending_attachment_upload WHERE attachment_id=$1 AND created_by=$2 AND consumed_at IS NULL",
    )
    .bind(attachment_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| database_error(e, "Failed to load Attachment reservation"))?
    else {
        return Ok(None);
    };
    let size = object_storage
        .head(&storage_key)
        .await
        .map_err(|_| AppError::internal("Attachment object verification failed"))?;
    Ok(Some(SeenUpload {
        reservation_id,
        expires_at,
        size,
    }))
}

pub(crate) async fn register(
    pool: &PgPool,
    object_storage: &dyn storage::ObjectStorage,
    user_id: &str,
    input: CreateAttachmentInput,
) -> Result<CreateAttachmentResponse, AppError> {
    let seen = look_at_upload(pool, object_storage, user_id, &input.attachment_id).await?;
    let mut scope = authority(
        pool,
        user_id,
        &input.item_id,
        &input.vault_id,
        input.vault_key_version,
    )
    .await?;
    if input.envelope_version != ATTACHMENT_ENVELOPE_VERSION {
        return Err(AppError::bad_request(
            "Unsupported attachment envelope version",
        ));
    }
    if !is_storable_ciphertext(
        &input.encrypted_attachment_key,
        ENCRYPTED_VAULT_KEY_MAX_BYTES,
        [&input.attachment_key_iv, &input.attachment_key_algorithm],
    ) {
        return Err(AppError::bad_request("Invalid encrypted attachment key"));
    }
    let is_described = [
        (&input.encrypted_name, &input.encryption_iv),
        (
            &input.encrypted_content_type,
            &input.encrypted_content_type_iv,
        ),
    ]
    .iter()
    .all(|(data, iv)| {
        is_storable_ciphertext(
            data,
            FILE_NAME_CIPHERTEXT_MAX_BYTES,
            [iv, &input.encryption_algorithm],
        )
    });
    if !is_described {
        return Err(AppError::bad_request("Invalid encrypted attachment name"));
    }
    let reservation = load(&mut scope.transaction, &input.attachment_id)
        .await?
        .ok_or_else(|| AppError::bad_request("Invalid or expired attachment upload reservation"))?;
    if reservation.created_by == user_id
        && reservation.item_id == input.item_id
        && reservation.vault_id != scope.item.vault_id
    {
        // The original grant captures Item scope before a concurrent Move. Preserve the
        // ordinary registration conflict even when the Move committed before our Sync lock.
        return Err(AppError::conflict("Item authority changed"));
    }
    if reservation.consumed_at.is_some()
        || reservation.expires_at <= OffsetDateTime::now_utc()
        || reservation.created_by != user_id
        || reservation.item_id != input.item_id
    {
        return Err(AppError::bad_request(
            "Invalid or expired attachment upload reservation",
        ));
    }
    if reservation.attachment_id != input.attachment_id
        || reservation.storage_key != input.storage_key
        || reservation.file_size != input.file_size
    {
        return Err(AppError::bad_request(
            "Attachment metadata does not match the reserved upload.",
        ));
    }
    // The file that was seen must belong to the reservation that is consumed now.
    let uploaded_size = seen
        .filter(|seen| {
            seen.reservation_id == reservation.id && seen.expires_at == reservation.expires_at
        })
        .ok_or_else(|| {
            AppError::retryable_conflict("The upload reservation changed. Retry the request.")
        })?
        .size
        .ok_or_else(|| {
            AppError::bad_request("Uploaded attachment does not match the reserved encrypted size.")
        })?;
    if uploaded_size != i64::from(reservation.storage_size) {
        return Err(AppError::bad_request(
            "Uploaded attachment does not match the reserved encrypted size.",
        ));
    }
    insert_registered_attachment(
        &mut scope.transaction,
        &input,
        &scope.item,
        user_id,
        (&reservation.id, reservation.expires_at),
    )
    .await?;
    scope
        .transaction
        .commit()
        .await
        .map_err(|e| database_error(e, "Failed to commit Attachment registration"))?;
    Ok(CreateAttachmentResponse {
        attachment_id: input.attachment_id,
    })
}
