use sqlx::{query, query_as, PgPool, Postgres};

use crate::db::events::{generate_resource_id, hash_token};
use crate::db::models::{
    DbPublicShareLinkRow, DbShareAccessLogRow, DbShareLinkAllowedEmailRow, DbShareLinkContentRow,
    DbShareLinkRow,
};
use crate::error::AppError;
use crate::shared::transaction::database_error;

const MAX_LINKS_OF_AN_ITEM: i64 = 100;

/// The links to an Item, of one person if `created_by` is given: the open ones first, then the newest.
pub async fn load_share_links_for_item(
    pool: &PgPool,
    item_id: &str,
    created_by: Option<&str>,
) -> Result<Vec<DbShareLinkRow>, AppError> {
    query_as::<_, DbShareLinkRow>(
		"SELECT sl.id, sl.item_id, sl.created_by_id, sl.status::text AS status, sl.access_mode::text AS access_mode, sl.is_one_time_use, sl.access_count, sl.max_access_count, sl.expires_at, sl.created_at, sl.last_accessed_at, i.vault_id FROM share_link sl INNER JOIN item i ON i.id = sl.item_id WHERE sl.item_id = $1 AND ($2::text IS NULL OR sl.created_by_id = $2) ORDER BY (sl.status = 'active' AND sl.expires_at > now()) DESC, sl.created_at DESC, sl.id LIMIT $3",
	)
	.bind(item_id)
	.bind(created_by)
	.bind(MAX_LINKS_OF_AN_ITEM)
	.fetch_all(pool)
	.await
	.map_err(|error| database_error(error, "Failed to load share links"))
}

/// The open links that this User made, newest first. A Vault that Travel mode hides stays hidden here.
pub async fn load_own_open_share_links(
    pool: &PgPool,
    user_id: &str,
    cursor: Option<(time::OffsetDateTime, String)>,
    limit: i64,
) -> Result<Vec<DbShareLinkRow>, AppError> {
    let (cursor_timestamp, cursor_id) = cursor.unzip();
    query_as::<_, DbShareLinkRow>(
        "SELECT sl.id, sl.item_id, sl.created_by_id, sl.status::text AS status, sl.access_mode::text AS access_mode, sl.is_one_time_use, sl.access_count, sl.max_access_count, sl.expires_at, sl.created_at, sl.last_accessed_at, i.vault_id FROM share_link sl INNER JOIN item i ON i.id = sl.item_id INNER JOIN vault_key vk ON vk.vault_id = i.vault_id AND vk.user_id = sl.created_by_id WHERE sl.created_by_id = $1 AND sl.status = 'active' AND sl.expires_at > now() AND NOT EXISTS (SELECT 1 FROM user_travel_mode travel WHERE travel.user_id = $1 AND travel.enabled AND i.vault_id = ANY(travel.hidden_vault_ids)) AND ($2::timestamptz IS NULL OR (sl.created_at, sl.id) < ($2, $3)) ORDER BY sl.created_at DESC, sl.id DESC LIMIT $4",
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
		"SELECT sl.id, sl.status::text AS status, sl.access_mode::text AS access_mode, sl.is_one_time_use, sl.access_count, sl.max_access_count, sl.expires_at, CASE WHEN sl.shows_sender THEN u.name END AS sender_name FROM share_link sl INNER JOIN \"user\" u ON u.id = sl.created_by_id WHERE sl.token_hash = $1 LIMIT 1",
	)
	.bind(hash_token(token))
	.fetch_optional(pool)
	.await
	.map_err(|error| database_error(error, "Failed to load public share link"))
}

pub async fn load_allowed_emails_for_links(
    pool: &PgPool,
    link_ids: &[String],
) -> Result<std::collections::HashMap<String, Vec<DbShareLinkAllowedEmailRow>>, AppError> {
    if link_ids.is_empty() {
        return Ok(std::collections::HashMap::new());
    }

    let rows = query_as::<_, DbShareLinkAllowedEmailRow>(
		"SELECT id, share_link_id, email, verified, verified_at, created_at FROM share_link_allowed_email WHERE share_link_id = ANY($1) ORDER BY created_at ASC",
	)
	.bind(link_ids)
	.fetch_all(pool)
	.await
	.map_err(|error| database_error(error, "Failed to load share link allowed emails"))?;

    let mut grouped = std::collections::HashMap::new();
    for row in rows {
        grouped
            .entry(row.share_link_id.clone())
            .or_insert_with(Vec::new)
            .push(row);
    }

    Ok(grouped)
}

pub async fn log_share_access(
    pool: &PgPool,
    share_link_id: &str,
    email: Option<&str>,
    success: bool,
    failure_reason: Option<&str>,
) -> Result<(), AppError> {
    query(
		"INSERT INTO share_access_log (id, share_link_id, accessed_by_email, ip_address, user_agent, success, failure_reason, accessed_at) VALUES ($1, $2, $3, NULL, NULL, $4, $5, $6)",
	)
	.bind(generate_resource_id("share_access"))
	.bind(share_link_id)
	.bind(email)
	.bind(success)
	.bind(failure_reason)
	.bind(time::OffsetDateTime::now_utc())
	.execute(pool)
	.await
	.map_err(|error| database_error(error, "Failed to record share access log"))?;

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
            SELECT id, encrypted_item_data, encryption_iv, encrypted_share_key, share_key_iv,
                   coalesce(access_count + 1 >= max_access_count, false) AS ends
            FROM share_link WHERE id = $1 AND status = 'active' AND expires_at > $2
            FOR UPDATE
        )
        UPDATE share_link SET access_count = access_count + 1, last_accessed_at = $2,
            status = CASE WHEN link.ends THEN 'exhausted' ELSE status END,
            ended_at = CASE WHEN link.ends THEN $2 END,
            encrypted_item_data = CASE WHEN NOT link.ends THEN link.encrypted_item_data END,
            encryption_iv = CASE WHEN NOT link.ends THEN link.encryption_iv END,
            encrypted_share_key = CASE WHEN NOT link.ends THEN link.encrypted_share_key END,
            share_key_iv = CASE WHEN NOT link.ends THEN link.share_key_iv END
        FROM link WHERE share_link.id = link.id
        RETURNING link.encrypted_item_data, link.encryption_iv, link.encrypted_share_key, link.share_key_iv"#,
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
		"SELECT id, accessed_by_email, ip_address, user_agent, success, failure_reason, accessed_at FROM share_access_log WHERE share_link_id = $1 AND ($2::timestamptz IS NULL OR (accessed_at, id) < ($2, $3)) ORDER BY accessed_at DESC, id DESC LIMIT $4",
	)
	.bind(share_link_id)
	.bind(cursor_timestamp)
	.bind(cursor_id)
	.bind(limit)
	.fetch_all(pool)
	.await
	.map_err(|error| database_error(error, "Failed to load share access logs"))
}
