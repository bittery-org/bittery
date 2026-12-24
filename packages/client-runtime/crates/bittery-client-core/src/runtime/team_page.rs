//! A closed authenticated foreground read for the existing Web Team page.
use super::foreground_server::{ForegroundServerErrors, ForegroundServerFlow};
use super::give_access::vaults_here;
use super::*;
use crate::{
    auth_http::TeamPageHttpRoute,
    platform_storage::AccountMetadataDocument,
    protocol::{
        TeamPageData, TeamPageDetails, TeamPageInvitation, TeamPageLockedAccount, TeamPageMember,
        TeamPageRole, TeamPageUser,
    },
    server_contract,
};

const ERRORS: ForegroundServerErrors = ForegroundServerErrors {
    authentication_required,
    unreachable: RuntimeErrorCode::RetryableTransport,
};

#[derive(Clone, Copy)]
pub(super) enum TeamPageListKind {
    Members,
    Invitations,
    LockedAccounts,
    MyInvitations,
    DeviceSessions,
    OwnShareLinks,
}

impl TeamPageListKind {
    pub(super) fn route<'r>(self, id: &'r str, cursor: Option<&'r str>) -> TeamPageHttpRoute<'r> {
        match self {
            Self::Members => TeamPageHttpRoute::Members(id, cursor),
            Self::Invitations => TeamPageHttpRoute::Invitations(id, cursor),
            Self::LockedAccounts => TeamPageHttpRoute::LockedAccounts(id, cursor),
            Self::MyInvitations => TeamPageHttpRoute::MyInvitations(cursor),
            Self::DeviceSessions => TeamPageHttpRoute::DeviceSessions(cursor),
            Self::OwnShareLinks => TeamPageHttpRoute::OwnShareLinks(cursor),
        }
    }
}

impl Runtime {
    pub(super) async fn read_team_page(
        &self,
        account_id: AccountId,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let flow = ForegroundServerFlow::open(self, &account_id, &cancellation, ERRORS).await?;
        let user: server_contract::MeResponse = flow
            .read(TeamPageHttpRoute::User)
            .await?
            .ok_or_else(authentication_required)?;
        if user.id != flow.expected.user_id {
            return Err(RuntimeError::new(
                RuntimeErrorCode::AuthenticationUnavailable,
                "Team page returned another User",
            ));
        }
        let user = TeamPageUser {
            id: user.id,
            name: user.name,
            email: user.email,
        };
        let team: Option<server_contract::TeamSummaryResponse> =
            flow.read(TeamPageHttpRoute::CurrentTeam).await?;
        let Some(team) = team else {
            return Ok(RuntimeResponse::TeamPage {
                page: Box::new(TeamPageData {
                    user,
                    team: None,
                    members: Vec::new(),
                    invitations: Vec::new(),
                    locked_accounts: Vec::new(),
                }),
            });
        };
        let missing = |message| RuntimeError::new(RuntimeErrorCode::AuthorityMissing, message);
        let details: server_contract::TeamDetailsResponse = flow
            .read(TeamPageHttpRoute::Details(&team.id))
            .await?
            .ok_or_else(|| missing("Team details are missing"))?;
        if details.id != team.id {
            return Err(RuntimeError::new(
                RuntimeErrorCode::AuthenticationUnavailable,
                "Team page returned another Team",
            ));
        }
        let members: Vec<server_contract::TeamMemberResponse> =
            flow.pages(&team.id, TeamPageListKind::Members).await?;
        let manages_team = matches!(
            details.user_role,
            server_contract::TeamRole::Owner | server_contract::TeamRole::Admin
        );
        let invitations: Vec<server_contract::InvitationListResponse> = if manages_team {
            flow.pages(&team.id, TeamPageListKind::Invitations).await?
        } else {
            Vec::new()
        };
        let locked: Vec<server_contract::LockedAccountResponse> = if manages_team {
            flow.pages(&team.id, TeamPageListKind::LockedAccounts)
                .await?
        } else {
            Vec::new()
        };
        let locked = locked.into_iter().map(|it| TeamPageLockedAccount {
            user_id: it.user_id,
            name: it.name,
            email: it.email,
            locked_by: it.locked_by,
            locked_at: it.locked_at,
        });
        let invitations = invitations.into_iter().map(|item| TeamPageInvitation {
            id: item.id,
            email: item.email,
            role: role(item.role),
            status: item.status,
            invited_by: item.invited_by,
            created_at: item.created_at,
            expires_at: item.expires_at,
            vaults: vaults_here(&flow.expected, item.requested_vaults),
        });
        let page = TeamPageData {
            user,
            team: Some(team_details(details, &flow.metadata)),
            members: team_members(&flow.expected, members),
            invitations: invitations.collect(),
            locked_accounts: locked.collect(),
        };
        Ok(RuntimeResponse::TeamPage {
            page: Box::new(page),
        })
    }
}

pub(super) fn team_details(
    details: server_contract::TeamDetailsResponse,
    account: &AccountMetadataDocument,
) -> TeamPageDetails {
    let mut image_url = details.image_url;
    let key = picture_key(account.door.as_ref());
    open_picture(
        &mut image_url,
        &account.normalized_server_url,
        key.as_deref(),
    );
    TeamPageDetails {
        id: details.id,
        name: details.name,
        image_url,
        owner_id: details.owner_id,
        owner_name: details.owner_name,
        user_role: role(details.user_role),
        member_count: details.member_count,
        created_at: details.created_at,
        updated_at: details.updated_at,
        waiting_vault_count: details.waiting_vault_count.unsigned_abs(),
        invited_by: details.invited_by,
    }
}

pub(super) fn team_members(
    state: &AccountState,
    members: Vec<server_contract::TeamMemberResponse>,
) -> Vec<TeamPageMember> {
    let members = members.into_iter().map(|member| TeamPageMember {
        user_id: member.user_id,
        name: member.name,
        email: member.email,
        role: role(member.role),
        joined_at: member.joined_at,
        waiting_vaults: vaults_here(state, member.waiting_vaults),
        can_be_locked: member.can_be_locked,
    });
    members.collect()
}

pub(super) fn role(role: server_contract::TeamRole) -> TeamPageRole {
    match role {
        server_contract::TeamRole::Owner => TeamPageRole::Owner,
        server_contract::TeamRole::Admin => TeamPageRole::Admin,
        server_contract::TeamRole::Member => TeamPageRole::Member,
    }
}
fn authentication_required() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationRequired,
        "Team page requires an unlocked Account and Session",
    )
}
