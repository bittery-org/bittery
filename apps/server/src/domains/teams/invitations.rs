use std::collections::HashSet;

use bittery_crypto_core::normalize_email;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{query, query_as, query_scalar, PgConnection, PgPool, Postgres, Transaction};
use time::OffsetDateTime;

use crate::{
    config::format_timestamp,
    db::enums::{InvitationStatus, SyncEntityType, SyncEventType, TeamRole, TeamType, VaultRole},
    db::events::{
        begin_sync_event_transaction, generate_resource_id, hash_token, insert_audit_event,
        insert_sync_event,
    },
    db::models::*,
    domains::vaults::{
        forget_former_member,
        key::{is_current_vault_key, require_current_vault_key, validate_encrypted_vault_key},
    },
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
    pub pending_vault_keys: Option<Vec<PendingVaultKeyEntry>>,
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
    pub existing_user_id: Option<String>,
    pub existing_user_public_key: Option<String>,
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

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct PendingVaultKeyEntry {
    pub vault_id: String,
    pub encrypted_vault_key: String,
    pub vault_key_version: i32,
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
    let invitee = query_as::<_, DbExistingInviteeRow>(
        "SELECT u.id, u.team_id, t.type::text AS team_type, u.public_key FROM \"user\" u LEFT JOIN team t ON t.id = u.team_id WHERE u.email = $1",
    )
    .bind(&email)
    .fetch_optional(&mut *transaction)
    .await
    .map_err(|error| database_error(error, "Failed to load existing user"))?;
    if invitee
        .as_ref()
        .is_some_and(|value| value.team_id.as_deref() == Some(&input.team_id))
    {
        return Err(AppError::bad_request("This user is already in this team"));
    }
    // The sender wraps Vault keys for somebody who can join now. An Account in another Team gets the
    // answer of an unknown address and can accept once it has left that Team.
    let existing_user = invitee.filter(|value| value.team_type != Some(TeamType::Organization));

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

    let pending_vault_keys = normalize_pending_vault_keys(input.pending_vault_keys)?;
    assert_invitation_pending_vault_keys_are_authorized(
        &mut transaction,
        &input.team_id,
        user_id,
        &pending_vault_keys,
    )
    .await?;
    for entry in &pending_vault_keys {
        require_current_vault_key(&mut transaction, &entry.vault_id, entry.vault_key_version)
            .await?;
    }

    let invitation_id = generate_resource_id("team_invitation");
    let token = generate_secure_token();
    let expires_at = OffsetDateTime::now_utc() + time::Duration::days(7);
    let serialized_pending_vault_keys = if pending_vault_keys.is_empty() {
        None
    } else {
        Some(serde_json::to_string(&pending_vault_keys).map_err(|e| {
            tracing::error!(error = %e, "Failed to serialize pendingVaultKeys");
            AppError::internal("Failed to serialize pendingVaultKeys")
        })?)
    };

    query(
		"INSERT INTO team_invitation (id, team_id, email, role, invited_by_id, token_hash, pending_vault_keys, expires_at) VALUES ($1, $2, $3, $4::team_role, $5, $6, $7, $8)",
	)
	.bind(&invitation_id)
	.bind(&input.team_id)
	.bind(&email)
	.bind(input.role)
	.bind(user_id)
	.bind(hash_token(&token))
	.bind(serialized_pending_vault_keys)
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
        existing_user_id: existing_user.as_ref().map(|value| value.id.clone()),
        existing_user_public_key: existing_user.and_then(|value| value.public_key),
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
		"SELECT ti.id, ti.team_id, t.name AS team_name, t.type::text AS team_type, t.image_key AS team_image_key, ti.email, ti.role::text AS role, ti.invited_by_id, ti.expires_at, ti.pending_vault_keys FROM team_invitation ti INNER JOIN team t ON ti.team_id = t.id WHERE ti.token_hash = $1 AND ti.status = 'pending' FOR UPDATE OF ti",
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
		"SELECT ti.id, ti.team_id, t.name AS team_name, t.type::text AS team_type, t.image_key AS team_image_key, ti.email, ti.role::text AS role, ti.invited_by_id, ti.expires_at, ti.pending_vault_keys FROM team_invitation ti INNER JOIN team t ON ti.team_id = t.id WHERE ti.id = $1 AND ti.status = 'pending' AND EXISTS(SELECT 1 FROM \"user\" WHERE id = $2 AND email_verified) FOR UPDATE OF ti",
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
    let pending_keys = parse_pending_vault_keys(invitation.pending_vault_keys.as_deref())?;
    assert_invitation_pending_vault_keys_are_authorized(
        transaction,
        &invitation.team_id,
        &invitation.invited_by_id,
        &pending_keys,
    )
    .await?;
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
    grant_invited_vaults(transaction, user_id, invitation, &pending_keys).await?;
    keep_requested_vaults_waiting(transaction, &invitation.team_id, &invitation.id, user_id)
        .await?;
    query("UPDATE team_invitation SET status = 'accepted', accepted_at = $1, pending_vault_keys = NULL WHERE id = $2")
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

/// Gives somebody who joins the Vaults of their Invitation. A key that was replaced since then opens
/// nothing, so they join without that Vault, and its managers can see that.
async fn grant_invited_vaults(
    transaction: &mut Transaction<'_, Postgres>,
    user_id: &str,
    invitation: &DbTeamInvitationAcceptRow,
    pending_keys: &[PendingVaultKeyEntry],
) -> Result<(), AppError> {
    for pending_key in pending_keys {
        validate_encrypted_vault_key(&pending_key.encrypted_vault_key)?;
        let has_access = query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM vault_key WHERE vault_id = $1 AND user_id = $2)",
        )
        .bind(&pending_key.vault_id)
        .bind(user_id)
        .fetch_one(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to load existing vault access"))?;
        if has_access {
            continue;
        }
        if !is_current_vault_key(
            transaction,
            &pending_key.vault_id,
            pending_key.vault_key_version,
        )
        .await?
        {
            query("INSERT INTO vault_access_waiting (vault_id, user_id, role) VALUES ($1, $2, $3::vault_role) ON CONFLICT DO NOTHING")
                .bind(&pending_key.vault_id)
                .bind(user_id)
                .bind(invitation.role.vault_role())
                .execute(&mut **transaction)
                .await
                .map_err(|error| database_error(error, "Failed to record a waiting Vault"))?;
            continue;
        }
        query("INSERT INTO vault_key (id, vault_id, user_id, encrypted_vault_key, role) VALUES ($1, $2, $3, $4, $5::vault_role)")
            .bind(generate_resource_id("vault_key"))
            .bind(&pending_key.vault_id)
            .bind(user_id)
            .bind(&pending_key.encrypted_vault_key)
            .bind(invitation.role.vault_role())
            .execute(&mut **transaction)
            .await
            .map_err(|error| database_error(error, "Failed to provision vault access"))?;
        forget_former_member(transaction, user_id, &pending_key.vault_id).await?;
        // Tells the User's other devices and the Members of the Vault.
        insert_sync_event(
            transaction,
            SyncEventType::VaultMemberAdded,
            user_id,
            SyncEntityType::VaultMember,
            &pending_key.vault_id,
            &invitation.invited_by_id,
            1,
            None,
            Some(
                &json!({ "addedUserId": user_id, "role": invitation.role.vault_role() })
                    .to_string(),
            ),
        )
        .await?;
    }
    Ok(())
}

pub(crate) async fn decline_invitation(
    pool: &PgPool,
    user_id: &str,
    input: TokenInput,
) -> Result<SuccessResponse, AppError> {
    validate_token(&input.token)?;
    let mut transaction = begin_invitation_change(pool).await?;
    let invitation = load_pending_invitation_by_token(&mut transaction, &input.token).await?;
    decline_loaded_invitation(transaction, user_id, invitation).await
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
    decline_loaded_invitation(transaction, user_id, invitation).await
}

async fn decline_loaded_invitation(
    mut transaction: Transaction<'_, Postgres>,
    user_id: &str,
    invitation: DbTeamInvitationAcceptRow,
) -> Result<SuccessResponse, AppError> {
    let current_user = load_team_membership_actor(&mut *transaction, user_id)
        .await?
        .ok_or_else(|| AppError::not_found("User not found"))?;

    if current_user.email != invitation.email {
        return Err(AppError::forbidden("This invitation is not for you"));
    }

    query("WITH wishes AS (DELETE FROM team_invitation_vault WHERE invitation_id = $1) UPDATE team_invitation SET status = 'declined', pending_vault_keys = NULL WHERE id = $1")
        .bind(&invitation.id)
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
        "SELECT ti.id, ti.team_id, ti.pending_vault_keys FROM team_invitation ti INNER JOIN \"user\" actor ON actor.team_id = ti.team_id AND actor.role IN ('owner', 'admin') WHERE ti.id = $1 AND ti.team_id = $2 AND ti.status IN ('pending', 'expired') AND actor.id = $3",
    )
    .bind(&input.invitation_id)
    .bind(&input.team_id)
    .bind(user_id)
    .fetch_optional(connection)
    .await
    .map_err(|error| database_error(error, "Failed to load invitation"))?
    .ok_or_else(|| AppError::not_found("Invitation not found"))
}

