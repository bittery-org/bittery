use sqlx::{query, query_as, PgPool, Postgres};

use crate::db::events::{generate_resource_id, hash_token};
use crate::db::models::{
    DbPublicShareLinkRow, DbShareAccessLogRow, DbShareLinkContentRow, DbShareLinkRow,
};
use crate::error::AppError;
use crate::shared::transaction::{acquire_advisory_lock, database_error};

const MAX_LINKS_OF_AN_ITEM: i64 = 100;

/// The links to an Item, of one person if `created_by` is given: the open ones first, then the newest.
pub async fn load_share_links_for_item(
    pool: &PgPool,
    item_id: &str,
    created_by: Option<&str>,
) -> Result<Vec<DbShareLinkRow>, AppError> {
    query_as::<_, DbShareLinkRow>(
		"SELECT sl.id, sl.item_id, sl.status::text AS status, sl.access_mode::text AS access_mode, sl.is_one_time_use, sl.access_count, sl.max_access_count, sl.expires_at, sl.created_at, sl.last_accessed_at, sl.allowed_email FROM share_link sl INNER JOIN item i ON i.id = sl.item_id WHERE sl.item_id = $1 AND ($2::text IS NULL OR sl.created_by_id = $2) ORDER BY (sl.status = 'active' AND sl.expires_at > now()) DESC, sl.created_at DESC, sl.id LIMIT $3",
	)
	.bind(item_id)
	.bind(created_by)
	.bind(MAX_LINKS_OF_AN_ITEM)
	.fetch_all(pool)
	.await
	.map_err(|error| database_error(error, "Failed to load share links"))
}

/// The open links that this User made, newest first.
pub async fn load_own_open_share_links(
    pool: &PgPool,
    user_id: &str,
    cursor: Option<(time::OffsetDateTime, String)>,
    limit: i64,
) -> Result<Vec<DbShareLinkRow>, AppError> {
    let (cursor_timestamp, cursor_id) = cursor.unzip();
    query_as::<_, DbShareLinkRow>(
        "SELECT sl.id, sl.item_id, sl.status::text AS status, sl.access_mode::text AS access_mode, sl.is_one_time_use, sl.access_count, sl.max_access_count, sl.expires_at, sl.created_at, sl.last_accessed_at, sl.allowed_email FROM share_link sl INNER JOIN item i ON i.id = sl.item_id INNER JOIN vault_key vk ON vk.vault_id = i.vault_id AND vk.user_id = sl.created_by_id WHERE sl.created_by_id = $1 AND sl.status = 'active' AND sl.expires_at > now() AND stays_with($1, i.vault_id) AND ($2::timestamptz IS NULL OR (sl.created_at, sl.id) < ($2, $3)) ORDER BY sl.created_at DESC, sl.id DESC LIMIT $4",
    )
    .bind(user_id)
    .bind(cursor_timestamp)
    .bind(cursor_id)
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(|error| database_error(error, "Failed to load own share links"))
}

/// `token` is the caller-supplied plaintext; only its digest is ever compared,
/// because `share_link.token_hash` never holds the token itself.
pub async fn load_public_share_link_by_token(
    pool: &PgPool,
    token: &str,
) -> Result<Option<DbPublicShareLinkRow>, AppError> {
    query_as::<_, DbPublicShareLinkRow>(
		"SELECT sl.id, sl.status::text AS status, sl.access_mode::text AS access_mode, sl.is_one_time_use, sl.expires_at, sl.allowed_email, CASE WHEN sl.shows_sender THEN u.name END AS sender_name FROM share_link sl INNER JOIN \"user\" u ON u.id = sl.created_by_id WHERE sl.token_hash = $1 LIMIT 1",
	)
	.bind(hash_token(token))
	.fetch_optional(pool)
	.await
	.map_err(|error| database_error(error, "Failed to load public share link"))
}

const LOG_FAILED: &str = "Failed to record share access log";

