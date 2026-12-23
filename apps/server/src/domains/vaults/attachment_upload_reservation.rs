//! One reservation holds the quota and the scope of one Attachment upload until it is registered.
use super::*;
use crate::{
    domains::billing::entitlements::load_team_billing_entitlement_locked,
    shared::transaction::{acquire_team_authority_lock, acquire_user_authority_lock},
};
use sqlx::{Postgres, Transaction};

struct UploadAuthority<'a> {
    transaction: Transaction<'a, Postgres>,
    actor: AttachmentActor,
    item: DbBootstrapItemRow,
}

/// Both steps of an upload name the Vault its key is wrapped for. If the Item is in another Vault by
/// now, that is a conflict.
///
/// Sync -> User/Team/billing -> quota -> Vault membership/Item -> reservation.
async fn authority<'a>(
    pool: &'a PgPool,
    deployment_mode: DeploymentMode,
    user_id: &str,
    item_id: &str,
    vault_id: &str,
) -> Result<UploadAuthority<'a>, AppError> {
    let mut transaction = pool
        .begin()
        .await
        .map_err(|e| database_error(e, "Failed to begin Attachment reservation"))?;
    // Set the database deadline before the first lock. Dropping a canceled HTTP future queues
    // SQLx rollback behind its pending query, so the edge timeout alone cannot drain that wait.
    query("SET LOCAL statement_timeout = '30s'")
        .execute(&mut *transaction)
        .await
        .map_err(|e| database_error(e, "Failed to bound Attachment reservation"))?;
    crate::db::events::lock_sync_event_order(&mut transaction)
        .await
        .map_err(|e| database_error(e, "Failed to lock Attachment Sync order"))?;
    acquire_user_authority_lock(&mut transaction, user_id, "Failed to lock Attachment actor")
        .await?;
    let item = load_item_row(&mut *transaction, item_id).await?;
    let user_team = query_scalar::<_, Option<String>>("SELECT team_id FROM \"user\" WHERE id=$1")
        .bind(user_id)
        .fetch_optional(&mut *transaction)
        .await
        .map_err(|e| database_error(e, "Failed to locate Attachment actor"))?
        .flatten()
        .ok_or_else(|| AppError::forbidden("Attachment actor is unavailable"))?;
    let vault_team = query_scalar::<_, Option<String>>("SELECT team_id FROM vault WHERE id=$1")
        .bind(&item.vault_id)
        .fetch_optional(&mut *transaction)
        .await
        .map_err(|e| database_error(e, "Failed to locate Attachment Vault"))?
        .flatten();
    let mut teams = vec![user_team];
    teams.extend(vault_team);
    teams.sort();
    teams.dedup();
    for team in teams {
        acquire_team_authority_lock(&mut *transaction, &team, "Failed to lock Attachment Team")
            .await?;
    }
    let entitlement = load_team_billing_entitlement_locked(
        &mut transaction,
        user_id,
        "Failed to lock Attachment billing",
    )
    .await?;
    let actor = resolve_attachment_actor(entitlement, deployment_mode, user_id)?;
    acquire_advisory_lock(
        &mut *transaction,
        &attachment_quota_lock_key(&actor.team_id),
        "Failed to lock Attachment quota",
    )
    .await?;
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
    let item = load_item_row(&mut *transaction, item_id).await?;
    Ok(UploadAuthority {
        transaction,
        actor,
        item,
    })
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
    team_id: String,
    expires_at: OffsetDateTime,
    consumed_at: Option<OffsetDateTime>,
}

async fn load(
    transaction: &mut Transaction<'_, Postgres>,
    attachment_id: &str,
) -> Result<Option<Reservation>, AppError> {
    query_as::<_, Reservation>("SELECT id,attachment_id,storage_key,file_size,storage_size,created_by,item_id,vault_id,team_id,expires_at,consumed_at FROM pending_attachment_upload WHERE attachment_id=$1 FOR UPDATE")
        .bind(attachment_id).fetch_optional(&mut **transaction).await
        .map_err(|e| database_error(e, "Failed to load Attachment reservation"))
}

fn storage_size(file_size: i32) -> Result<i32, AppError> {
    i32::try_from(encrypted_attachment_storage_size(file_size))
        .map_err(|_| AppError::bad_request("Attachment encrypted size is too large"))
}

async fn check_quota(
    scope: &mut UploadAuthority<'_>,
    file_size: i32,
    storage_size: i32,
    reservation_id: Option<&str>,
) -> Result<(), AppError> {
    if scope
        .actor
        .attachment_max_file_size_bytes
        .is_some_and(|max| i64::from(file_size) > max)
    {
        return Err(AppError::bad_request(
            "Attachment file exceeds the maximum allowed size for your current plan.",
        ));
    }
    let Some(quota) = scope.actor.attachment_storage_bytes else {
        return Ok(());
    };
    let committed = query_scalar::<_, i64>("SELECT COALESCE(SUM(ia.storage_size),0)::bigint FROM item_attachment ia JOIN \"user\" u ON ia.uploaded_by=u.id WHERE u.team_id=$1")
        .bind(&scope.actor.team_id).fetch_one(&mut *scope.transaction).await
        .map_err(|e| database_error(e, "Failed to read Attachment usage"))?;
    let pending = query_scalar::<_, i64>("SELECT COALESCE(SUM(storage_size),0)::bigint FROM pending_attachment_upload WHERE team_id=$1 AND consumed_at IS NULL AND expires_at>$2 AND ($3::text IS NULL OR id<>$3)")
        .bind(&scope.actor.team_id).bind(OffsetDateTime::now_utc()).bind(reservation_id)
        .fetch_one(&mut *scope.transaction).await
        .map_err(|e| database_error(e, "Failed to read Attachment reservations"))?;
    if committed + pending + i64::from(storage_size) > quota {
        return Err(AppError::attachment_quota_exceeded(
            "Attachment storage quota has been reached for your current plan.",
        ));
    }
    Ok(())
}

