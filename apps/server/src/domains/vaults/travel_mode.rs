//! Travel mode names the Vaults that a User takes along. While it is on, the Server leaves all others out
//! of everything it sends them, also out of a new sign-in. The SQL function `stays_with` decides that.
//!
//! Work on another Vault still arrives, because a device may have accepted it before. A recovery still
//! gets the wrapped key of every Vault, without a name: the new master password has to open them all.
use sqlx::{query, query_scalar, PgPool, Postgres, Transaction};

use crate::{
    db::enums::{SyncEntityType, SyncEventType},
    db::events::{begin_sync_event_transaction, insert_user_sync_event},
    domains::sessions::control::require_current_verifier,
    error::AppError,
    shared::transaction::database_error,
};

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