/// A refusal for the same reason with less than an hour between them is one entry with its number and the
/// time of the last one. So nobody can fill the log from outside.
pub async fn log_share_refusal(
    pool: &PgPool,
    share_link_id: &str,
    email: Option<&str>,
    reason: &str,
) -> Result<(), AppError> {
    let failed = |error| database_error(error, LOG_FAILED);
    let mut transaction = pool.begin().await.map_err(failed)?;
    // Two refusals at once would both find no entry to count on.
    let key = format!("share-refusal:{share_link_id}");
    acquire_advisory_lock(&mut *transaction, &key, LOG_FAILED).await?;
    let counted = query("UPDATE share_access_log SET tries = tries + 1, accessed_by_email = $3, accessed_at = clock_timestamp() WHERE id = (SELECT id FROM share_access_log WHERE share_link_id = $1 AND NOT success AND failure_reason = $2 AND team_id IS NOT DISTINCT FROM (SELECT v.team_id FROM share_link sl JOIN item i ON i.id = sl.item_id JOIN vault v ON v.id = i.vault_id WHERE sl.id = $1) AND accessed_at > now() - interval '1 hour' ORDER BY accessed_at DESC LIMIT 1)")
        .bind(share_link_id)
        .bind(reason)
        .bind(email)
        .execute(&mut *transaction)
        .await
        .map_err(failed)?;
    if counted.rows_affected() == 0 {
        log_share_access(&mut *transaction, share_link_id, email, Some(reason)).await?;
    }
    transaction.commit().await.map_err(failed)
}

/// Without a `refusal` the link was opened. That is written together with the opening.
pub async fn log_share_access<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
    share_link_id: &str,
    email: Option<&str>,
    refusal: Option<&str>,
) -> Result<(), AppError> {
    query(
		"INSERT INTO share_access_log (id, share_link_id, team_id, accessed_by_email, success, failure_reason, accessed_at) VALUES ($1, $2, (SELECT v.team_id FROM share_link sl JOIN item i ON i.id = sl.item_id JOIN vault v ON v.id = i.vault_id WHERE sl.id = $2), $3, $4, $5, $6)",
	)
	.bind(generate_resource_id("share_access"))
	.bind(share_link_id)
	.bind(email)
	.bind(refusal.is_none())
	.bind(refusal)
	.bind(time::OffsetDateTime::now_utc())
	.execute(executor)
	.await
	.map_err(|error| database_error(error, LOG_FAILED))?;
    Ok(())
}

/// Counts one access and answers the content, unless the link has ended. The last access that a link
/// allows ends it, so the content is gone from the database once this commits.
pub async fn open_share_link<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
    share_link_id: &str,
    now: time::OffsetDateTime,
) -> Result<Option<DbShareLinkContentRow>, AppError> {
    query_as::<_, DbShareLinkContentRow>(
        r#"WITH link AS (
            SELECT id, encrypted_item_data, encryption_iv,
                   coalesce(access_count + 1 >= max_access_count, false) AS ends
            FROM share_link WHERE id = $1 AND status = 'active' AND expires_at > $2
            FOR UPDATE
        )
        UPDATE share_link SET access_count = access_count + 1, last_accessed_at = $2,
            status = CASE WHEN link.ends THEN 'exhausted' ELSE status END,
            ended_at = CASE WHEN link.ends THEN $2 END,
            encrypted_item_data = CASE WHEN NOT link.ends THEN link.encrypted_item_data END,
            encryption_iv = CASE WHEN NOT link.ends THEN link.encryption_iv END
        FROM link WHERE share_link.id = link.id
        RETURNING link.encrypted_item_data, link.encryption_iv"#,
    )
    .bind(share_link_id)
    .bind(now)
    .fetch_optional(executor)
    .await
    .map_err(|error| database_error(error, "Failed to open share link"))
}

pub async fn load_share_access_logs(
    pool: &PgPool,
    share_link_id: &str,
    cursor: Option<(time::OffsetDateTime, String)>,
    limit: i64,
) -> Result<Vec<DbShareAccessLogRow>, AppError> {
    let cursor_timestamp = cursor.as_ref().map(|(timestamp, _)| *timestamp);
    let cursor_id = cursor.as_ref().map(|(_, id)| id.as_str());
    query_as::<_, DbShareAccessLogRow>(
		"SELECT id, accessed_by_email, success, failure_reason, tries, accessed_at FROM share_access_log WHERE share_link_id = $1 AND ($2::timestamptz IS NULL OR (accessed_at, id) < ($2, $3)) ORDER BY accessed_at DESC, id DESC LIMIT $4",
	)
	.bind(share_link_id)
	.bind(cursor_timestamp)
	.bind(cursor_id)
	.bind(limit)
	.fetch_all(pool)
	.await
	.map_err(|error| database_error(error, "Failed to load share access logs"))
}
