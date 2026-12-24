//! A Member stops belonging to a Team, by leaving or by being removed.
use serde_json::json;
use sqlx::{query, query_as, query_scalar, PgPool, Postgres, Transaction};
use uuid::Uuid;

use super::account_lock;
use super::service::{
    create_personal_team_for_user, ensure_team_admin, load_team_membership_actor,
    withdraw_invitations,
};
use crate::{
    db::{
        enums::{SyncEntityType, SyncEventType, TeamRole, TeamType},
        events::{
            begin_sync_event_transaction, generate_resource_id, insert_audit_event,
            insert_sync_event,
        },
    },
    domains::{
        sessions::control::{self, sign_out_devices, SignedOutBecause},
        vaults::departure::end_vault_access,
    },
    error::AppError,
    shared::transaction::database_error,
};

pub(crate) struct RemoveTeamMemberInput {
    pub team_id: String,
    pub user_id: String,
    pub client_id: Option<String>,
    /// The person can no longer sign in at all. Nothing is deleted.
    pub locks_account: bool,
}

/// Ends a Team membership in one transaction and returns the Vaults that are now due for a new key.
/// Removing yourself is leaving.
pub(crate) async fn remove_team_member(
    pool: &PgPool,
    actor_id: &str,
    input: RemoveTeamMemberInput,
) -> Result<Vec<String>, AppError> {
    let RemoveTeamMemberInput {
        team_id,
        user_id,
        client_id,
        locks_account,
    } = input;
    let leaving = actor_id == user_id;
    let mut transaction = begin_sync_event_transaction(pool)
        .await
        .map_err(|error| database_error(error, "Failed to start Team departure"))?;

    let actor = load_team_membership_actor(&mut *transaction, actor_id)
        .await?
        .filter(|actor| actor.team_id.as_deref() == Some(&team_id))
        .ok_or_else(|| AppError::forbidden("You are not a member of this team"))?;
    let (name, role, team_type): (String, TeamRole, TeamType) = query_as(
        "SELECT u.name, u.role, t.type FROM \"user\" u JOIN team t ON t.id = u.team_id WHERE u.id = $1 AND t.id = $2",
    )
    .bind(&user_id)
    .bind(&team_id)
    .fetch_optional(&mut *transaction)
    .await
    .map_err(|error| database_error(error, "Failed to load Team member"))?
    .ok_or_else(|| AppError::not_found("Member not found"))?;
    if team_type == TeamType::Personal {
        return Err(AppError::bad_request("A personal team cannot be left"));
    }
    if !leaving {
        ensure_team_admin(actor.role)?;
    }
    if role == TeamRole::Owner {
        return Err(AppError::forbidden(
            "The team owner cannot leave or be removed",
        ));
    }

    if locks_account {
        // First, so that a sign-in at this moment is over before its Session ends below.
        account_lock::lock(&mut transaction, &team_id, actor_id, &user_id).await?;
    }

    let shared: Vec<String> = query_scalar(
        "SELECT v.id FROM vault v JOIN vault_key vk ON vk.vault_id = v.id WHERE v.team_id = $1 AND vk.user_id = $2 AND EXISTS(SELECT 1 FROM vault_key other WHERE other.vault_id = v.id AND other.user_id <> $2) ORDER BY v.id",
    )
    .bind(&team_id)
    .bind(&user_id)
    .fetch_all(&mut *transaction)
    .await
    .map_err(|error| database_error(error, "Failed to load shared Vaults"))?;
    end_vault_access(
        &mut transaction,
        actor_id,
        &user_id,
        &shared,
        client_id.as_deref(),
    )
    .await?;
    take_own_vaults_along(&mut transaction, &team_id, &user_id, client_id.as_deref()).await?;
    withdraw_invitations(&mut transaction, &team_id, &user_id).await?;
    query("DELETE FROM vault_access_waiting WHERE user_id = $1")
        .bind(&user_id)
        .execute(&mut *transaction)
        .await
        .map_err(|error| database_error(error, "Failed to settle waiting Vaults"))?;
    end_sessions(&mut transaction, &user_id, leaving).await?;
    create_personal_team_for_user(&mut transaction, &user_id, &name).await?;
    insert_audit_event(
        &mut *transaction,
        &generate_resource_id("audit"),
        actor_id,
        "team_member_removed",
        "user",
        &user_id,
        Some(json!({
            "teamId": team_id,
            "reason": if leaving { "voluntary_leave" } else { "administrative_removal" },
            "sharedVaults": shared.len(),
        })),
    )
    .await?;
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to commit Team departure"))?;

    Ok(shared)
}

/// A personal Team ends when its owner joins another one. Their Vaults stay theirs.
pub(super) async fn end_personal_team(
    transaction: &mut Transaction<'_, Postgres>,
    team_id: &str,
    user_id: &str,
) -> Result<(), AppError> {
    take_own_vaults_along(transaction, team_id, user_id, None).await?;
    query("UPDATE \"user\" SET team_id = NULL WHERE id = $1")
        .bind(user_id)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to leave the personal Team"))?;
    query("DELETE FROM team WHERE id = $1 AND type = 'personal'")
        .bind(team_id)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to end the personal Team"))?;
    Ok(())
}

/// A Vault that nobody else can open leaves the Team together with its owner.
async fn take_own_vaults_along(
    transaction: &mut Transaction<'_, Postgres>,
    team_id: &str,
    user_id: &str,
    client_id: Option<&str>,
) -> Result<(), AppError> {
    let taken: Vec<String> = query_scalar(
        "UPDATE vault SET type = 'personal', team_id = NULL, updated_at = now() WHERE team_id = $1 AND id IN (SELECT vault_id FROM vault_key WHERE user_id = $2) RETURNING id",
    )
    .bind(team_id)
    .bind(user_id)
    .fetch_all(&mut **transaction)
    .await
    .map_err(|error| database_error(error, "Failed to detach Vaults from the Team"))?;
    for vault_id in taken {
        insert_sync_event(
            transaction,
            SyncEventType::VaultUpdated,
            &vault_id,
            SyncEntityType::Vault,
            &vault_id,
            user_id,
            1,
            client_id,
            None,
        )
        .await?;
    }
    Ok(())
}

/// Whoever leaves keeps what their devices have until they sign in again. Whoever is removed does not.
async fn end_sessions(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
    leaving: bool,
) -> Result<(), AppError> {
    let (session_ids, reason) = if leaving {
        let ended = control::end_sessions(transaction, user_id, None).await?;
        (ended, "team_left")
    } else {
        let reason = SignedOutBecause::RemovedFromTeam;
        let ended = sign_out_devices(&mut **transaction, user_id, None, reason).await?;
        (ended, "team_member_removed")
    };
    for session_id in session_ids {
        insert_audit_event(
            &mut **transaction,
            &format!("audit_{}", Uuid::new_v4()),
            user_id,
            "session_revoked",
            "session",
            &session_id,
            Some(json!({ "reason": reason })),
        )
        .await?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "departure_tests.rs"]
mod tests;