pub(crate) async fn cancel_invitation(
    pool: &PgPool,
    user_id: &str,
    input: ManagedInvitationInput,
) -> Result<SuccessResponse, AppError> {
    let mut transaction = begin_invitation_change(pool).await?;
    let invitation = load_managed_invitation(&mut transaction, user_id, &input).await?;
    query("DELETE FROM team_invitation WHERE id = $1")
        .bind(&invitation.id)
        .execute(&mut *transaction)
        .await
        .map_err(|error| database_error(error, "Failed to cancel invitation"))?;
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
/// Whoever resends an invitation becomes its sender: it is withdrawn when they are removed, and they
/// have to manage the vaults it gives access to.
pub(crate) async fn resend_invitation(
    pool: &PgPool,
    user_id: &str,
    input: ManagedInvitationInput,
) -> Result<ResendInvitationResponse, AppError> {
    let mut transaction = begin_invitation_change(pool).await?;
    let invitation = load_managed_invitation(&mut transaction, user_id, &input).await?;
    assert_invitation_pending_vault_keys_are_authorized(
        &mut transaction,
        &invitation.team_id,
        user_id,
        &parse_pending_vault_keys(invitation.pending_vault_keys.as_deref())?,
    )
    .await?;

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
			"SELECT ti.id, ti.email, ti.role::text AS role, ti.status::text AS status, invited_by.name AS invited_by_name, ti.created_at, ti.expires_at, (SELECT coalesce(jsonb_agg(jsonb_build_object('vaultId', v.id, 'name', v.name, 'role', wish.role) ORDER BY v.name, v.id), '[]') FROM team_invitation_vault wish JOIN vault v ON v.id = wish.vault_id AND v.team_id = $1 JOIN vault_key own ON own.vault_id = v.id AND own.user_id = $2 AND own.role IN ('owner', 'admin') WHERE wish.invitation_id = ti.id) AS requested_vaults FROM team_invitation ti INNER JOIN \"user\" invited_by ON ti.invited_by_id = invited_by.id WHERE ti.team_id = $1 AND ti.status = 'pending' ORDER BY ti.created_at DESC",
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

pub(crate) fn normalize_pending_vault_keys(
    pending_vault_keys: Option<Vec<PendingVaultKeyEntry>>,
) -> Result<Vec<PendingVaultKeyEntry>, AppError> {
    let Some(entries) = pending_vault_keys else {
        return Ok(Vec::new());
    };
    if entries.is_empty() {
        return Ok(Vec::new());
    }

    let mut normalized = Vec::with_capacity(entries.len());
    let mut seen_vault_ids = HashSet::with_capacity(entries.len());
    for (index, entry) in entries.into_iter().enumerate() {
        let vault_id = entry.vault_id.trim().to_string();
        let encrypted_vault_key = entry.encrypted_vault_key.trim().to_string();
        if vault_id.is_empty() || validate_encrypted_vault_key(&encrypted_vault_key).is_err() {
            return Err(AppError::bad_request(format!(
                "Invalid pendingVaultKeys entry at index {index}",
            )));
        }

        if !seen_vault_ids.insert(vault_id.clone()) {
            return Err(AppError::bad_request(
                "Duplicate vault IDs are not allowed in pendingVaultKeys",
            ));
        }

        normalized.push(PendingVaultKeyEntry {
            vault_id,
            encrypted_vault_key,
            vault_key_version: entry.vault_key_version,
        });
    }

    Ok(normalized)
}

pub(crate) fn parse_pending_vault_keys(
    raw_pending_vault_keys: Option<&str>,
) -> Result<Vec<PendingVaultKeyEntry>, AppError> {
    let Some(raw_value) = raw_pending_vault_keys else {
        return Ok(Vec::new());
    };
    if raw_value.trim().is_empty() {
        return Ok(Vec::new());
    }

    let parsed = serde_json::from_str::<Vec<PendingVaultKeyEntry>>(raw_value)
        .map_err(|_| AppError::bad_request("Invalid pendingVaultKeys payload"))?;
    normalize_pending_vault_keys(Some(parsed))
}

async fn assert_invitation_pending_vault_keys_are_authorized(
    connection: &mut PgConnection,
    team_id: &str,
    inviter_id: &str,
    pending_vault_keys: &[PendingVaultKeyEntry],
) -> Result<(), AppError> {
    if pending_vault_keys.is_empty() {
        return Ok(());
    }

    let vault_ids: Vec<String> = pending_vault_keys
        .iter()
        .map(|entry| entry.vault_id.clone())
        .collect();
    let team_vault_count = query_scalar::<_, i64>(
        "SELECT COUNT(*)::bigint FROM vault WHERE team_id = $1 AND id = ANY($2)",
    )
    .bind(team_id)
    .bind(&vault_ids)
    .fetch_one(&mut *connection)
    .await
    .map_err(|error| database_error(error, "Failed to validate pendingVaultKeys vaults"))?;
    if team_vault_count != vault_ids.len() as i64 {
        return Err(AppError::bad_request(
            "pendingVaultKeys contains vaults outside the invited team",
        ));
    }

    let authorized_vault_roles = query_as::<_, DbVaultRoleRow>(
		"SELECT vault_id, role::text AS role FROM vault_key WHERE user_id = $1 AND vault_id = ANY($2)",
	)
	.bind(inviter_id)
	.bind(&vault_ids)
	.fetch_all(connection)
	.await
	.map_err(|error| database_error(error, "Failed to validate inviter vault access"))?;

    let authorized_vault_ids: HashSet<String> = authorized_vault_roles
        .into_iter()
        .filter(|record| record.role.can_manage())
        .map(|record| record.vault_id)
        .collect();
    if authorized_vault_ids.len() != vault_ids.len() {
        return Err(AppError::forbidden(
            "You do not have permission to grant access for one or more vaults",
        ));
    }

    Ok(())
}

#[cfg(test)]
#[path = "joining_tests.rs"]
pub(super) mod joining_tests;
