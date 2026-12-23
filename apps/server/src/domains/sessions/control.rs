use rand::random;
use serde_json::Value;
use sqlx::{query, query_as, query_scalar, PgPool, Postgres, Transaction};
use time::OffsetDateTime;

use crate::{error::AppError, shared::transaction::database_error};

const SESSION_REVOKED_AUDIT_ACTION: &str = "session_revoked";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRevocationRecord {
    pub timestamp: i64,
    pub reason: Option<String>,
}

#[derive(sqlx::FromRow)]
struct DbSessionRevocationAuditRow {
    metadata: Option<String>,
    created_at: OffsetDateTime,
}

/// Refuses a request whose Session ended while it waited for its turn to write.
pub(crate) async fn require_session(
    transaction: &mut Transaction<'_, Postgres>,
    session_id: &str,
) -> Result<(), AppError> {
    let exists: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM session WHERE id = $1)")
        .bind(session_id)
        .fetch_one(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Session store is unavailable"))?;
    if exists {
        Ok(())
    } else {
        Err(AppError::unauthorized("Session expired"))
    }
}

/// Refuses what a proof was given for if the User's credentials were replaced since. The lock makes a
/// change of the credentials wait until the caller has committed, and then finds what the caller wrote.
pub(crate) async fn require_current_verifier(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
    proved_verifier: &str,
) -> Result<(), AppError> {
    query_scalar::<_, i32>("SELECT 1 FROM \"user\" WHERE id = $1 AND srp_verifier = $2 FOR SHARE")
        .bind(user_id)
        .bind(proved_verifier)
        .fetch_optional(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to check the credentials"))?
        .map(|_| ())
        .ok_or_else(|| AppError::unauthorized("Invalid credentials"))
}

/// Ends the User's Sessions, all but the `kept` one, together with the change that ends them. The
/// caller has replaced the credentials already, so no sign-in with the old ones comes in behind this.
pub(crate) async fn end_sessions(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
    kept: Option<&str>,
) -> Result<Vec<String>, AppError> {
    query_scalar("DELETE FROM session WHERE user_id = $1 AND id IS DISTINCT FROM $2 RETURNING id")
        .bind(user_id)
        .bind(kept)
        .fetch_all(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Session store is unavailable"))
}

pub async fn record_session_revocations(
    pool: &PgPool,
    user_id: &str,
    session_ids: &[String],
    reason: &str,
) -> Result<(), sqlx::Error> {
    if session_ids.is_empty() {
        return Ok(());
    }

    let created_at = OffsetDateTime::now_utc();
    let metadata = serde_json::json!({ "reason": reason }).to_string();

    for session_id in session_ids {
        query(
			"INSERT INTO audit_log (id, user_id, action, entity_type, entity_id, metadata, created_at) VALUES ($1, $2, $3, 'session', $4, $5, $6)",
		)
		.bind(format!("audit_{:016x}", random::<u64>()))
		.bind(user_id)
		.bind(SESSION_REVOKED_AUDIT_ACTION)
		.bind(session_id)
		.bind(&metadata)
		.bind(created_at)
		.execute(pool)
		.await?;
    }

    Ok(())
}

pub async fn load_session_revocation(
    pool: &PgPool,
    user_id: &str,
    session_id: &str,
) -> Result<Option<SessionRevocationRecord>, sqlx::Error> {
    let row = query_as::<_, DbSessionRevocationAuditRow>(
		"SELECT metadata, created_at FROM audit_log WHERE user_id = $1 AND action = $2 AND entity_type = 'session' AND entity_id = $3 ORDER BY created_at DESC LIMIT 1",
	)
	.bind(user_id)
	.bind(SESSION_REVOKED_AUDIT_ACTION)
	.bind(session_id)
	.fetch_optional(pool)
	.await?;

    Ok(row.map(|row| SessionRevocationRecord {
        timestamp: timestamp_millis(row.created_at),
        reason: reason_from_metadata(row.metadata.as_deref()),
    }))
}

fn reason_from_metadata(metadata: Option<&str>) -> Option<String> {
    metadata
        .and_then(|value| serde_json::from_str::<Value>(value).ok())
        .and_then(|value| {
            value
                .get("reason")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
}

fn timestamp_millis(value: OffsetDateTime) -> i64 {
    (value.unix_timestamp_nanos() / 1_000_000) as i64
}

#[cfg(test)]
mod tests {
    use super::reason_from_metadata;

    #[test]
    fn extracts_reason_from_metadata_json() {
        assert_eq!(
            reason_from_metadata(Some(r#"{"reason":"device_revoked"}"#)),
            Some("device_revoked".to_string())
        );
    }

    #[test]
    fn ignores_invalid_metadata_json() {
        assert_eq!(reason_from_metadata(Some("not-json")), None);
        assert_eq!(reason_from_metadata(None), None);
    }
}
