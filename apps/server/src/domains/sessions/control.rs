use sqlx::{query, query_scalar, Postgres, Transaction};

use super::service::SessionSnapshot;
use crate::{error::AppError, shared::transaction::database_error};

/// Why a device has to give up what it has of this User. After every other end of a Session it keeps its
/// data and asks for the master password.
#[derive(Clone, Copy, Debug, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub(crate) enum SignedOutBecause {
    /// The User signed this device out on another one.
    SignedOut,
    RemovedFromTeam,
    AccountDeleted,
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

/// Lets nobody change the credentials, lock the Account or remove the User from a Team until the caller
/// has committed.
pub(crate) async fn hold_user(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
) -> Result<(), AppError> {
    query("SELECT 1 FROM \"user\" WHERE id = $1 FOR SHARE")
        .bind(user_id)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to load the Account"))?;
    Ok(())
}

/// The caller holds the row of the User.
pub(crate) async fn require_unlocked_account(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
) -> Result<(), AppError> {
    let is_locked: bool =
        query_scalar("SELECT EXISTS(SELECT 1 FROM account_lock WHERE user_id = $1)")
            .bind(user_id)
            .fetch_one(&mut **transaction)
            .await
            .map_err(|error| database_error(error, "Failed to check the Account"))?;
    if is_locked {
        Err(AppError::account_locked())
    } else {
        Ok(())
    }
}

/// Ends the User's Sessions, all but the `kept` one, together with the change that ends them. The
/// caller has replaced the credentials already, so no sign-in with the old ones comes in behind this.
pub(crate) async fn end_sessions(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
    kept: Option<&str>,
) -> Result<(), AppError> {
    query("DELETE FROM session WHERE user_id = $1 AND id IS DISTINCT FROM $2")
        .bind(user_id)
        .bind(kept)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Session store is unavailable"))?;
    Ok(())
}

/// Ends Sessions of devices that must not keep anything, and remembers why until they would have expired.
/// Without a `device` that are all of the User. A renewal at the same moment changes nothing: the token
/// that it replaced hears the reason as well.
pub(crate) async fn sign_out_devices<'e>(
    executor: impl sqlx::Executor<'e, Database = Postgres>,
    user_id: &str,
    device: Option<&SessionSnapshot>,
    reason: SignedOutBecause,
) -> Result<Vec<String>, AppError> {
    query_scalar(
        "WITH ended AS (
            DELETE FROM session
            WHERE user_id = $1
              AND ($2::text IS NULL OR id = $2 OR replaced_id = $2 OR (client_id = $3 AND platform = $4))
            RETURNING id, replaced_id, expires_at
         ), remembered AS (
            INSERT INTO ended_session (token_id, reason, expires_at)
            SELECT token.id, $5, ended.expires_at
            FROM ended CROSS JOIN LATERAL (VALUES (ended.id), (ended.replaced_id)) AS token (id)
            WHERE token.id IS NOT NULL
            ON CONFLICT DO NOTHING
         )
         SELECT id FROM ended",
    )
    .bind(user_id)
    .bind(device.map(|device| device.id.as_str()))
    .bind(device.and_then(|device| device.client_id.as_deref()))
    .bind(device.map(|device| device.platform.as_str()))
    .bind(reason)
    .fetch_all(executor)
    .await
    .map_err(|error| database_error(error, "Session store is unavailable"))
}