pub(super) async fn grant(
    pool: &PgPool,
    object_storage: &dyn storage::ObjectStorage,
    signing_secret: &str,
    mode: DeploymentMode,
    user_id: &str,
    input: CreateAttachmentUploadInput,
) -> Result<CreateAttachmentUploadResponse, AppError> {
    if input.file_name.trim().is_empty()
        || input.content_type.trim().is_empty()
        || input.file_size <= 0
    {
        return Err(AppError::bad_request("Invalid attachment upload request"));
    }
    let size = storage_size(input.file_size)?;
    let mut scope = authority(pool, mode, user_id, &input.item_id, &input.vault_id).await?;
    check_quota(&mut scope, input.file_size, size, None).await?;
    let key = create_attachment_key(signing_secret, user_id, &input.item_id, &input.file_name)
        .map_err(|_| AppError::internal("Attachment upload signing failed"))?;
    let upload = object_storage
        .presign_upload(
            &key,
            &input.content_type,
            Some(i64::from(size)),
            None,
            Some(300),
        )
        .await
        .map_err(|_| AppError::internal("Attachment upload signing failed"))?;
    let attachment_id = generate_resource_id("attachment");
    // Signing may await the provider, so the lease starts after it.
    let now = OffsetDateTime::now_utc();
    query("INSERT INTO pending_attachment_upload (id,attachment_id,team_id,vault_id,item_id,storage_key,file_size,storage_size,content_type,created_by,expires_at,created_at) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)")
        .bind(generate_resource_id("attachment_pending")).bind(&attachment_id).bind(&scope.actor.team_id)
        .bind(&scope.item.vault_id).bind(&input.item_id).bind(&key).bind(input.file_size).bind(size)
        .bind(&input.content_type).bind(user_id).bind(pending_attachment_upload_expiry(now)).bind(now)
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
        upload_url: upload.upload_url,
    })
}

struct SeenUpload {
    reservation_id: String,
    expires_at: OffsetDateTime,
    object: Option<storage::StorageObjectHead>,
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
    let object = object_storage
        .head(&storage_key)
        .await
        .map_err(|_| AppError::internal("Attachment object verification failed"))?;
    Ok(Some(SeenUpload {
        reservation_id,
        expires_at,
        object,
    }))
}

pub(super) async fn register(
    pool: &PgPool,
    object_storage: &dyn storage::ObjectStorage,
    signing_secret: &str,
    mode: DeploymentMode,
    user_id: &str,
    request_client_id: Option<&str>,
    input: CreateAttachmentInput,
) -> Result<CreateAttachmentResponse, AppError> {
    let seen = look_at_upload(pool, object_storage, user_id, &input.attachment_id).await?;
    let mut scope = authority(pool, mode, user_id, &input.item_id, &input.vault_id).await?;
    if input.envelope_version != ATTACHMENT_ENVELOPE_VERSION {
        return Err(AppError::bad_request(
            "Unsupported attachment envelope version",
        ));
    }
    if !is_valid_attachment_upload_key(
        signing_secret,
        &input.storage_key,
        user_id,
        &input.item_id,
        None,
    )
    .map_err(|_| AppError::internal("Attachment upload key validation failed"))?
    {
        return Err(AppError::bad_request(
            "Invalid or expired attachment upload key",
        ));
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
        || reservation.team_id != scope.actor.team_id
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
    check_quota(
        &mut scope,
        input.file_size,
        reservation.storage_size,
        Some(&reservation.id),
    )
    .await?;
    // The file that was seen must belong to the reservation that is consumed now.
    let uploaded_object = seen
        .filter(|seen| {
            seen.reservation_id == reservation.id && seen.expires_at == reservation.expires_at
        })
        .ok_or_else(|| {
            AppError::retryable_conflict("The upload reservation changed. Retry the request.")
        })?
        .object
        .ok_or_else(|| {
            AppError::bad_request("Uploaded attachment does not match the reserved encrypted size.")
        })?;
    if uploaded_object.size != i64::from(reservation.storage_size) {
        return Err(AppError::bad_request(
            "Uploaded attachment does not match the reserved encrypted size.",
        ));
    }
    insert_registered_attachment(
        &mut scope.transaction,
        &input,
        &scope.item,
        user_id,
        request_client_id,
        &reservation.id,
        reservation.storage_size,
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
