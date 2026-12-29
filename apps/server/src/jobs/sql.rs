use sqlx::{query, query_as, query_scalar, PgPool};
use time::{Duration, OffsetDateTime};
use tracing::info;

use crate::db::events::begin_sync_event_transaction;

const EXPIRED_SESSION_BATCH_SIZE: i64 = 1000;
const SYNC_EVENT_RETENTION_DAYS: i64 = 30;
/// Comfortably longer than the longest limiter window (the 24h share-link
/// counter), so pruning can never reset a window that is still in force.
const RATE_LIMIT_STATE_RETENTION_DAYS: i64 = 2;
/// How long the page behind a link can say why it ended.
const ENDED_SHARE_LINK_DAYS: i64 = 30;
/// How long an expired Invitation can be sent again as it was.
const EXPIRED_INVITATION_DAYS: i64 = 30;
/// How long the name of a deleted Account stays with the Vaults it could open.
const DELETED_FORMER_MEMBER_DAYS: i64 = 365;
/// How long the administrators of a Team can read what happened.
const EVENT_RETENTION_DAYS: i64 = 365;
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

    query("DELETE FROM ended_session WHERE expires_at < now()")
        .execute(pool)
        .await?;

    if total_deleted > 0 {
        info!(deleted = total_deleted, "expired-session-cleanup completed");
    }

    Ok(total_deleted)
}

/// Deletes codes that nobody can use any more. Those of a share link that is still open stay, because
/// their number limits how many one address gets.
pub async fn cleanup_verification_codes(pool: &PgPool) -> Result<u64, sqlx::Error> {
    let deleted = query("DELETE FROM verification_code code WHERE expires_at < now() AND NOT EXISTS (SELECT 1 FROM share_link link WHERE link.id = code.share_link_id AND link.status = 'active')")
        .execute(pool)
        .await?
        .rows_affected();
    if deleted > 0 {
        info!(deleted, "verification-code-cleanup completed");
    }
    Ok(deleted)
}

