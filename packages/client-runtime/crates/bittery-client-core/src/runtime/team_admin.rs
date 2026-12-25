//! Closed, online-only Team administration for one unlocked Account: the admin console's
//! Team and member reads, one member's access, its audit log, and simple commands on a Team or a
//! Vault. The Server alone decides who may do what.
//!
//! Every request is Account-scoped and carries only typed fields; the host never supplies a
//! URL, method, header, body, cursor or credential. An unreachable Server is
//! `ConnectionRequired`, and a command is never queued. A command's effect on Vault access
//! reaches the Replica through normal Sync; nothing here writes the Replica.
use super::audit_log::{audit_log_request, read_audit_log};
use super::foreground_server::{
    AttemptFuture, ForegroundServerErrors, ForegroundServerFlow, ServerCommandAttempt,
};
use super::team_page::{team_details, team_members, TeamPageListKind};
use super::*;
use crate::{
    auth_http::{AccountPageCommand, TeamAdminMutationRoute, TeamPageHttpRoute},
    protocol::{
        TeamAdminData, TeamMemberAccess, TeamMemberDevice, TeamMemberShareLink,
        TeamMemberShareLinkStatus, TeamMemberVaultAccess,
    },
    server_contract, CreateVaultType,
};
use base64::{engine::general_purpose::STANDARD, Engine as _};

const ERRORS: ForegroundServerErrors = ForegroundServerErrors {
    authentication_required,
    unreachable: RuntimeErrorCode::ConnectionRequired,
};

const MAX_IDENTIFIER_BYTES: usize = 128;
/// The Server sets no Team name bound (`UpdateTeamRequest.name` has no `maxLength` and the
/// teams domain only trims), so Core keeps its own; the Web input uses the same 200.
const MAX_TEAM_NAME_CHARS: usize = 200;

