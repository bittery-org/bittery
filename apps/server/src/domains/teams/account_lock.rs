//! Locking the Account of somebody who is removed from the Team that invited them. It gets no Session
//! any more, and nothing of it is deleted.
use serde::Serialize;
use serde_json::json;
use sqlx::{query, query_as, query_scalar, PgPool, Postgres, Transaction};
use time::OffsetDateTime;

use super::service::assert_manages_team;
use utoipa::ToSchema;

use crate::{
    db::events::insert_audit_event, error::AppError, shared::format_timestamp,
    shared::transaction::database_error,
};

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LockedAccountResponse {
    pub user_id: String,
    pub name: String,
    pub email: String,
    pub locked_by: String,
    pub locked_at: String,
}

/// Part of removing somebody, which has checked already who may do that and that it is not the owner.
pub(super) async fn lock(
    transaction: &mut Transaction<'_, Postgres>,
    team_id: &str,
    actor_id: &str,
    user_id: &str,
) -> Result<(), AppError> {
    if actor_id == user_id {
        return Err(AppError::bad_request("Nobody can lock their own account"));
    }
    // A sign-in holds this row until its Session is stored. So it is either ended with the others, or
    // it finds the lock.
    let is_from_this_team: bool = query_scalar(
        "SELECT made_by_team_id IS NOT DISTINCT FROM $2 FROM \"user\" WHERE id = $1 FOR UPDATE",
    )
    .bind(user_id)
    .bind(team_id)
    .fetch_one(&mut **transaction)
    .await
    .map_err(|error| database_error(error, "Failed to load the Account"))?;
    if !is_from_this_team {
        return Err(AppError::forbidden(
            "This account was not made with an invitation of this team",
        ));
    }
    query(
        "INSERT INTO account_lock (user_id, team_id, locked_by_name) SELECT $1, $2, name FROM \"user\" WHERE id = $3",
    )
    .bind(user_id)
    .bind(team_id)
    .bind(actor_id)
    .execute(&mut **transaction)
    .await
    .map_err(|error| database_error(error, "Failed to lock the Account"))?;
    query("UPDATE share_link SET status = 'revoked', ended_at = now(), encrypted_item_data = NULL, encryption_iv = NULL WHERE created_by_id = $1 AND status = 'active'")
        .bind(user_id)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to end share links"))?;
    record(
        transaction,
        team_id,
        actor_id,
        user_id,
        "team_account_locked",
    )
    .await
}

pub(crate) async fn list(
    pool: &PgPool,
    actor_id: &str,
    team_id: &str,
) -> Result<Vec<LockedAccountResponse>, AppError> {
    assert_manages_team(pool, actor_id, team_id).await?;
    let locked: Vec<(String, String, String, String, OffsetDateTime)> = query_as(
        "SELECT u.id, u.name, u.email, l.locked_by_name, l.locked_at FROM account_lock l JOIN \"user\" u ON u.id = l.user_id WHERE l.team_id = $1 ORDER BY l.locked_at DESC, u.id",
    )
    .bind(team_id)
    .fetch_all(pool)
    .await
    .map_err(|error| database_error(error, "Failed to load locked Accounts"))?;
    let locked = locked.into_iter();
    Ok(locked
        .map(
            |(user_id, name, email, locked_by, locked_at)| LockedAccountResponse {
                user_id,
                name,
                email,
                locked_by,
                locked_at: format_timestamp(locked_at),
            },
        )
        .collect())
}

pub(crate) async fn unlock(
    pool: &PgPool,
    actor_id: &str,
    team_id: &str,
    user_id: &str,
) -> Result<(), AppError> {
    let mut transaction = pool
        .begin()
        .await
        .map_err(|error| database_error(error, "Failed to start unlocking"))?;
    assert_manages_team(&mut *transaction, actor_id, team_id).await?;
    let unlocked = query("DELETE FROM account_lock WHERE user_id = $1 AND team_id = $2")
        .bind(user_id)
        .bind(team_id)
        .execute(&mut *transaction)
        .await
        .map_err(|error| database_error(error, "Failed to unlock the Account"))?
        .rows_affected();
    if unlocked == 0 {
        return Err(AppError::not_found("This account is not locked"));
    }
    record(
        &mut transaction,
        team_id,
        actor_id,
        user_id,
        "team_account_unlocked",
    )
    .await?;
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to unlock the Account"))
}

/// The person is in the Team no more, so the log keeps the name.
async fn record(
    transaction: &mut Transaction<'_, Postgres>,
    team_id: &str,
    actor_id: &str,
    user_id: &str,
    action: &str,
) -> Result<(), AppError> {
    let name: String = query_scalar("SELECT name FROM \"user\" WHERE id = $1")
        .bind(user_id)
        .fetch_one(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to load the Account"))?;
    insert_audit_event(
        &mut **transaction,
        actor_id,
        action,
        "user",
        user_id,
        Some(json!({ "teamId": team_id, "name": name })),
    )
    .await
}
