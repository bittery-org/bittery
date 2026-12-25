//! Travel mode names the Vaults that a User takes along. While it is on, the Server leaves all others out
//! of everything it sends them, also out of a new sign-in. The SQL function `stays_with` decides that.
//!
//! Every route whose path names something of a Vault passes [`travel_mode_middleware`]. Work on another
//! Vault still arrives, because a device may have accepted it before, and its answer names only that work. A recovery still
//! gets the wrapped key of every Vault, without a name: the new master password has to open them all.
use axum::{
    body::Body,
    extract::{FromRequestParts, MatchedPath, RawPathParams, State},
    http::{Method, Request},
    middleware::Next,
    response::{IntoResponse, Response},
};
use sqlx::{query, query_scalar, AssertSqlSafe, PgPool, Postgres, Transaction};

use crate::{
    db::enums::{SyncEntityType, SyncEventType},
    db::events::{begin_sync_event_transaction, insert_user_sync_event},
    domains::sessions::{control::require_current_verifier, service::VerifiedSession},
    error::AppError,
    http::error::ApiError,
    shared::transaction::database_error,
    AppState,
};

/// The Operations of devices. A device keeps them until they arrive, so they are taken for every Vault.
/// They answer with an outcome and with nothing that the Vault holds.
const TAKES_QUEUED_WORK: &[(Method, &str)] = &[
    (Method::PUT, "/api/v1/vaults/{vaultId}"),
    (Method::POST, "/api/v1/vaults/{vaultId}/metadata-updates"),
    (Method::POST, "/api/v1/vaults/{vaultId}/deletions"),
    (Method::POST, "/api/v1/vaults/{vaultId}/item-imports"),
    (Method::PUT, "/api/v1/vaults/{vaultId}/items/{itemId}"),
    (Method::PATCH, "/api/v1/items/{itemId}"),
    (Method::DELETE, "/api/v1/items/{itemId}"),
    (Method::PATCH, "/api/v1/items/{itemId}/favorite"),
    (Method::POST, "/api/v1/items/{itemId}/restore"),
    (Method::POST, "/api/v1/items/{itemId}/moves"),
    (Method::DELETE, "/api/v1/items/{itemId}/permanent"),
    (Method::POST, "/api/v1/items/{itemId}/share-links"),
];

/// Refuses a request for a Vault that does not stay, whatever part of it the path names.
pub(crate) async fn travel_mode_middleware(
    State(state): State<AppState>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let (mut parts, body) = request.into_parts();
    let takes_queued_work = parts.extensions.get::<MatchedPath>().is_some_and(|path| {
        TAKES_QUEUED_WORK
            .iter()
            .any(|(method, route)| *method == parts.method && *route == path.as_str())
    });
    let session = parts.extensions.get::<VerifiedSession>().cloned();
    if let (Some(session), false) = (session, takes_queued_work) {
        let params = RawPathParams::from_request_parts(&mut parts, &state).await;
        for (name, id) in params.iter().flatten() {
            match stays_at_home(&state.db_pool, &session.user_id, name, id).await {
                Ok(false) => {}
                Ok(true) => {
                    // As if the User were not in the Vault, or as if there were no such thing.
                    let refused = match name {
                        "vaultId" => AppError::forbidden("Access denied to this vault"),
                        _ => AppError::not_found("Not found"),
                    };
                    return ApiError::from(refused).into_response();
                }
                Err(error) => return ApiError::from(error).into_response(),
            }
        }
    }
    next.run(Request::from_parts(parts, body)).await
}

/// Whether Travel mode is on and the ID belongs to a Vault that does not stay.
async fn stays_at_home(
    pool: &PgPool,
    user_id: &str,
    parameter: &str,
    id: &str,
) -> Result<bool, AppError> {
    let vault_of_it = match parameter {
        "vaultId" => "SELECT $2",
        "itemId" => "SELECT vault_id FROM item WHERE id = $2",
        "attachmentId" => "SELECT vault_id FROM item_attachment WHERE id = $2",
        "linkId" => {
            "SELECT i.vault_id FROM share_link sl JOIN item i ON i.id = sl.item_id WHERE sl.id = $2"
        }
        "operationId" => {
            "SELECT coalesce(
                applied_payload->>'vaultId',
                (SELECT vault_id FROM item WHERE id = entity_id),
                (SELECT i.vault_id FROM share_link sl JOIN item i ON i.id = sl.item_id WHERE sl.id = applied_payload->>'shareLinkId')
            ) FROM operation_outcome WHERE user_id = $1 AND operation_id = $2"
        }
        "planId" => "SELECT vault_id FROM vault_key_rotation_plan WHERE id = $2",
        _ => return Ok(false),
    };
    query_scalar(AssertSqlSafe(format!(
        "SELECT EXISTS (SELECT 1 FROM user_travel_mode WHERE user_id = $1)
            AND EXISTS (SELECT 1 FROM ({vault_of_it}) AS named (vault_id) WHERE NOT stays_with($1, vault_id))"
    )))
    .bind(user_id)
    .bind(id)
    .fetch_one(pool)
    .await
    .map_err(|error| database_error(error, "Failed to check Travel mode"))
}