impl Runtime {
    pub(super) async fn request_team_admin(
        &self,
        request: RuntimeRequest,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let account_id = request
            .account_id()
            .expect("Team administration requests are Account scoped")
            .clone();
        let mut flow = match &request {
            // Somebody may have made this Vault a moment ago.
            RuntimeRequest::SetVaultImage { vault_id, .. }
            | RuntimeRequest::ConvertVaultType { vault_id, .. } => {
                let of_the_vault = |change: &OperationRecord| change.changes_the_vault(vault_id);
                ForegroundServerFlow::open_after(
                    self,
                    &account_id,
                    of_the_vault,
                    &cancellation,
                    ERRORS,
                )
                .await?
            }
            _ => ForegroundServerFlow::open(self, &account_id, &cancellation, ERRORS).await?,
        };
        // Every input is validated before the first request: refused input never reaches
        // the Server.
        match request {
            RuntimeRequest::ReadTeamAdmin { .. } => {
                let admin = Box::new(read_team_admin(&mut flow).await?);
                Ok(RuntimeResponse::TeamAdmin { admin })
            }
            RuntimeRequest::ReadTeamMemberAccess { user_id, .. } => {
                require_identifier(&user_id)?;
                let access = Box::new(read_member_access(&mut flow, &user_id).await?);
                Ok(RuntimeResponse::TeamMemberAccess { access })
            }
            RuntimeRequest::ReadAuditLog { query, .. } => {
                let audit = audit_log_request(&query)?;
                let log = Box::new(read_audit_log(&mut flow, &audit).await?);
                Ok(RuntimeResponse::AuditLog { log })
            }
            RuntimeRequest::UpdateTeam { team_id, name, .. } => {
                require_identifier(&team_id)?;
                let name = team_name(&name)?;
                require_current_team(&mut flow, &team_id).await?;
                flow.send(&TeamAdminMutationRoute::UpdateTeam {
                    team_id: &team_id,
                    name,
                })
                .await?;
                Ok(RuntimeResponse::TeamUpdated { team_id })
            }
            RuntimeRequest::UpdateVaultMemberRole {
                vault_id,
                user_id,
                role,
                ..
            } => {
                require_identifier(&vault_id)?;
                require_identifier(&user_id)?;
                if matches!(role, server_contract::VaultRole::Owner) {
                    return Err(invalid_input("A Vault member cannot be made its owner"));
                }
                // The Server refuses it too; Core never sends a change to the caller's own role.
                if user_id == flow.expected.user_id {
                    return Err(RuntimeError::new(
                        RuntimeErrorCode::AccessDenied,
                        "A Vault member cannot change their own role",
                    ));
                }
                flow.send(&TeamAdminMutationRoute::UpdateVaultMemberRole {
                    vault_id: &vault_id,
                    user_id: &user_id,
                    role: &role,
                })
                .await?;
                Ok(RuntimeResponse::VaultMemberRoleUpdated {
                    vault_id,
                    user_id,
                    role,
                })
            }
            RuntimeRequest::UpdateTeamMemberRole {
                team_id,
                user_id,
                role,
                ..
            } => {
                require_identifier(&team_id)?;
                require_identifier(&user_id)?;
                if matches!(role, server_contract::TeamRole::Owner) {
                    return Err(invalid_input("A Team keeps its owner"));
                }
                // The Server refuses it too; Core never sends a change to the caller's own role.
                if user_id == flow.expected.user_id {
                    return Err(RuntimeError::new(
                        RuntimeErrorCode::AccessDenied,
                        "A Team member cannot change their own role",
                    ));
                }
                flow.send(&TeamAdminMutationRoute::UpdateTeamMemberRole {
                    team_id: &team_id,
                    user_id: &user_id,
                    role: &role,
                })
                .await?;
                Ok(RuntimeResponse::TeamMemberRoleUpdated {
                    team_id,
                    user_id,
                    role,
                })
            }
            RuntimeRequest::DismissWaitingVault {
                vault_id, user_id, ..
            } => {
                require_identifier(&vault_id)?;
                require_identifier(&user_id)?;
                let (vault, user) = (&vault_id, &user_id);
                flow.send(&TeamAdminMutationRoute::DismissWaitingVault {
                    vault_id: vault,
                    user_id: user,
                })
                .await?;
                Ok(RuntimeResponse::WaitingVaultDismissed { vault_id, user_id })
            }
            RuntimeRequest::UnlockAccount {
                team_id, user_id, ..
            } => {
                require_identifier(&team_id)?;
                require_identifier(&user_id)?;
                flow.send(&TeamAdminMutationRoute::UnlockAccount {
                    team_id: &team_id,
                    user_id: &user_id,
                })
                .await?;
                Ok(RuntimeResponse::AccountUnlocked { user_id })
            }
            RuntimeRequest::ReadServerAddress { .. } => {
                let answer: server_contract::ServerAddressResponse = flow
                    .read(TeamPageHttpRoute::ServerAddress)
                    .await?
                    .ok_or_else(|| invalid_answer("The Server named no address"))?;
                Ok(RuntimeResponse::ServerAddress {
                    address: answer.address.into(),
                    share_links_open: answer.share_links_open,
                })
            }
            RuntimeRequest::SetShareLinksOpen { open, .. } => {
                flow.send(&AccountPageCommand::SetShareLinksOpen(open))
                    .await?;
                Ok(RuntimeResponse::ShareLinksOpenSet)
            }
            RuntimeRequest::SendTestMail { .. } => {
                let answer = flow.send(&SendTestMail).await?;
                let outcome = answer
                    .ok_or_else(|| invalid_answer("The test mail got no answer"))?
                    .outcome;
                Ok(RuntimeResponse::TestMail { outcome })
            }
            RuntimeRequest::SetTeamImage { team_id, image, .. } => {
                require_identifier(&team_id)?;
                let image = &picture(&image)?;
                let team_id = &team_id;
                let route = TeamAdminMutationRoute::SetTeamImage { team_id, image };
                change_team(flow, route, team_id).await
            }
            RuntimeRequest::RemoveTeamImage { team_id, .. } => {
                require_identifier(&team_id)?;
                let team_id = &team_id;
                let route = TeamAdminMutationRoute::RemoveTeamImage { team_id };
                change_team(flow, route, team_id).await
            }
            RuntimeRequest::SetVaultImage {
                vault_id, image, ..
            } => {
                require_identifier(&vault_id)?;
                let image = &picture(&image)?;
                let vault_id = &vault_id;
                let route = TeamAdminMutationRoute::SetVaultImage { vault_id, image };
                change_vault(flow, route, vault_id).await
            }
            RuntimeRequest::RemoveVaultImage { vault_id, .. } => {
                require_identifier(&vault_id)?;
                let vault_id = &vault_id;
                let route = TeamAdminMutationRoute::RemoveVaultImage { vault_id };
                change_vault(flow, route, vault_id).await
            }
            RuntimeRequest::ConvertVaultType {
                vault_id,
                vault_type,
                ..
            } => {
                require_identifier(&vault_id)?;
                let route = TeamAdminMutationRoute::ConvertVaultType {
                    vault_id: &vault_id,
                    target_type: match vault_type {
                        CreateVaultType::Personal => "personal",
                        CreateVaultType::Shared => "team",
                    },
                };
                change_vault(flow, route, &vault_id).await
            }
            _ => unreachable!("only Team administration requests enter this module"),
        }
    }
}

