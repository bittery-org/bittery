//! Closed Team administration presentation for one Account: the current Team with its members,
//! one member's access inventory, and the Team's bounded audit log. Every field is projected by
//! Core from a fixed Server route; nothing here carries key material or a Session.
use super::{TeamPageDetails, TeamPageMember};
use crate::server_contract::VaultRole;
use serde::{Deserialize, Serialize};

/// Core never returns more audit events than this for one read, however large the requested
/// window; a host asking for more is refused rather than paged without bound.
pub const MAX_AUDIT_LOG_EVENTS: u32 = 500;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TeamAdminData {
    /// `None` when the User has no current Team; `members` is then empty.
    pub team: Option<TeamPageDetails>,
    pub members: Vec<TeamPageMember>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TeamMemberAccess {
    pub user_id: String,
    pub vaults: Vec<TeamMemberVaultAccess>,
    pub devices: Vec<TeamMemberDevice>,
    pub share_links: Vec<TeamMemberShareLink>,
    #[cfg_attr(
        feature = "runtime-protocol-contract-schema",
        schemars(schema_with = "super::team_page::integer_schema")
    )]
    pub share_link_total: u32,
    #[cfg_attr(
        feature = "runtime-protocol-contract-schema",
        schemars(schema_with = "super::team_page::integer_schema")
    )]
    pub active_share_link_count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TeamMemberVaultAccess {
    pub id: String,
    pub name: String,
    pub role: VaultRole,
    pub granted_at: String,
    #[cfg_attr(
        feature = "runtime-protocol-contract-schema",
        schemars(schema_with = "super::team_page::integer_schema")
    )]
    pub item_count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TeamMemberDevice {
    pub id: String,
    pub device_name: Option<String>,
    pub browser_name: Option<String>,
    pub os_name: Option<String>,
    pub masked_ip: Option<String>,
    pub last_active_at: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase")]
pub enum TeamMemberShareLinkStatus {
    Active,
    Expired,
    Exhausted,
    Revoked,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TeamMemberShareLink {
    pub id: String,
    pub status: TeamMemberShareLinkStatus,
    pub is_expired: bool,
    #[cfg_attr(
        feature = "runtime-protocol-contract-schema",
        schemars(schema_with = "super::team_page::integer_schema")
    )]
    pub access_count: u32,
    pub expires_at: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase")]
pub enum AuditActionGroupFilter {
    All,
    Auth,
    Team,
    Vault,
    Item,
    Share,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase")]
pub enum AuditResultFilter {
    All,
    Success,
    Failure,
}

/// The admin console's filters as typed fields. Core validates every one of them and builds
/// the Server query itself; a host never supplies a URL, query string or cursor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuditLogQuery {
    pub action_group: AuditActionGroupFilter,
    pub result: AuditResultFilter,
    /// A member's User id, or `None` for every actor.
    pub actor_user_id: Option<String>,
    /// Free text over action, entity id and metadata; blank is no filter.
    pub search: Option<String>,
    /// RFC 3339 instants; `from` must not be after `to`.
    pub from: Option<String>,
    pub to: Option<String>,
    /// How many of the newest matching events to return, `1..=MAX_AUDIT_LOG_EVENTS`.
    #[cfg_attr(
        feature = "runtime-protocol-contract-schema",
        schemars(schema_with = "audit_limit_schema")
    )]
    pub limit: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase")]
pub enum AuditActionGroup {
    Auth,
    Team,
    Vault,
    Item,
    Share,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "snake_case")]
pub enum AuditEventSource {
    AuditLog,
    ShareAccessLog,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase")]
pub enum AuditEventResult {
    Success,
    Failure,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuditEventActor {
    pub user_id: Option<String>,
    pub name: Option<String>,
    pub email: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuditEventEntity {
    #[serde(rename = "type")]
    pub entity_type: Option<String>,
    pub id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuditEventNetwork {
    pub masked_ip: Option<String>,
    pub masked_user_agent: Option<String>,
    pub full_ip: Option<String>,
    pub full_user_agent: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuditLogEvent {
    pub id: String,
    pub timestamp: String,
    pub source: AuditEventSource,
    pub action: String,
    pub action_group: AuditActionGroup,
    pub actor: AuditEventActor,
    pub entity: AuditEventEntity,
    pub result: AuditEventResult,
    pub network: AuditEventNetwork,
    /// The event's metadata as indented JSON text for display, or `None` when it has none.
    pub metadata_json: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuditLogData {
    /// Newest first, at most the query's `limit`.
    pub events: Vec<AuditLogEvent>,
    /// More matching events exist beyond `limit`.
    pub has_more: bool,
}

#[cfg(feature = "runtime-protocol-contract-schema")]
fn audit_limit_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({ "type": "integer", "minimum": 1, "maximum": MAX_AUDIT_LOG_EVENTS })
}
