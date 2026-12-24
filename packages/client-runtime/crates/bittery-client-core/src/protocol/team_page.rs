use crate::server_contract::{ErrorCode, InvitationStatus};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum TeamPageRole {
    Owner,
    Admin,
    Member,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TeamPageUser {
    pub id: String,
    pub name: String,
    pub email: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TeamPageDetails {
    pub id: String,
    pub name: String,
    pub image_url: Option<String>,
    pub owner_id: String,
    pub owner_name: String,
    pub user_role: TeamPageRole,
    pub member_count: String,
    pub created_at: String,
    pub updated_at: String,
    /// How many Vaults the reader still waits for. Somebody who manages them has to give them.
    #[cfg_attr(feature = "generators", schemars(schema_with = "integer_schema"))]
    pub waiting_vault_count: u32,
    /// Who invited the reader, as long as that person is in the Team.
    pub invited_by: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TeamPageMember {
    pub user_id: String,
    pub name: String,
    pub email: String,
    pub role: TeamPageRole,
    pub joined_at: String,
    /// What this person waits for, of the Vaults that the reader manages.
    pub waiting_vaults: Vec<super::NamedVaultAccess>,
    /// This Team invited the person who made the Account, so removing them may lock it as well.
    pub can_be_locked: bool,
}

/// Somebody whose Account this Team has locked. They are not in it any more.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TeamPageLockedAccount {
    pub user_id: String,
    pub name: String,
    pub email: String,
    pub locked_by: String,
    pub locked_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TeamPageInvitation {
    pub id: String,
    pub email: String,
    pub role: TeamPageRole,
    pub status: InvitationStatus,
    pub invited_by: String,
    pub created_at: String,
    pub expires_at: String,
    /// What the person shall get, of the Vaults that the reader manages.
    pub vaults: Vec<super::NamedVaultAccess>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TeamPageData {
    pub user: TeamPageUser,
    pub team: Option<TeamPageDetails>,
    pub members: Vec<TeamPageMember>,
    pub invitations: Vec<TeamPageInvitation>,
    /// The newest first. Empty for somebody who does not manage the Team.
    pub locked_accounts: Vec<TeamPageLockedAccount>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TeamPageFieldError {
    pub pointer: String,
    pub code: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TeamPageProblem {
    #[cfg_attr(feature = "generators", schemars(schema_with = "integer_schema"))]
    pub status: i32,
    pub code: ErrorCode,
    pub message: String,
    pub request_id: String,
    pub retryable: bool,
    #[cfg_attr(
        feature = "generators",
        schemars(schema_with = "nullable_integer_schema")
    )]
    pub retry_after_seconds: Option<u32>,
    pub field_errors: Vec<TeamPageFieldError>,
}

#[cfg(feature = "generators")]
pub(super) fn integer_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({ "type": "integer", "minimum": 0 })
}

#[cfg(feature = "generators")]
fn nullable_integer_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({ "type": ["integer", "null"], "minimum": 0 })
}
