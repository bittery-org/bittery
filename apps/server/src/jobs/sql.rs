use sqlx::{query, query_as, query_scalar, PgPool};
use time::{Duration, OffsetDateTime};
use tracing::{error, info};

use crate::{
    db::events::begin_sync_event_transaction, db::models::DbPendingAttachmentUploadRow,
    integrations::storage, shared::transaction::acquire_operation_lock,
};

const EXPIRED_SESSION_BATCH_SIZE: i64 = 1000;
const PENDING_ATTACHMENT_UPLOAD_BATCH_SIZE: i64 = 100;
const SYNC_EVENT_RETENTION_DAYS: i64 = 30;
/// Comfortably longer than the longest limiter window (the 24h share-link
/// counter) and the 24h Redis attempt retention it mirrors, so pruning can never
/// reset a window that is still in force.
const RATE_LIMIT_STATE_RETENTION_DAYS: i64 = 2;
const TOMBSTONE_RETENTION_DAYS: i64 = 90;
const TOMBSTONE_BATCH_SIZE: i64 = 200;

pub async fn cleanup_expired_sessions(pool: &PgPool) -> Result<u64, sqlx::Error> {
    let mut total_deleted = 0;

    loop {
        let now = OffsetDateTime::now_utc();
        let expired_session_ids = query_scalar::<_, String>(
            "SELECT id FROM session WHERE expires_at < $1 ORDER BY expires_at ASC, id ASC LIMIT $2",
        )
        .bind(now)
        .bind(EXPIRED_SESSION_BATCH_SIZE)
        .fetch_all(pool)
        .await?;

        if expired_session_ids.is_empty() {
            break;
        }

        query("DELETE FROM session WHERE id = ANY($1)")
            .bind(&expired_session_ids)
            .execute(pool)
            .await?;

        total_deleted += expired_session_ids.len() as u64;
    }

    if total_deleted > 0 {
        info!(deleted = total_deleted, "expired-session-cleanup completed");
    }

    Ok(total_deleted)
}

pub async fn prune_sync_events(pool: &PgPool) -> Result<u64, sqlx::Error> {
    let cutoff = OffsetDateTime::now_utc() - Duration::days(SYNC_EVENT_RETENTION_DAYS);
    let deleted = query("DELETE FROM sync_event WHERE created_at < $1")
        .bind(cutoff)
        .execute(pool)
        .await?;

    let deleted = deleted.rows_affected();
    if deleted > 0 {
        info!(
            deleted,
            retention_days = SYNC_EVENT_RETENTION_DAYS,
            "sync-event-pruning completed"
        );
    }

    Ok(deleted)
}

/// Rate-limit keys are attacker-influenced (IPs, email hashes), so every new
/// scope/key pair inserts a row that nothing else ever deletes. Evict rows that
/// have been idle past the retention window, but never one that is still locked
/// out — dropping a live `locked_until` would hand the caller a fresh budget.
pub async fn prune_rate_limit_state(pool: &PgPool) -> Result<u64, sqlx::Error> {
    let now = OffsetDateTime::now_utc();
    let cutoff = now - Duration::days(RATE_LIMIT_STATE_RETENTION_DAYS);
    let deleted = query(
        "DELETE FROM rate_limit_state WHERE updated_at < $1 AND (locked_until IS NULL OR locked_until < $2)",
    )
    .bind(cutoff)
    .bind(now)
    .execute(pool)
    .await?;

    let deleted = deleted.rows_affected();
    if deleted > 0 {
        info!(
            deleted,
            retention_days = RATE_LIMIT_STATE_RETENTION_DAYS,
            "rate-limit-state-pruning completed"
        );
    }

    Ok(deleted)
}

pub async fn cleanup_pending_attachment_uploads(
    pool: &PgPool,
    object_storage: &dyn storage::ObjectStorage,
) -> Result<u64, Box<dyn std::error::Error + Send + Sync>> {
    let mut total_deleted = 0;

    loop {
        let now = OffsetDateTime::now_utc();
        let expired_reservations = query_as::<_, DbPendingAttachmentUploadRow>(
			"SELECT id, storage_key FROM pending_attachment_upload WHERE consumed_at IS NULL AND expires_at < $1 LIMIT $2",
		)
		.bind(now)
		.bind(PENDING_ATTACHMENT_UPLOAD_BATCH_SIZE)
		.fetch_all(pool)
		.await?;

        if expired_reservations.is_empty() {
            break;
        }

        for reservation in &expired_reservations {
            if let Err(error) = object_storage.delete(&reservation.storage_key).await {
                error!(
                    storage_key = %reservation.storage_key,
                    error = %error,
                    "pending-attachment-upload-cleanup failed to delete object"
                );
            }
        }

        let expired_ids: Vec<String> = expired_reservations.iter().map(|r| r.id.clone()).collect();

        query("DELETE FROM pending_attachment_upload WHERE id = ANY($1)")
            .bind(&expired_ids)
            .execute(pool)
            .await?;

        total_deleted += expired_reservations.len() as u64;

        if expired_reservations.len() < PENDING_ATTACHMENT_UPLOAD_BATCH_SIZE as usize {
            break;
        }
    }

    if total_deleted > 0 {
        info!(
            deleted = total_deleted,
            "pending-attachment-upload-cleanup completed"
        );
    }

    Ok(total_deleted)
}

