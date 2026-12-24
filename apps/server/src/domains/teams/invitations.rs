use bittery_crypto_core::normalize_email;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{query, query_as, query_scalar, PgConnection, PgPool, Postgres, Transaction};
use time::OffsetDateTime;

use crate::{
    config::format_timestamp,
    db::enums::{InvitationStatus, TeamRole, TeamType, VaultRole},
    db::events::{
        begin_sync_event_transaction, generate_resource_id, hash_token, insert_audit_event,
    },
    db::models::*,
    error::AppError,
    shared::{generate_secure_token, transaction::database_error},
};

use super::{
    departure::end_personal_team,
    requested_vaults::{keep_requested_vaults_waiting, request_vaults, RequestedVault},
    service::{ensure_team_admin, load_team_membership_actor, SuccessResponse, TeamIdInput},
};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct TokenInput {
    pub token: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct InvitationIdInput {
    pub invitation_id: String,
}

/// An Invitation of a Team that the User manages.
pub struct ManagedInvitationInput {
    pub team_id: String,
    pub invitation_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct SendInvitationInput {
    pub team_id: String,
    pub email: String,
    #[serde(default = "default_invitation_role")]
    pub role: TeamRole,
    #[serde(default)]
    pub requested_vaults: Vec<(String, VaultRole)>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamInvitationDetailsResponse {
    pub id: String,
    pub email: String,
    pub team_id: String,
    pub team_name: String,
    pub role: TeamRole,
    pub status: InvitationStatus,
    pub invited_by_name: String,
    pub expires_at: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingTeamInvitationResponse {
    pub id: String,
    pub team_id: String,
    pub team_name: String,
    pub role: TeamRole,
    pub invited_by: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SendInvitationResponse {
    pub invitation_id: String,
    pub token: String,
}

/// Resending rotates the invite token, so the caller receives a brand new raw
/// token exactly like `SendInvitationResponse` does. Only the digest is stored,
/// which means the previous link stops working the moment this returns.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResendInvitationResponse {
    pub invitation_id: String,
    pub token: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptInvitationResponse {
    pub team_id: String,
    pub team_name: String,
}

pub(crate) async fn get_invitation_by_token(
    pool: &PgPool,
    input: TokenInput,
) -> Result<TeamInvitationDetailsResponse, AppError> {
    validate_token(&input.token)?;

    let invitation = query_as::<_, DbTeamInvitationDetailsRow>(
		"SELECT ti.id, ti.email, ti.team_id, t.name AS team_name, ti.role::text AS role, ti.status::text AS status, invited_by.name AS invited_by_name, ti.expires_at, ti.created_at FROM team_invitation ti INNER JOIN team t ON ti.team_id = t.id INNER JOIN \"user\" invited_by ON ti.invited_by_id = invited_by.id WHERE ti.token_hash = $1 LIMIT 1",
	)
	.bind(hash_token(&input.token))
	.fetch_optional(pool)
	.await
	.map_err(|error| database_error(error, "Failed to load invitation"))?
	.ok_or_else(|| AppError::not_found("Invitation not found"))?;

    let invitation_status = if invitation.expires_at < OffsetDateTime::now_utc() {
        InvitationStatus::Expired
    } else {
        invitation.status
    };

    Ok(TeamInvitationDetailsResponse {
        id: invitation.id,
        email: invitation.email,
        team_id: invitation.team_id,
        team_name: invitation.team_name,
        role: invitation.role,
        status: invitation_status,
        invited_by_name: invitation.invited_by_name,
        expires_at: format_timestamp(invitation.expires_at),
        created_at: format_timestamp(invitation.created_at),
    })
}

/// The Invitations for the User's address, if that is confirmed. Without that only the link counts.
pub(crate) async fn get_pending_invitations(
    pool: &PgPool,
    user_id: &str,
) -> Result<Vec<PendingTeamInvitationResponse>, AppError> {
    let invitations = query_as::<_, DbPendingTeamInvitationRow>(
		"SELECT ti.id, ti.team_id, t.name AS team_name, ti.role::text AS role, invited_by.name AS invited_by_name, ti.expires_at FROM team_invitation ti INNER JOIN team t ON ti.team_id = t.id INNER JOIN \"user\" invited_by ON ti.invited_by_id = invited_by.id INNER JOIN \"user\" me ON me.email = ti.email AND me.email_verified WHERE me.id = $1 AND ti.status = 'pending' AND ti.expires_at > $2 ORDER BY ti.created_at DESC",
	)
	.bind(user_id)
	.bind(OffsetDateTime::now_utc())
	.fetch_all(pool)
	.await
	.map_err(|error| database_error(error, "Failed to load invitations"))?;

    Ok(invitations
        .into_iter()
        .map(|invitation| PendingTeamInvitationResponse {
            id: invitation.id,
            team_id: invitation.team_id,
            team_name: invitation.team_name,
            role: invitation.role,
            invited_by: invitation.invited_by_name,
            expires_at: format_timestamp(invitation.expires_at),
        })
        .collect())
}

pub(crate) async fn send_invitation(
    pool: &PgPool,
    user_id: &str,
    input: SendInvitationInput,
) -> Result<SendInvitationResponse, AppError> {
    // Behind the Sync order a removal has either ended the inviter's role or withdraws this too.
    let mut transaction = begin_invitation_change(pool).await?;
    let actor = load_team_membership_actor(&mut *transaction, user_id).await?;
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
    // A Team has one owner. A second one could never be removed again.
    if input.role == TeamRole::Owner {
        return Err(AppError::bad_request("Invalid invitation role"));
    }

    // Whoever left a Team or was removed owns a personal one. They must not bring people onto the
    // Server from there.
    if load_team_type(&mut transaction, &input.team_id).await? == TeamType::Personal {
        return Err(AppError::bad_request(
            "A personal team has no other members",
        ));
    }

    let email = normalize_email(&input.email);
    let is_member = query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM \"user\" WHERE email = $1 AND team_id = $2)",
    )
    .bind(&email)
    .bind(&input.team_id)
    .fetch_one(&mut *transaction)
    .await
    .map_err(|error| database_error(error, "Failed to check team membership"))?;
    if is_member {
        return Err(AppError::bad_request("This user is already in this team"));
    }

    let has_pending_invitation = query_scalar::<_, bool>(
		"SELECT EXISTS(SELECT 1 FROM team_invitation WHERE team_id = $1 AND email = $2 AND status = 'pending')",
	)
	.bind(&input.team_id)
	.bind(&email)
	.fetch_one(&mut *transaction)
	.await
	.map_err(|error| database_error(error, "Failed to check pending invitations"))?;
    if has_pending_invitation {
        return Err(AppError::bad_request(
            "An invitation is already pending for this email",
        ));
    }

    // The new one takes the place of one that was declined or that somebody opened too late.
    query("DELETE FROM team_invitation WHERE team_id = $1 AND email = $2 AND status IN ('expired', 'declined')")
        .bind(&input.team_id)
        .bind(&email)
        .execute(&mut *transaction)
        .await
        .map_err(|error| database_error(error, "Failed to replace invitation"))?;
    let invitation_id = generate_resource_id("team_invitation");
    let token = generate_secure_token();
    let expires_at = OffsetDateTime::now_utc() + time::Duration::days(7);

    query(
		"INSERT INTO team_invitation (id, team_id, email, role, invited_by_id, token_hash, expires_at) VALUES ($1, $2, $3, $4::team_role, $5, $6, $7)",
	)
	.bind(&invitation_id)
	.bind(&input.team_id)
	.bind(&email)
	.bind(input.role)
	.bind(user_id)
	.bind(hash_token(&token))
	.bind(expires_at)
	.execute(&mut *transaction)
	.await
	.map_err(|error| database_error(error, "Failed to create invitation"))?;
    request_vaults(
        &mut transaction,
        &input.team_id,
        &invitation_id,
        user_id,
        &input.requested_vaults,
    )
    .await?;
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to create invitation"))?;

    Ok(SendInvitationResponse {
        invitation_id,
        token,
    })
}

async fn load_team_type(
    connection: &mut PgConnection,
    team_id: &str,
) -> Result<TeamType, AppError> {
    query_scalar("SELECT type::text FROM team WHERE id = $1")
        .bind(team_id)
        .fetch_optional(connection)
        .await
        .map_err(|error| database_error(error, "Failed to load team"))?
        .ok_or_else(|| AppError::not_found("Team not found"))
}

/// Loads a still-pending invitation from the raw token handed out at creation
/// time. Only the SHA-256 digest is stored, so the caller's token is hashed
/// before comparison, exactly as session tokens are.
pub(crate) async fn load_pending_invitation_by_token(
    connection: &mut PgConnection,
    token: &str,
) -> Result<DbTeamInvitationAcceptRow, AppError> {
    query_as::<_, DbTeamInvitationAcceptRow>(
		"SELECT ti.id, ti.team_id, t.name AS team_name, t.type::text AS team_type, t.image_key AS team_image_key, ti.email, ti.role::text AS role, ti.invited_by_id, ti.expires_at FROM team_invitation ti INNER JOIN team t ON ti.team_id = t.id WHERE ti.token_hash = $1 AND ti.status = 'pending' FOR UPDATE OF ti",
	)
	.bind(hash_token(token))
	.fetch_optional(connection)
	.await
	.map_err(|error| database_error(error, "Failed to load invitation"))?
	.ok_or_else(|| AppError::not_found("Invitation not found or already used"))
}

/// Loads a still-pending invitation by its opaque id. Used by the in-app pending
/// invitation list, which can no longer surface the raw token. The id is not a
/// bearer credential: the User's address has to be confirmed, and every caller
/// re-checks that it is the one of the invitation.
async fn load_pending_invitation_by_id(
    connection: &mut PgConnection,
    user_id: &str,
    invitation_id: &str,
) -> Result<DbTeamInvitationAcceptRow, AppError> {
    query_as::<_, DbTeamInvitationAcceptRow>(
		"SELECT ti.id, ti.team_id, t.name AS team_name, t.type::text AS team_type, t.image_key AS team_image_key, ti.email, ti.role::text AS role, ti.invited_by_id, ti.expires_at FROM team_invitation ti INNER JOIN team t ON ti.team_id = t.id WHERE ti.id = $1 AND ti.status = 'pending' AND EXISTS(SELECT 1 FROM \"user\" WHERE id = $2 AND email_verified) FOR UPDATE OF ti",
	)
	.bind(invitation_id)
	.bind(user_id)
	.fetch_optional(connection)
	.await
	.map_err(|error| database_error(error, "Failed to load invitation"))?
	.ok_or_else(|| AppError::not_found("Invitation not found or already used"))
}

pub(crate) async fn accept_invitation(
    pool: &PgPool,
    user_id: &str,
    input: TokenInput,
) -> Result<AcceptInvitationResponse, AppError> {
    validate_token(&input.token)?;
    let mut transaction = begin_invitation_change(pool).await?;
    let invitation = load_pending_invitation_by_token(&mut transaction, &input.token).await?;
    accept_loaded_invitation(transaction, user_id, invitation).await
}

/// Accepts an invitation the signed-in user already sees in their pending list.
/// Exists because that list no longer exposes the raw token.
pub(crate) async fn accept_invitation_by_id(
    pool: &PgPool,
    user_id: &str,
    input: InvitationIdInput,
) -> Result<AcceptInvitationResponse, AppError> {
    let mut transaction = begin_invitation_change(pool).await?;
    let invitation =
        load_pending_invitation_by_id(&mut transaction, user_id, &input.invitation_id).await?;
    accept_loaded_invitation(transaction, user_id, invitation).await
}

/// The Sync order comes first. Only then may the Invitation be read.
pub(super) async fn begin_invitation_change(
    pool: &PgPool,
) -> Result<Transaction<'_, Postgres>, AppError> {
    begin_sync_event_transaction(pool)
        .await
        .map_err(|error| database_error(error, "Failed to start invitation change"))
}

async fn accept_loaded_invitation(
    mut transaction: Transaction<'_, Postgres>,
    user_id: &str,
    invitation: DbTeamInvitationAcceptRow,
) -> Result<AcceptInvitationResponse, AppError> {
    if invitation.expires_at < OffsetDateTime::now_utc() {
        query("UPDATE team_invitation SET status = 'expired' WHERE id = $1")
            .bind(&invitation.id)
            .execute(&mut *transaction)
            .await
            .map_err(|error| database_error(error, "Failed to expire invitation"))?;
        transaction
            .commit()
            .await
            .map_err(|error| database_error(error, "Failed to expire invitation"))?;

        return Err(AppError::bad_request("Invitation has expired"));
    }

    let current_user = load_team_membership_actor(&mut *transaction, user_id)
        .await?
        .ok_or_else(|| AppError::not_found("User not found"))?;

    if current_user.email != invitation.email {
        return Err(AppError::forbidden("This invitation is not for you"));
    }

    if let Some(team_id) = &current_user.team_id {
        if load_team_type(&mut transaction, team_id).await? != TeamType::Personal {
            return Err(AppError::bad_request("You already belong to a team"));
        }
        end_personal_team(&mut transaction, team_id, user_id).await?;
    }
    join_team(&mut transaction, user_id, &invitation).await?;
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to commit invitation acceptance"))?;

    Ok(AcceptInvitationResponse {
        team_id: invitation.team_id,
        team_name: invitation.team_name,
    })
}

/// The one place where an Invitation makes somebody a Member. The caller holds the Sync order and has
/// checked that the Invitation is open and for this User, who is in no Team.
pub(crate) async fn join_team(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
    invitation: &DbTeamInvitationAcceptRow,
) -> Result<(), AppError> {
    let now = OffsetDateTime::now_utc();
    query(
        "UPDATE \"user\" SET team_id = $1, role = $2::team_role, team_joined_at = $3 WHERE id = $4",
    )
    .bind(&invitation.team_id)
    .bind(invitation.role)
    .bind(now)
    .bind(user_id)
    .execute(&mut **transaction)
    .await
    .map_err(|error| database_error(error, "Failed to update team membership"))?;
    keep_requested_vaults_waiting(transaction, &invitation.team_id, &invitation.id, user_id)
        .await?;
    query("UPDATE team_invitation SET status = 'accepted', accepted_at = $1 WHERE id = $2")
        .bind(now)
        .bind(&invitation.id)
        .execute(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to accept invitation"))?;
    insert_audit_event(
        &mut **transaction,
        &generate_resource_id("audit"),
        user_id,
        "team_member_joined",
        "team",
        &invitation.team_id,
        Some(json!({ "invitedBy": invitation.invited_by_id, "role": invitation.role })),
    )
    .await
}

/// The link is the permission to say no, as it is to read the Invitation. So somebody without an Account
/// can do it, and saying it again changes nothing. Strangers never wait in the Sync order for this.
pub(crate) async fn decline_invitation(
    pool: &PgPool,
    input: TokenInput,
) -> Result<SuccessResponse, AppError> {
    validate_token(&input.token)?;
    let mut transaction = pool
        .begin()
        .await
        .map_err(|error| database_error(error, "Failed to start invitation change"))?;
    let invitation_id = query_scalar::<_, String>(
        "UPDATE team_invitation SET status = 'declined' WHERE token_hash = $1 AND status IN ('pending', 'expired', 'declined') RETURNING id",
    )
    .bind(hash_token(&input.token))
    .fetch_optional(&mut *transaction)
    .await
    .map_err(|error| database_error(error, "Failed to decline invitation"))?
    .ok_or_else(|| AppError::not_found("Invitation not found or already used"))?;
    forget_requested_vaults(transaction, &invitation_id).await
}

/// Declines an invitation the signed-in user already sees in their pending list.
/// Exists because that list no longer exposes the raw token.
pub(crate) async fn decline_invitation_by_id(
    pool: &PgPool,
    user_id: &str,
    input: InvitationIdInput,
) -> Result<SuccessResponse, AppError> {
    let mut transaction = begin_invitation_change(pool).await?;
    let invitation =
        load_pending_invitation_by_id(&mut transaction, user_id, &input.invitation_id).await?;
    let current_user = load_team_membership_actor(&mut *transaction, user_id)
        .await?
        .ok_or_else(|| AppError::not_found("User not found"))?;

    if current_user.email != invitation.email {
        return Err(AppError::forbidden("This invitation is not for you"));
    }

    query("UPDATE team_invitation SET status = 'declined' WHERE id = $1")
        .bind(&invitation.id)
        .execute(&mut *transaction)
        .await
        .map_err(|error| database_error(error, "Failed to decline invitation"))?;
    forget_requested_vaults(transaction, &invitation.id).await
}

/// Whoever declined gets nothing, so nothing has to be remembered for them.
async fn forget_requested_vaults(
    mut transaction: Transaction<'_, Postgres>,
    invitation_id: &str,
) -> Result<SuccessResponse, AppError> {
    query("DELETE FROM team_invitation_vault WHERE invitation_id = $1")
        .bind(invitation_id)
        .execute(&mut *transaction)
        .await
        .map_err(|error| database_error(error, "Failed to decline invitation"))?;
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to decline invitation"))?;

    Ok(SuccessResponse { success: true })
}

/// The Invitation, if it is open and the User manages the Team in the path. Everybody else gets the
/// answer for one that does not exist. An Invitation that was answered stays answered.
pub(super) async fn load_managed_invitation(
    connection: &mut PgConnection,
    user_id: &str,
    input: &ManagedInvitationInput,
) -> Result<DbManageTeamInvitationRow, AppError> {
    query_as::<_, DbManageTeamInvitationRow>(
        "SELECT ti.id, ti.team_id FROM team_invitation ti INNER JOIN \"user\" actor ON actor.team_id = ti.team_id AND actor.role IN ('owner', 'admin') WHERE ti.id = $1 AND ti.team_id = $2 AND ti.status IN ('pending', 'expired') AND actor.id = $3",
    )
    .bind(&input.invitation_id)
    .bind(&input.team_id)
    .bind(user_id)
    .fetch_optional(connection)
    .await
    .map_err(|error| database_error(error, "Failed to load invitation"))?
    .ok_or_else(|| AppError::not_found("Invitation not found"))
}

/// Takes back an open Invitation, or removes one that was declined from the list.
pub(crate) async fn cancel_invitation(
    pool: &PgPool,
    user_id: &str,
    input: ManagedInvitationInput,
) -> Result<SuccessResponse, AppError> {
    let mut transaction = begin_invitation_change(pool).await?;
    let deleted = query("DELETE FROM team_invitation ti USING \"user\" actor WHERE ti.id = $1 AND ti.team_id = $2 AND ti.status <> 'accepted' AND actor.id = $3 AND actor.team_id = ti.team_id AND actor.role IN ('owner', 'admin')")
        .bind(&input.invitation_id)
        .bind(&input.team_id)
        .bind(user_id)
        .execute(&mut *transaction)
        .await
        .map_err(|error| database_error(error, "Failed to cancel invitation"))?
        .rows_affected();
    if deleted == 0 {
        return Err(AppError::not_found("Invitation not found"));
    }
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to cancel invitation"))?;

    Ok(SuccessResponse { success: true })
}

/// Re-opens an invitation with a freshly minted token.
///
/// Only the SHA-256 digest of an invite token is stored, so the raw token that
/// was handed out at creation time cannot be recovered here. Reviving the row
/// without rotating would therefore produce a `pending` invitation that nobody
/// can redeem. The token is regenerated, the digest replaced, and the new raw
/// token returned once so the caller can hand out a working link.
///
/// Whoever resends an invitation becomes its sender: it is withdrawn when they are removed.
pub(crate) async fn resend_invitation(
    pool: &PgPool,
    user_id: &str,
    input: ManagedInvitationInput,
) -> Result<ResendInvitationResponse, AppError> {
    let mut transaction = begin_invitation_change(pool).await?;
    let invitation = load_managed_invitation(&mut transaction, user_id, &input).await?;
    let token = generate_secure_token();
    query(
        "UPDATE team_invitation SET token_hash = $1, expires_at = $2, status = 'pending', invited_by_id = $3 WHERE id = $4",
    )
    .bind(hash_token(&token))
    .bind(OffsetDateTime::now_utc() + time::Duration::days(7))
    .bind(user_id)
    .bind(&input.invitation_id)
    .execute(&mut *transaction)
    .await
    .map_err(|error| database_error(error, "Failed to resend invitation"))?;
    transaction
        .commit()
        .await
        .map_err(|error| database_error(error, "Failed to resend invitation"))?;

    Ok(ResendInvitationResponse {
        invitation_id: invitation.id,
        token,
    })
}

pub(crate) mod invitation_handlers {
    use super::*;

    #[derive(Debug, Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct TeamInvitationListEntry {
        pub id: String,
        pub email: String,
        pub role: TeamRole,
        pub status: InvitationStatus,
        pub invited_by: String,
        pub created_at: String,
        pub expires_at: String,
        pub requested_vaults: Vec<RequestedVault>,
    }

    /// The open ones, and those that were declined, until somebody removes them.
    pub(crate) async fn list_team_invitations(
        pool: &PgPool,
        user_id: &str,
        input: TeamIdInput,
    ) -> Result<Vec<TeamInvitationListEntry>, AppError> {
        let actor = load_team_membership_actor(pool, user_id).await?;
        if actor
            .as_ref()
            .and_then(|value| value.team_id.as_ref())
            .map(|team_id| team_id != &input.team_id)
            .unwrap_or(true)
        {
            return Err(AppError::forbidden("You are not a member of this team"));
        }

        let actor =
            actor.ok_or_else(|| AppError::forbidden("You are not a member of this team"))?;
        ensure_team_admin(actor.role)?;

        let invitations = query_as::<_, DbTeamInvitationListRow>(
			"SELECT ti.id, ti.email, ti.role::text AS role, ti.status::text AS status, invited_by.name AS invited_by_name, ti.created_at, ti.expires_at, (SELECT coalesce(jsonb_agg(jsonb_build_object('vaultId', v.id, 'name', v.name, 'role', wish.role) ORDER BY v.name, v.id), '[]') FROM team_invitation_vault wish JOIN vault v ON v.id = wish.vault_id AND v.team_id = $1 JOIN vault_key own ON own.vault_id = v.id AND own.user_id = $2 AND own.role IN ('owner', 'admin') WHERE wish.invitation_id = ti.id AND stays_with($2, v.id)) AS requested_vaults FROM team_invitation ti INNER JOIN \"user\" invited_by ON ti.invited_by_id = invited_by.id WHERE ti.team_id = $1 AND ti.status <> 'accepted' ORDER BY ti.created_at DESC",
		)
		.bind(&input.team_id)
		.bind(user_id)
		.fetch_all(pool)
		.await
		.map_err(|error| database_error(error, "Failed to load invitations"))?;

        Ok(invitations
            .into_iter()
            .map(|invitation| TeamInvitationListEntry {
                id: invitation.id,
                email: invitation.email,
                role: invitation.role,
                status: invitation.status,
                invited_by: invitation.invited_by_name,
                created_at: format_timestamp(invitation.created_at),
                expires_at: format_timestamp(invitation.expires_at),
                requested_vaults: invitation.requested_vaults.0,
            })
            .collect())
    }
}

fn default_invitation_role() -> TeamRole {
    TeamRole::Member
}

pub(super) fn validate_token(token: &str) -> Result<(), AppError> {
    if token.len() != 32
        || !token.chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '_' || character == '-'
        })
    {
        return Err(AppError::bad_request("Invalid token"));
    }

    Ok(())
}

#[cfg(test)]
#[path = "joining_tests.rs"]
pub(super) mod joining_tests;