pub async fn prune_sync_events(pool: &PgPool) -> Result<u64, sqlx::Error> {
    let cutoff = OffsetDateTime::now_utc() - Duration::days(SYNC_EVENT_RETENTION_DAYS);
    // Always everything up to one place, which is noted in the same step. The last event that is old enough
    // stays. So a Device that has read up to it can still name it, and the log is never empty again.
    let mut transaction = pool.begin().await?;
    let (through, deleted): (Option<i64>, i64) = query_as(
        "WITH pruned AS (DELETE FROM sync_event WHERE seq < (SELECT max(seq) FROM sync_event WHERE created_at < $1) RETURNING seq) SELECT max(seq), count(*) FROM pruned",
    )
    .bind(cutoff)
    .fetch_one(&mut *transaction)
    .await?;
    let Some(through) = through else {
        return Ok(0);
    };
    let deleted = deleted.unsigned_abs();
    query("UPDATE sync_history SET pruned_through = $1")
        .bind(through)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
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

/// An expired reservation goes at once. A trigger lists its file for deletion.
pub async fn cleanup_pending_attachment_uploads(pool: &PgPool) -> Result<u64, sqlx::Error> {
    let deleted = query(
        "DELETE FROM pending_attachment_upload WHERE consumed_at IS NULL AND expires_at < now()",
    )
    .execute(pool)
    .await?
    .rows_affected();
    if deleted > 0 {
        info!(deleted, "pending-attachment-upload-cleanup completed");
    }
    Ok(deleted)
}

/// Deletes the content of expired links, and 30 days after the end of any link its token, so that
/// nobody can ask about it any more. The row stays as long as the access log, which belongs to it.
pub async fn cleanup_share_links(pool: &PgPool) -> Result<u64, sqlx::Error> {
    let now = OffsetDateTime::now_utc();
    let expired = query("UPDATE share_link SET status = 'expired', ended_at = expires_at, encrypted_item_data = NULL, encryption_iv = NULL WHERE status = 'active' AND expires_at <= $1")
        .bind(now)
        .execute(pool)
        .await?
        .rows_affected();
    query("UPDATE share_link SET token_hash = NULL WHERE token_hash IS NOT NULL AND ended_at < $1")
        .bind(now - Duration::days(ENDED_SHARE_LINK_DAYS))
        .execute(pool)
        .await?;
    if expired > 0 {
        info!(expired, "share-link-cleanup completed");
    }
    Ok(expired)
}

/// An Invitation that was declined, or that nobody sent again after it expired, goes with its wishes.
pub async fn cleanup_expired_invitations(pool: &PgPool) -> Result<u64, sqlx::Error> {
    let deleted =
        query("DELETE FROM team_invitation WHERE status <> 'accepted' AND expires_at < $1")
            .bind(OffsetDateTime::now_utc() - Duration::days(EXPIRED_INVITATION_DAYS))
            .execute(pool)
            .await?
            .rows_affected();
    if deleted > 0 {
        info!(
            deleted,
            retention_days = EXPIRED_INVITATION_DAYS,
            "expired-invitation-cleanup completed"
        );
    }
    Ok(deleted)
}

/// Deletes old events of the Team log, and with them each link that ended before, because it names the
/// address of its receiver. Only that an Account was deleted stays, without a name and a Team: its
/// User ID may never be used again.
pub async fn prune_events(pool: &PgPool) -> Result<u64, sqlx::Error> {
    let cutoff = OffsetDateTime::now_utc() - Duration::days(EVENT_RETENTION_DAYS);
    let mut deleted = 0;
    for statement in [
        "DELETE FROM audit_log WHERE created_at < $1 AND action <> 'account_deleted'",
        "DELETE FROM share_access_log WHERE accessed_at < $1",
        "DELETE FROM share_link WHERE ended_at < $1",
    ] {
        let done = query(statement).bind(cutoff).execute(pool).await?;
        deleted += done.rows_affected();
    }
    query("UPDATE audit_log SET user_name = NULL, team_id = NULL WHERE created_at < $1 AND (user_name IS NOT NULL OR team_id IS NOT NULL)")
        .bind(cutoff)
        .execute(pool)
        .await?;
    if deleted > 0 {
        info!(
            deleted,
            retention_days = EVENT_RETENTION_DAYS,
            "event-pruning completed"
        );
    }
    Ok(deleted)
}

/// Forgets the names of deleted Accounts, also on the devices of those who manage the Vaults.
pub async fn cleanup_former_members(pool: &PgPool) -> Result<u64, sqlx::Error> {
    let mut transaction = begin_sync_event_transaction(pool).await?;
    let deleted = query(
        r#"
        WITH deleted AS (
            DELETE FROM vault_former_member former
            WHERE access_ended_at < $1
              AND NOT EXISTS (SELECT 1 FROM "user" WHERE id = former.user_id)
            RETURNING vault_id, user_id
        )
        INSERT INTO sync_event (id, event_type, entity_id, entity_type, vault_id, user_id)
        SELECT 'sync_' || replace(gen_random_uuid()::text, '-', ''), 'vault_updated', vault_id,
               'vault', vault_id, user_id
        FROM deleted
        "#,
    )
    .bind(OffsetDateTime::now_utc() - Duration::days(DELETED_FORMER_MEMBER_DAYS))
    .execute(&mut *transaction)
    .await?
    .rows_affected();
    transaction.commit().await?;
    if deleted > 0 {
        info!(deleted, "former-member-cleanup completed");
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
                RETURNING id, vault_id, last_modified_by
            )
            INSERT INTO sync_event (id, event_type, entity_id, entity_type, vault_id, user_id)
            SELECT 'syncevt_' || replace(gen_random_uuid()::text, '-', ''), 'item_permanently_deleted',
                   id, 'item', vault_id, last_modified_by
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