async fn change_team(
    flow: ForegroundServerFlow<'_>,
    route: TeamAdminMutationRoute<'_>,
    team_id: &str,
) -> Result<RuntimeResponse, RuntimeError> {
    flow.send(&route).await?;
    let team_id = team_id.to_owned();
    Ok(RuntimeResponse::TeamUpdated { team_id })
}

async fn change_vault(
    flow: ForegroundServerFlow<'_>,
    route: TeamAdminMutationRoute<'_>,
    vault_id: &str,
) -> Result<RuntimeResponse, RuntimeError> {
    flow.send(&route).await?;
    let vault_id = vault_id.to_owned();
    Ok(RuntimeResponse::VaultChanged { vault_id })
}

/// The bytes of a picture file as the host sent them.
fn picture(base64: &str) -> Result<Vec<u8>, RuntimeError> {
    STANDARD
        .decode(base64)
        .ok()
        .filter(|bytes| !bytes.is_empty())
        .ok_or_else(|| invalid_input("Picture is empty or not base64"))
}

/// The current Team with its members, reusing the Team page's routes and bounded pagination.
async fn read_team_admin(
    flow: &mut ForegroundServerFlow<'_>,
) -> Result<TeamAdminData, RuntimeError> {
    let team: Option<server_contract::TeamSummaryResponse> =
        flow.read(TeamPageHttpRoute::CurrentTeam).await?;
    let Some(team) = team else {
        return Ok(TeamAdminData {
            team: None,
            members: Vec::new(),
        });
    };
    let details: server_contract::TeamDetailsResponse = flow
        .read(TeamPageHttpRoute::Details(&team.id))
        .await?
        .ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::AuthorityMissing,
                "Team details are missing",
            )
        })?;
    if details.id != team.id {
        return Err(invalid_answer("Team administration returned another Team"));
    }
    let members: Vec<server_contract::TeamMemberResponse> =
        flow.pages(&team.id, TeamPageListKind::Members).await?;
    Ok(TeamAdminData {
        team: Some(team_details(details, &flow.metadata)),
        members: team_members(&flow.expected, members),
    })
}

/// One member's access on the current Team. The Server answers 404 for a User who is not on
/// the Team, which is `AuthorityMissing` like a missing Team.
async fn read_member_access(
    flow: &mut ForegroundServerFlow<'_>,
    user_id: &str,
) -> Result<TeamMemberAccess, RuntimeError> {
    let team: server_contract::TeamSummaryResponse = flow
        .read(TeamPageHttpRoute::CurrentTeam)
        .await?
        .ok_or_else(member_missing)?;
    let access: server_contract::MemberAccessResponse = flow
        .read(TeamPageHttpRoute::MemberAccess(&team.id, user_id))
        .await?
        .ok_or_else(member_missing)?;
    member_access(user_id, access)
}

