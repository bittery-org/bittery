//! The sign-ins that the administrators of a Team read in its log, with address and browser.
use serde_json::{json, Value};
use sqlx::{query, query_as, PgPool, Postgres};

use crate::{
    db::events::generate_resource_id,
    domains::{sessions::service::RequestMetadata, teams::audit::mask_ip},
    error::AppError,
    shared::{rate_limit::address_key, transaction::database_error},
    AppState,
};

/// Somebody proved who they are.
pub(crate) async fn record<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
    request: &RequestMetadata,
    user_id: &str,
    action: &str,
    metadata: Option<Value>,
) -> Result<(), AppError> {
    query("INSERT INTO audit_log (id, user_id, user_name, team_id, action, entity_type, entity_id, ip_address, user_agent, metadata, created_at) VALUES ($1, $2, (SELECT name FROM \"user\" WHERE id = $2), (SELECT team_id FROM \"user\" WHERE id = $2), $3, 'user', $2, $4, left($5, 512), $6, now())")
        .bind(generate_resource_id("audit"))
        .bind(user_id)
        .bind(action)
        .bind(&request.ip_address)
        .bind(&request.user_agent)
        .bind(metadata.map(|metadata| metadata.to_string()))
        .execute(executor)
        .await
        .map_err(|error| database_error(error, "Failed to record sign-in"))?;
    Ok(())
}

/// Somebody did not. The answer never waits for this, so it says nothing about whether there is an
/// Account. A try without one belongs to no Team and goes to the log of the Server.
pub(super) fn record_failure(
    app_state: &AppState,
    request: &RequestMetadata,
    user_id: Option<String>,
    action: &'static str,
) {
    let pool = app_state.db_pool.clone();
    let request = request.clone();
    tokio::spawn(async move {
        let Some(user_id) = user_id else {
            let from = mask_ip(request.ip_address.as_deref());
            tracing::info!(action, from, "Somebody tried an unknown email address");
            return;
        };
        if let Err(error) = count_failure(&pool, &request, &user_id, action).await {
            tracing::error!(%error, "Failed to record a sign-in that failed");
        }
    });
}

/// Tries from one address, or from one IPv6 network, with less than an hour between them are one event with their number and the
/// time of the last one. So nobody can fill the log from outside.
async fn count_failure(
    pool: &PgPool,
    request: &RequestMetadata,
    user_id: &str,
    action: &str,
) -> Result<(), AppError> {
    let failed = |error| database_error(error, "Failed to record sign-in");
    let mut transaction = pool.begin().await.map_err(failed)?;
    // Two tries at once would both find no event to count on.
    query("SELECT pg_advisory_xact_lock(hashtext('bittery:failed-sign-in'), hashtext($1))")
        .bind(user_id)
        .execute(&mut *transaction)
        .await
        .map_err(failed)?;
    let events: Vec<(String, Option<String>)> = query_as("SELECT id, ip_address FROM audit_log WHERE user_id = $1 AND action = $2 AND team_id IS NOT DISTINCT FROM (SELECT team_id FROM \"user\" WHERE id = $1) AND created_at > now() - interval '1 hour' ORDER BY created_at DESC")
        .bind(user_id)
        .bind(action)
        .fetch_all(&mut *transaction)
        .await
        .map_err(failed)?;
    let from = address_key(request.ip_address.as_deref());
    let same = |(_, address): &&(String, Option<String>)| address_key(address.as_deref()) == from;
    if let Some((event, _)) = events.iter().find(same) {
        query("UPDATE audit_log SET metadata = jsonb_build_object('tries', (metadata::jsonb->>'tries')::bigint + 1)::text, ip_address = $2, user_agent = left($3, 512), created_at = clock_timestamp() WHERE id = $1")
            .bind(event)
            .bind(&request.ip_address)
            .bind(&request.user_agent)
            .execute(&mut *transaction)
            .await
            .map_err(failed)?;
    } else {
        let first = Some(json!({ "tries": 1 }));
        record(&mut *transaction, request, user_id, action, first).await?;
    }
    transaction.commit().await.map_err(failed)
}

#[cfg(test)]
#[path = "sign_in_log_tests.rs"]
mod tests;
