//! Vaults that an Invitation asks for. The Server has no keys for them, so they wait after somebody
//! joined until one of their managers gives access.
use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use sqlx::{query, PgPool, Postgres, Transaction};
use utoipa::ToSchema;

use super::{
    invitations::begin_invitation_change,
    service::{assert_manages_team, SuccessResponse},
};
use crate::{
    db::enums::VaultRole, domains::vaults::validate_vault_member_role, error::AppError,
    shared::transaction::database_error,
};

const MAX_REQUESTED_VAULTS: usize = 500;

/// A Vault that waits for somebody, as its managers see it.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RequestedVault {
    pub vault_id: String,
    pub name: String,
    pub role: VaultRole,
}

pub struct SetInvitationVaultsInput {
    pub team_id: String,
    pub invitation_id: String,
    pub vaults: Vec<(String, VaultRole)>,
}

/// Replaces what an open Invitation asks for. Vaults that the User does not manage stay as they are,
/// because the User cannot see that they are asked for.
pub(crate) async fn set_invitation_vaults(
    pool: &PgPool,
    user_id: &str,
    input: SetInvitationVaultsInput,
) -> Result<SuccessResponse, AppError> {
    let mut transaction = begin_invitation_change(pool).await?;
    assert_manages_team(&mut *transaction, user_id, &input.team_id).await?;
    let open = query("SELECT 1 FROM team_invitation WHERE id = $1 AND team_id = $2 AND status IN ('pending', 'expired')")
        .bind(&input.invitation_id)
        .bind(&input.team_id)
        .fetch_optional(&mut *transaction)
        .await
        .map_err(|error| database_error(error, "Failed to load invitation"))?;
    if open.is_none() {
        return Err(AppError::not_found("Invitation not found"));
    }
    query("DELETE FROM team_invitation_vault WHERE invitation_id = $1 AND vault_id IN (SELECT vault_id FROM vault_key WHERE user_id = $2 AND role IN ('owner', 'admin'))")
        .bind(&input.invitation_id)
        .bind(user_id)
        .execute(&mut *transaction)
        .await
        .map_err(|error| database_error(error, "Failed to change the vaults of an invitation"))?;
    request_vaults(
        &mut transaction,
        &input.team_id,
        &input.invitation_id,
        user_id,
        &input.vaults,
    )
    .await?;
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to change the vaults of an invitation"))?;
    Ok(SuccessResponse { success: true })
}

/// Adds Vaults to an Invitation. All of them have to be shared Vaults of the Team that the User
/// manages; the answer does not say which one is not.
pub(super) async fn request_vaults(
    transaction: &mut Transaction<'_, Postgres>,
    team_id: &str,
    invitation_id: &str,
    user_id: &str,
    vaults: &[(String, VaultRole)],
) -> Result<(), AppError> {
    if vaults.is_empty() {
        return Ok(());
    }
    let ids: Vec<&str> = vaults.iter().map(|(id, _)| id.as_str()).collect();
    if ids.len() > MAX_REQUESTED_VAULTS || ids.iter().collect::<HashSet<_>>().len() != ids.len() {
        return Err(AppError::bad_request("Too many or duplicate vaults"));
    }
    let roles = vaults
        .iter()
        .map(|(_, role)| validate_vault_member_role(*role).map(|role| role.as_str()))
        .collect::<Result<Vec<_>, _>>()?;
    let requested = query(
        "INSERT INTO team_invitation_vault (invitation_id, vault_id, role, requested_by_id) SELECT $1, v.id, wish.role::vault_role, $2 FROM unnest($3::text[], $4::text[]) AS wish (vault_id, role) JOIN vault v ON v.id = wish.vault_id AND v.team_id = $5 AND v.type = 'team' JOIN vault_key own ON own.vault_id = v.id AND own.user_id = $2 AND own.role IN ('owner', 'admin')",
    )
    .bind(invitation_id)
    .bind(user_id)
    .bind(&ids)
    .bind(&roles)
    .bind(team_id)
    .execute(&mut **transaction)
    .await
    .map_err(|error| database_error(error, "Failed to store the vaults of an invitation"))?
    .rows_affected();
    if requested == vaults.len() as u64 {
        Ok(())
    } else {
        Err(AppError::forbidden(
            "You do not have permission to grant access for one or more vaults",
        ))
    }
}

/// The User has joined. What was asked for waits now, except where whoever asked no longer manages the
/// Vault or the User is in it already.
pub(super) async fn keep_requested_vaults_waiting(
    transaction: &mut Transaction<'_, Postgres>,
    team_id: &str,
    invitation_id: &str,
    user_id: &str,
) -> Result<(), AppError> {
    query(
        "WITH requested AS (DELETE FROM team_invitation_vault WHERE invitation_id = $1 RETURNING vault_id, role, requested_by_id) INSERT INTO vault_access_waiting (vault_id, user_id, role) SELECT v.id, $2, requested.role FROM requested JOIN vault v ON v.id = requested.vault_id AND v.team_id = $3 AND v.type = 'team' JOIN vault_key manager ON manager.vault_id = v.id AND manager.user_id = requested.requested_by_id AND manager.role IN ('owner', 'admin') WHERE NOT EXISTS (SELECT 1 FROM vault_key own WHERE own.vault_id = v.id AND own.user_id = $2) ON CONFLICT (vault_id, user_id) DO UPDATE SET role = EXCLUDED.role",
    )
    .bind(invitation_id)
    .bind(user_id)
    .bind(team_id)
    .execute(&mut **transaction)
    .await
    .map_err(|error| database_error(error, "Failed to keep requested vaults"))?;
    Ok(())
}

#[cfg(test)]
#[path = "giving_access_tests.rs"]
mod tests;