/// Deletes expired unconfirmed or explicitly abandoned Vault-image staging objects.
///
/// The Operation advisory lock remains held across the idempotent object delete. The stable object
/// key can therefore never be rebound to a later generation while an old delete is in flight.
pub async fn cleanup_vault_image_staging(
    pool: &PgPool,
    object_storage: &dyn storage::ObjectStorage,
) -> Result<u64, Box<dyn std::error::Error + Send + Sync>> {
    #[cfg(test)]
    {
        let expired = query_scalar::<_, String>("UPDATE vault_image_staging SET state = 'cleanup_pending', updated_at = NOW() WHERE state = 'unconfirmed' AND lease_expires_at <= NOW() RETURNING operation_id")
            .fetch_all(pool)
            .await?;
        for operation_id in &expired {
            crate::test_support::fail_vault_image_database_boundary(
                operation_id,
                crate::test_support::VaultImageDatabaseBoundary::ExpiryMark,
            )?;
        }
    }
    #[cfg(not(test))]
    query("UPDATE vault_image_staging SET state = 'cleanup_pending', updated_at = NOW() WHERE state = 'unconfirmed' AND lease_expires_at <= NOW()")
        .execute(pool)
        .await?;
    let candidates = query_as::<_, (String, String, i64)>(
        "SELECT user_id, operation_id, generation FROM vault_image_staging WHERE state = 'cleanup_pending' ORDER BY updated_at, user_id, operation_id LIMIT 100",
    )
    .fetch_all(pool)
    .await?;
    #[cfg(test)]
    for (_, operation_id, _) in &candidates {
        crate::test_support::fail_vault_image_database_boundary(
            operation_id,
            crate::test_support::VaultImageDatabaseBoundary::CandidateSelection,
        )?;
    }
    let mut deleted = 0;
    for (user_id, operation_id, selected_generation) in candidates {
        let mut transaction = pool.begin().await?;
        acquire_operation_lock(
            &mut *transaction,
            &user_id,
            &operation_id,
            "Failed to lock Vault image staging cleanup",
        )
        .await?;
        let row = query_as::<_, (String, i64)>(
            "SELECT object_key, generation FROM vault_image_staging WHERE user_id = $1 AND operation_id = $2 AND state = 'cleanup_pending' AND generation = $3 FOR UPDATE",
        )
        .bind(&user_id)
        .bind(&operation_id)
        .bind(selected_generation)
        .fetch_optional(&mut *transaction)
        .await?;
        let Some((object_key, generation)) = row else {
            transaction.rollback().await?;
            continue;
        };
        crate::domains::vaults::stored_object_cleanup::lock_objects(
            &mut transaction,
            &[&object_key],
        )
        .await?;
        #[cfg(test)]
        crate::test_support::fail_vault_image_database_boundary(
            &operation_id,
            crate::test_support::VaultImageDatabaseBoundary::RowSelection,
        )?;
        if !crate::domains::vaults::stored_object_cleanup::is_referenced(
            &mut transaction,
            &object_key,
        )
        .await?
        {
            if let Err(error) = object_storage.delete(&object_key).await {
                transaction.rollback().await?;
                error!(%error, %object_key, "vault-image-staging cleanup will retry object deletion");
                continue;
            }
        }
        let result = query("DELETE FROM vault_image_staging WHERE user_id = $1 AND operation_id = $2 AND generation = $3 AND state = 'cleanup_pending'")
            .bind(&user_id)
            .bind(&operation_id)
            .bind(generation)
            .execute(&mut *transaction)
            .await?;
        #[cfg(test)]
        crate::test_support::fail_vault_image_database_boundary(
            &operation_id,
            crate::test_support::VaultImageDatabaseBoundary::FinalDelete,
        )?;
        #[cfg(test)]
        crate::test_support::fail_vault_image_database_boundary(
            &operation_id,
            crate::test_support::VaultImageDatabaseBoundary::CleanupCommit,
        )?;
        transaction.commit().await?;
        deleted += result.rows_affected();
    }
    Ok(deleted)
}

pub async fn cleanup_tombstones(pool: &PgPool) -> Result<u64, sqlx::Error> {
    let cutoff = OffsetDateTime::now_utc() - Duration::days(TOMBSTONE_RETENTION_DAYS);
    let mut total_deleted = 0;

    loop {
        // Only the rows that are still in the Trash at this turn in the write order go, so an Item
        // that somebody restored while the job waited survives.
        let mut transaction = begin_sync_event_transaction(pool).await?;
        let deleted = query(
            r#"
            WITH deleted AS (
                DELETE FROM item
                WHERE id IN (SELECT id FROM item WHERE deleted_at < $1 LIMIT $2)
                RETURNING id, vault_id, last_modified_by, version
            )
            INSERT INTO sync_event (id, event_type, entity_id, entity_type, vault_id, user_id, version, metadata)
            SELECT 'syncevt_' || replace(gen_random_uuid()::text, '-', ''), 'item_permanently_deleted',
                   id, 'item', vault_id, last_modified_by, version, '{"reason":"tombstone_cleanup"}'
            FROM deleted
            "#,
        )
        .bind(cutoff)
        .bind(TOMBSTONE_BATCH_SIZE)
        .execute(transaction.as_mut())
        .await?
        .rows_affected();
        transaction.commit().await?;
        if deleted == 0 {
            break;
        }
        total_deleted += deleted;
    }

    if total_deleted > 0 {
        info!(
            deleted = total_deleted,
            retention_days = TOMBSTONE_RETENTION_DAYS,
            "tombstone-cleanup completed"
        );
    }

    Ok(total_deleted)
}

#[cfg(test)]
#[path = "sql_tests.rs"]
mod tests;
