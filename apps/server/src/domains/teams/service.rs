use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{query, query_as, PgPool};
use time::OffsetDateTime;

use crate::{
    config::format_timestamp,
    db::enums::TeamRole,
    db::events::{begin_sync_event_transaction, generate_resource_id, insert_audit_event},
    db::models::*,
    domains::{
        stored_objects::{self, Picture},
        vaults::VAULT_NAME_MAX_CHARS,
    },
    error::AppError,
    integrations::storage,
    shared::transaction::database_error,
};

use super::requested_vaults::RequestedVault;
use super::shape::{team_details_shape, team_summary_shape};

#[cfg(test)]
use super::invitations::validate_token;
#[cfg(test)]
use crate::shared::generate_secure_token;

#[allow(dead_code)]
#[derive(Clone, Debug, sqlx::FromRow)]
pub(super) struct DbTeamMembershipActorRow {
    pub(super) id: String,
    pub(super) email: String,
    pub(super) team_id: Option<String>,
    pub(super) role: TeamRole,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct TeamIdInput {
    pub team_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct UpdateTeamInput {
    pub team_id: String,
    pub name: Option<String>,
}

team_summary_shape!(service_struct {
    #[derive(Debug, Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct TeamSummaryResponse
}, count = i64);

team_details_shape!(service_struct {
    #[derive(Debug, Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct TeamDetailsResponse
}, count = i64);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamVaultResponse {
    pub id: String,
    pub name: String,
    pub encrypted_vault_key: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamMemberResponse {
    pub user_id: String,
    pub name: String,
    pub email: String,
    pub role: TeamRole,
    pub joined_at: String,
    pub public_key: String,
    pub waiting_vaults: Vec<RequestedVault>,
    pub can_be_locked: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuccessResponse {
    pub success: bool,
}

pub(crate) async fn list_teams(
    pool: &PgPool,
    object_storage: &dyn storage::ObjectStorage,
    user_id: &str,
) -> Result<TeamSummaryResponse, AppError> {
    let team = query_as::<_, DbTeamSummaryRow>(
		"SELECT t.id, t.name, t.type::text AS team_type, t.owner_id, u.role::text AS role, (SELECT COUNT(*)::bigint FROM \"user\" member WHERE member.team_id = t.id) AS member_count, t.image_key, t.created_at FROM \"user\" u INNER JOIN team t ON u.team_id = t.id WHERE u.id = $1 LIMIT 1",
	)
	.bind(user_id)
	.fetch_optional(pool)
	.await
	.map_err(|error| database_error(error, "Failed to load team"))?
	.ok_or_else(|| AppError::not_found("User has no team"))?;

    Ok(TeamSummaryResponse {
        id: team.id,
        name: team.name,
        team_type: team.team_type,
        owner_id: team.owner_id,
        role: team.role,
        member_count: team.member_count,
        image_url: team
            .image_key
            .as_deref()
            .and_then(|key| object_storage.public_url(key)),
        created_at: format_timestamp(team.created_at),
    })
}

pub(crate) async fn get_team(
    pool: &PgPool,
    object_storage: &dyn storage::ObjectStorage,
    user_id: &str,
    input: TeamIdInput,
) -> Result<TeamDetailsResponse, AppError> {
    let current_user = load_team_membership_actor(pool, user_id).await?;
    if current_user
        .as_ref()
        .and_then(|user| user.team_id.as_deref())
        != Some(input.team_id.as_str())
    {
        return Err(AppError::forbidden("You are not a member of this team"));
    }

    let team = query_as::<_, DbTeamDetailsRow>(
		"SELECT t.id, t.name, t.type::text AS team_type, t.owner_id, owner.name AS owner_name, u.role::text AS user_role, (SELECT COUNT(*)::bigint FROM \"user\" member WHERE member.team_id = t.id) AS member_count, t.image_key, t.created_at, t.updated_at, (SELECT COUNT(*)::int FROM vault_access_waiting waiting JOIN vault v ON v.id = waiting.vault_id WHERE waiting.user_id = u.id AND v.team_id = t.id) AS waiting_vault_count, (SELECT inviter.name FROM team_invitation ti JOIN \"user\" inviter ON inviter.id = ti.invited_by_id AND inviter.team_id = t.id WHERE ti.team_id = t.id AND ti.email = u.email AND ti.status = 'accepted' ORDER BY ti.accepted_at DESC LIMIT 1) AS invited_by FROM team t INNER JOIN \"user\" owner ON t.owner_id = owner.id INNER JOIN \"user\" u ON u.id = $1 WHERE t.id = $2 LIMIT 1",
	)
	.bind(user_id)
	.bind(&input.team_id)
	.fetch_optional(pool)
	.await
	.map_err(|error| database_error(error, "Failed to load team"))?
	.ok_or_else(|| AppError::not_found("Team not found"))?;

    Ok(TeamDetailsResponse {
        id: team.id,
        name: team.name,
        team_type: team.team_type,
        owner_id: team.owner_id,
        owner_name: team.owner_name,
        user_role: team.user_role,
        member_count: team.member_count,
        image_url: team
            .image_key
            .as_deref()
            .and_then(|key| object_storage.public_url(key)),
        created_at: format_timestamp(team.created_at),
        updated_at: format_timestamp(team.updated_at),
        waiting_vault_count: team.waiting_vault_count.unsigned_abs(),
        invited_by: team.invited_by,
    })
}

pub(crate) async fn get_team_vaults(
    pool: &PgPool,
    user_id: &str,
    input: TeamIdInput,
) -> Result<Vec<TeamVaultResponse>, AppError> {
    let actor = load_team_membership_actor(pool, user_id).await?;
    if actor
        .as_ref()
        .and_then(|value| value.team_id.as_ref())
        .map(|team_id| team_id != &input.team_id)
        .unwrap_or(true)
    {
        return Err(AppError::forbidden("You are not a member of this team"));
    }

    let actor = actor.ok_or_else(|| AppError::forbidden("You are not a member of this team"))?;
    ensure_team_admin(actor.role)?;

    let team_vaults = query_as::<_, DbTeamVaultRow>(
        "SELECT id, name FROM vault WHERE team_id = $1 AND stays_with($2, id) ORDER BY created_at ASC",
    )
    .bind(&input.team_id)
    .bind(user_id)
    .fetch_all(pool)
    .await
    .map_err(|error| database_error(error, "Failed to load team vaults"))?;
    if team_vaults.is_empty() {
        return Ok(Vec::new());
    }

    let team_vault_ids: Vec<String> = team_vaults.iter().map(|vault| vault.id.clone()).collect();
    let user_vault_keys = query_as::<_, DbUserVaultKeyRow>(
		"SELECT vault_id, encrypted_vault_key FROM vault_key WHERE user_id = $1 AND vault_id = ANY($2)",
	)
	.bind(user_id)
	.bind(&team_vault_ids)
	.fetch_all(pool)
	.await
	.map_err(|error| database_error(error, "Failed to load user vault keys"))?;

    let key_map: HashMap<String, String> = user_vault_keys
        .into_iter()
        .map(|record| (record.vault_id, record.encrypted_vault_key))
        .collect();

    Ok(team_vaults
        .into_iter()
        .map(|vault| TeamVaultResponse {
            encrypted_vault_key: key_map.get(&vault.id).cloned(),
            id: vault.id,
            name: vault.name,
        })
        .collect())
}

pub(crate) async fn update_team(
    pool: &PgPool,
    user_id: &str,
    input: UpdateTeamInput,
) -> Result<SuccessResponse, AppError> {
    assert_manages_team(pool, user_id, &input.team_id).await?;
    let fits = |name: &str| !name.trim().is_empty() && name.chars().count() <= VAULT_NAME_MAX_CHARS;
    if !input.name.as_deref().is_none_or(fits) {
        return Err(AppError::bad_request("Invalid team name"));
    }
    query("UPDATE team SET name = COALESCE($1, name), updated_at = $2 WHERE id = $3")
        .bind(input.name)
        .bind(OffsetDateTime::now_utc())
        .bind(&input.team_id)
        .execute(pool)
        .await
        .map_err(|error| database_error(error, "Failed to update team"))?;
    Ok(SuccessResponse { success: true })
}

/// The storage service gets the picture before anything is locked, because it may be slow.
pub(crate) async fn set_team_image(
    pool: &PgPool,
    object_storage: &dyn storage::ObjectStorage,
    user_id: &str,
    team_id: &str,
    picture: Picture,
) -> Result<SuccessResponse, AppError> {
    assert_manages_team(pool, user_id, team_id).await?;
    let folder = format!("teams/{team_id}");
    let key = stored_objects::upload(pool, object_storage, &folder, picture).await?;
    change_team_image(pool, user_id, team_id, Some(&key)).await
}

pub(crate) async fn remove_team_image(
    pool: &PgPool,
    user_id: &str,
    team_id: &str,
) -> Result<SuccessResponse, AppError> {
    change_team_image(pool, user_id, team_id, None).await
}

async fn change_team_image(
    pool: &PgPool,
    user_id: &str,
    team_id: &str,
    image_key: Option<&str>,
) -> Result<SuccessResponse, AppError> {
    let mut transaction = begin_sync_event_transaction(pool)
        .await
        .map_err(|error| database_error(error, "Failed to start team image change"))?;
    assert_manages_team(&mut *transaction, user_id, team_id).await?;
    if let Some(key) = image_key {
        stored_objects::keep(&mut transaction, key).await?;
    }
    query("UPDATE team SET image_key = $1, updated_at = $2 WHERE id = $3")
        .bind(image_key)
        .bind(OffsetDateTime::now_utc())
        .bind(team_id)
        .execute(&mut *transaction)
        .await
        .map_err(|error| database_error(error, "Failed to change team image"))?;
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to commit team image change"))?;
    Ok(SuccessResponse { success: true })
}

pub(super) async fn assert_manages_team<'e>(
    executor: impl sqlx::Executor<'e, Database = sqlx::Postgres>,
    user_id: &str,
    team_id: &str,
) -> Result<(), AppError> {
    let actor = load_team_membership_actor(executor, user_id)
        .await?
        .filter(|actor| actor.team_id.as_deref() == Some(team_id))
        .ok_or_else(|| AppError::forbidden("You are not a member of this team"))?;
    ensure_team_admin(actor.role)
}

pub(crate) mod member_handlers {
    use super::*;

    pub(crate) async fn list_team_members(
        pool: &PgPool,
        user_id: &str,
        input: TeamIdInput,
    ) -> Result<Vec<TeamMemberResponse>, AppError> {
        let current_user = load_team_membership_actor(pool, user_id).await?;
        if current_user
            .as_ref()
            .and_then(|user| user.team_id.as_deref())
            != Some(input.team_id.as_str())
        {
            return Err(AppError::forbidden("You are not a member of this team"));
        }

        let members = query_as::<_, DbTeamMemberRow>(
			"SELECT u.id AS user_id, u.name, u.email, u.role::text AS role, u.team_joined_at AS joined_at, u.public_key, (SELECT coalesce(jsonb_agg(jsonb_build_object('vaultId', v.id, 'name', v.name, 'role', waiting.role) ORDER BY v.name, v.id), '[]') FROM vault_access_waiting waiting JOIN vault v ON v.id = waiting.vault_id JOIN vault_key own ON own.vault_id = v.id AND own.user_id = $2 AND own.role IN ('owner', 'admin') WHERE waiting.user_id = u.id AND v.team_id = $1 AND stays_with($2, v.id)) AS waiting_vaults, (u.made_by_team_id IS NOT DISTINCT FROM u.team_id AND u.role <> 'owner') AS can_be_locked FROM \"user\" u WHERE u.team_id = $1 ORDER BY u.team_joined_at ASC, u.id ASC",
		)
		.bind(&input.team_id)
		.bind(user_id)
		.fetch_all(pool)
		.await
		.map_err(|error| database_error(error, "Failed to load team members"))?;

        Ok(members
            .into_iter()
            .map(|member| TeamMemberResponse {
                user_id: member.user_id,
                name: member.name,
                email: member.email,
                role: member.role,
                joined_at: format_timestamp(member.joined_at),
                public_key: member.public_key,
                waiting_vaults: member.waiting_vaults.0,
                can_be_locked: member.can_be_locked,
            })
            .collect())
    }

    pub(crate) struct UpdateTeamMemberRoleInput {
        pub team_id: String,
        pub user_id: String,
        pub role: TeamRole,
    }

    /// Makes a Member an admin or an admin a Member. The owner stays the only one.
    pub(crate) async fn update_team_member_role(
        pool: &PgPool,
        actor_id: &str,
        input: UpdateTeamMemberRoleInput,
    ) -> Result<SuccessResponse, AppError> {
        let UpdateTeamMemberRoleInput {
            team_id,
            user_id,
            role,
        } = input;
        if role == TeamRole::Owner {
            return Err(AppError::bad_request("Invalid member role"));
        }
        let mut transaction = begin_sync_event_transaction(pool)
            .await
            .map_err(|error| database_error(error, "Failed to start Team role change"))?;
        assert_manages_team(&mut *transaction, actor_id, &team_id).await?;
        if user_id == actor_id {
            return Err(AppError::bad_request("Cannot change your own role"));
        }
        let member = load_team_membership_actor(&mut *transaction, &user_id)
            .await?
            .filter(|member| member.team_id.as_deref() == Some(&team_id))
            .ok_or_else(|| AppError::not_found("Member not found"))?;
        if member.role == TeamRole::Owner {
            return Err(AppError::forbidden("The team owner cannot be changed"));
        }
        if member.role == role {
            return Ok(SuccessResponse { success: true });
        }
        query("UPDATE \"user\" SET role = $1::team_role WHERE id = $2")
            .bind(role)
            .bind(&user_id)
            .execute(&mut *transaction)
            .await
            .map_err(|error| database_error(error, "Failed to change a Team role"))?;
        if !role.can_manage() {
            withdraw_invitations(&mut transaction, &team_id, &user_id).await?;
        }
        insert_audit_event(
            &mut *transaction,
            &generate_resource_id("audit"),
            actor_id,
            "team_member_role_changed",
            "user",
            &user_id,
            Some(json!({ "teamId": team_id, "role": role })),
        )
        .await?;
        transaction
            .commit()
            .await
            .map_err(|error| database_error(error, "Failed to commit Team role change"))?;
        Ok(SuccessResponse { success: true })
    }
}

/// Nobody joins through somebody who may no longer invite.
pub(super) async fn withdraw_invitations(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    team_id: &str,
    inviter_id: &str,
) -> Result<(), AppError> {
    query("DELETE FROM team_invitation WHERE team_id = $1 AND invited_by_id = $2 AND status = 'pending'")
        .bind(team_id)
        .bind(inviter_id)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to withdraw Invitations"))?;
    Ok(())
}

pub(super) async fn create_personal_team_for_user(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: &str,
    user_name: &str,
) -> Result<String, AppError> {
    let team_id = generate_resource_id("team");
    let team_name = format!("{user_name}'s Team");
    query("INSERT INTO team (id, name, owner_id, type) VALUES ($1, $2, $3, 'personal')")
        .bind(&team_id)
        .bind(&team_name)
        .bind(user_id)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to create personal team"))?;
    query("UPDATE \"user\" SET team_id = $1, role = 'owner' WHERE id = $2")
        .bind(&team_id)
        .bind(user_id)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to reassign team owner"))?;

    Ok(team_id)
}

pub(super) fn ensure_team_admin(role: TeamRole) -> Result<(), AppError> {
    if role.can_manage() {
        Ok(())
    } else {
        Err(AppError::forbidden("Insufficient permissions"))
    }
}

pub(super) async fn load_team_membership_actor<'e>(
    executor: impl sqlx::Executor<'e, Database = sqlx::Postgres>,
    user_id: &str,
) -> Result<Option<DbTeamMembershipActorRow>, AppError> {
    query_as::<_, DbTeamMembershipActorRow>(
        "SELECT id, email, team_id, role::text AS role FROM \"user\" WHERE id = $1 LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(executor)
    .await
    .map_err(|error| database_error(error, "Failed to load team membership"))
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod tests;