/// The Vaults that stay, or `None` while Travel mode is off.
pub(crate) type StayingVaults = Option<Vec<String>>;

pub(crate) async fn get_travel_mode(
    pool: &PgPool,
    user_id: &str,
) -> Result<StayingVaults, AppError> {
    query_scalar("SELECT staying_vault_ids FROM user_travel_mode WHERE user_id = $1")
        .bind(user_id)
        .fetch_optional(pool)
        .await
        .map_err(|error| database_error(error, "Failed to load Travel mode"))
}

/// Turning it on again would be a way to bring Vaults back without the master password.
pub(crate) async fn enable_travel_mode(
    pool: &PgPool,
    user_id: &str,
    client_id: Option<&str>,
    staying_vault_ids: Vec<String>,
) -> Result<StayingVaults, AppError> {
    let mut transaction = begin(pool).await?;
    let sees_all: bool = query_scalar(
        "SELECT NOT EXISTS (SELECT 1 FROM unnest($2::text[]) AS staying (id) WHERE NOT EXISTS (SELECT 1 FROM vault_key WHERE user_id = $1 AND vault_id = staying.id))",
    )
    .bind(user_id)
    .bind(&staying_vault_ids)
    .fetch_one(&mut *transaction)
    .await
    .map_err(|error| database_error(error, "Failed to check the Vaults"))?;
    if !sees_all {
        return Err(AppError::bad_request(
            "One or more vaults are not accessible",
        ));
    }
    let is_new = query("INSERT INTO user_travel_mode (user_id, staying_vault_ids) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(user_id)
        .bind(&staying_vault_ids)
        .execute(&mut *transaction)
        .await
        .map_err(|error| database_error(error, "Failed to turn Travel mode on"))?
        .rows_affected()
        > 0;
    if !is_new {
        return Err(AppError::conflict("Travel mode is on already"));
    }
    tell_devices(&mut transaction, user_id, client_id).await?;
    commit(transaction).await?;
    Ok(Some(staying_vault_ids))
}

pub(crate) async fn disable_travel_mode(
    pool: &PgPool,
    user_id: &str,
    proved_verifier: &str,
    client_id: Option<&str>,
) -> Result<StayingVaults, AppError> {
    let mut transaction = begin(pool).await?;
    require_current_verifier(&mut transaction, user_id, proved_verifier).await?;
    query("DELETE FROM user_travel_mode WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *transaction)
        .await
        .map_err(|error| database_error(error, "Failed to turn Travel mode off"))?;
    tell_devices(&mut transaction, user_id, client_id).await?;
    commit(transaction).await?;
    Ok(None)
}

/// A Vault that somebody creates on the way stays with them.
pub(super) async fn take_along(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
    client_id: Option<&str>,
    vault_id: &str,
) -> Result<(), AppError> {
    let is_on = query("UPDATE user_travel_mode SET staying_vault_ids = array_append(staying_vault_ids, $2) WHERE user_id = $1")
        .bind(user_id)
        .bind(vault_id)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to take the Vault along"))?
        .rows_affected()
        > 0;
    if is_on {
        tell_devices(transaction, user_id, client_id).await?;
    }
    Ok(())
}

/// They ask what is true now, so this does not say it.
async fn tell_devices(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
    client_id: Option<&str>,
) -> Result<(), AppError> {
    insert_user_sync_event(
        transaction,
        SyncEventType::TravelModeUpdated,
        user_id,
        SyncEntityType::User,
        user_id,
        1,
        client_id,
        None,
    )
    .await
}

async fn begin(pool: &PgPool) -> Result<Transaction<'_, Postgres>, AppError> {
    begin_sync_event_transaction(pool)
        .await
        .map_err(|error| database_error(error, "Failed to change Travel mode"))
}

async fn commit(transaction: Transaction<'_, Postgres>) -> Result<(), AppError> {
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to change Travel mode"))
}

#[cfg(test)]
#[path = "travel_mode_tests.rs"]
mod tests;