fn member_access(
    user_id: &str,
    access: server_contract::MemberAccessResponse,
) -> Result<TeamMemberAccess, RuntimeError> {
    Ok(TeamMemberAccess {
        user_id: user_id.to_owned(),
        vaults: access
            .vaults
            .into_iter()
            .map(|vault| {
                Ok(TeamMemberVaultAccess {
                    id: vault.id,
                    name: vault.name,
                    role: vault.role,
                    granted_at: vault.granted_at,
                    item_count: count(vault.item_count)?,
                })
            })
            .collect::<Result<_, RuntimeError>>()?,
        devices: access
            .devices
            .into_iter()
            .map(|device| TeamMemberDevice {
                id: device.id,
                device_name: device.device_name,
                browser_name: device.browser_name,
                os_name: device.os_name,
                masked_ip: device.masked_ip,
                last_active_at: device.last_active_at,
            })
            .collect(),
        share_links: access
            .share_links
            .into_iter()
            .map(|link| {
                Ok(TeamMemberShareLink {
                    id: link.id,
                    status: match link.status {
                        server_contract::ShareLinkStatus::Active => {
                            TeamMemberShareLinkStatus::Active
                        }
                        server_contract::ShareLinkStatus::Expired => {
                            TeamMemberShareLinkStatus::Expired
                        }
                        server_contract::ShareLinkStatus::Exhausted => {
                            TeamMemberShareLinkStatus::Exhausted
                        }
                        server_contract::ShareLinkStatus::Revoked => {
                            TeamMemberShareLinkStatus::Revoked
                        }
                    },
                    is_expired: link.is_expired,
                    allowed_email: link.allowed_email,
                    access_count: count(link.access_count)?,
                    expires_at: link.expires_at,
                })
            })
            .collect::<Result<_, RuntimeError>>()?,
        share_link_total: count(access.share_link_total)?,
        active_share_link_count: count(access.active_share_link_count)?,
    })
}

/// Commands name the Team the host showed; Core refuses one that is no longer current.
async fn require_current_team(
    flow: &mut ForegroundServerFlow<'_>,
    team_id: &str,
) -> Result<(), RuntimeError> {
    let current: Option<server_contract::TeamSummaryResponse> =
        flow.read(TeamPageHttpRoute::CurrentTeam).await?;
    if current.is_some_and(|team| team.id == team_id) {
        Ok(())
    } else {
        Err(RuntimeError::new(
            RuntimeErrorCode::AuthorityMissing,
            "The Team is not the Account's current Team",
        ))
    }
}

impl ServerCommandAttempt for TeamAdminMutationRoute<'_> {
    type Output = ();
    fn attempt<'s>(
        &'s self,
        http: &'s AuthHttpClient<'s>,
        token: &'s str,
        cancellation: RequestCancellation,
    ) -> AttemptFuture<'s, ()> {
        Box::pin(http.team_admin_mutation(token, *self, cancellation))
    }
}

struct SendTestMail;

impl ServerCommandAttempt for SendTestMail {
    type Output = server_contract::TestMailResponse;
    fn attempt<'s>(
        &'s self,
        http: &'s AuthHttpClient<'s>,
        token: &'s str,
        cancellation: RequestCancellation,
    ) -> AttemptFuture<'s, Self::Output> {
        Box::pin(http.send_test_mail(token, cancellation))
    }
}

/// A Server identifier Core places in a path or query: 1 to 128 ASCII letters, digits, `-`
/// or `_`, so it can never add a segment, a parameter or a dot-segment.
pub(super) fn require_identifier(value: &str) -> Result<(), RuntimeError> {
    if value.is_empty()
        || value.len() > MAX_IDENTIFIER_BYTES
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        return Err(invalid_input("Team administration identifier is invalid"));
    }
    Ok(())
}

/// The name as sent: surrounding whitespace removed, never blank, at most
/// `MAX_TEAM_NAME_CHARS` characters and free of control characters.
fn team_name(name: &str) -> Result<&str, RuntimeError> {
    let name = name.trim();
    if name.is_empty()
        || name.chars().count() > MAX_TEAM_NAME_CHARS
        || name.chars().any(char::is_control)
    {
        return Err(invalid_input("Team name is invalid"));
    }
    Ok(name)
}

fn count(value: i32) -> Result<u32, RuntimeError> {
    u32::try_from(value)
        .map_err(|_| invalid_answer("Team administration response has a negative count"))
}

pub(super) fn invalid_input(message: &'static str) -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::InvariantViolation, message)
}

pub(super) fn invalid_answer(message: &'static str) -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::AuthenticationUnavailable, message)
}

fn member_missing() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthorityMissing,
        "The member is not on the current Team",
    )
}

fn authentication_required() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationRequired,
        "Team administration requires an unlocked Account and Session",
    )
}
