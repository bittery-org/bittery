use sqlx::{types::Json, FromRow};
use time::OffsetDateTime;

use crate::{
    db::enums::{InvitationStatus, TeamRole, TeamType, VaultRole},
    domains::teams::RequestedVault,
};

#[derive(Clone, Debug, FromRow)]
pub struct DbTeamInvitationDetailsRow {
    pub id: String,
    pub email: String,
    pub team_id: String,
    pub team_name: String,
    pub role: TeamRole,
    pub status: InvitationStatus,
    pub invited_by_name: String,
    pub expires_at: OffsetDateTime,
    pub created_at: OffsetDateTime,
}

#[derive(Clone, Debug, FromRow)]
pub struct DbPendingTeamInvitationRow {
    pub id: String,
    pub team_id: String,
    pub team_name: String,
    pub role: TeamRole,
    pub invited_by_name: String,
    pub expires_at: OffsetDateTime,
}

#[derive(Clone, Debug, FromRow)]
pub struct DbTeamInvitationAcceptRow {
    pub id: String,
    pub team_id: String,
    pub team_name: String,
    pub team_type: TeamType,
    pub team_image_key: Option<String>,
    pub email: String,
    pub role: TeamRole,
    pub invited_by_id: String,
    pub expires_at: OffsetDateTime,
    pub pending_vault_keys: Option<String>,
}

#[derive(Clone, Debug, FromRow)]
pub struct DbTeamUserRow {
    pub id: String,
    pub email: String,
    pub team_id: Option<String>,
    pub role: TeamRole,
}

#[derive(Clone, Debug, FromRow)]
pub struct DbVaultRoleRow {
    pub vault_id: String,
    pub role: VaultRole,
}

#[derive(Clone, Debug, FromRow)]
pub struct DbTeamInvitationListRow {
    pub id: String,
    pub email: String,
    pub role: TeamRole,
    pub status: InvitationStatus,
    pub invited_by_name: String,
    pub created_at: OffsetDateTime,
    pub expires_at: OffsetDateTime,
    pub requested_vaults: Json<Vec<RequestedVault>>,
}

#[derive(Clone, Debug, FromRow)]
pub struct DbManageTeamInvitationRow {
    pub id: String,
    pub team_id: String,
    pub pending_vault_keys: Option<String>,
}

#[derive(Clone, Debug, FromRow)]
pub struct DbExistingInviteeRow {
    pub id: String,
    pub team_id: Option<String>,
    pub team_type: Option<TeamType>,
    pub public_key: Option<String>,
}

#[derive(Clone, Debug, FromRow)]
pub struct DbTeamSummaryRow {
    pub id: String,
    pub name: String,
    pub team_type: TeamType,
    pub owner_id: String,
    pub role: TeamRole,
    pub member_count: i64,
    pub image_key: Option<String>,
    pub created_at: OffsetDateTime,
}

#[derive(Clone, Debug, FromRow)]
pub struct DbTeamDetailsRow {
    pub id: String,
    pub name: String,
    pub team_type: TeamType,
    pub owner_id: String,
    pub owner_name: String,
    pub user_role: TeamRole,
    pub member_count: i64,
    pub image_key: Option<String>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

#[derive(Clone, Debug, FromRow)]
pub struct DbTeamVaultRow {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, FromRow)]
pub struct DbUserVaultKeyRow {
    pub vault_id: String,
    pub encrypted_vault_key: String,
}

#[derive(Clone, Debug, FromRow)]
pub struct DbTeamMemberRow {
    pub user_id: String,
    pub name: String,
    pub email: String,
    pub role: TeamRole,
    pub joined_at: OffsetDateTime,
    pub waiting_vaults: Json<Vec<RequestedVault>>,
}
