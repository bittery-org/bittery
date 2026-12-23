//! A closed authenticated foreground read for the existing Web Team page.
use super::foreground_server::{ForegroundServerErrors, ForegroundServerFlow};
use super::*;
use crate::{
    auth_http::TeamPageHttpRoute,
    protocol::{
        TeamPageData, TeamPageDetails, TeamPageInvitation, TeamPageMember, TeamPageRole,
        TeamPageUser,
    },
    server_contract,
};

const ERRORS: ForegroundServerErrors = ForegroundServerErrors {
    cancelled,
    authentication_required,
    unreachable: RuntimeErrorCode::RetryableTransport,
};

#[derive(Clone, Copy)]
pub(super) enum TeamPageListKind {
    Members,
    Invitations,
    MyInvitations,
    Vaults,
    AvailableVaultMembers,
    VaultMembers,
    DeviceSessions,
}

impl TeamPageListKind {
    pub(super) fn route<'r>(self, id: &'r str, cursor: Option<&'r str>) -> TeamPageHttpRoute<'r> {
        match self {
            Self::Members => TeamPageHttpRoute::Members(id, cursor),
            Self::Invitations => TeamPageHttpRoute::Invitations(id, cursor),
            Self::MyInvitations => TeamPageHttpRoute::MyInvitations(cursor),
            Self::Vaults => TeamPageHttpRoute::Vaults(id, cursor),
            Self::AvailableVaultMembers => TeamPageHttpRoute::AvailableVaultMembers(id, cursor),
            Self::VaultMembers => TeamPageHttpRoute::VaultMembers(id, cursor),
            Self::DeviceSessions => TeamPageHttpRoute::DeviceSessions(cursor),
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
            return flow.publish(RuntimeResponse::TeamPage {
                page: Box::new(TeamPageData {
                    user,
                    team: None,
                    members: Vec::new(),
                    invitations: Vec::new(),
                    team_management_enabled: false,
                }),
            });
        };
        let missing = |message| RuntimeError::new(RuntimeErrorCode::AuthorityMissing, message);
        let details: server_contract::TeamDetailsResponse = flow
            .read(TeamPageHttpRoute::Details(&team.id))
            .await?
            .ok_or_else(|| missing("Team details are missing"))?;
        if details.id != team.id || details.owner_id != team.owner_id {
            return Err(RuntimeError::new(
                RuntimeErrorCode::AuthenticationUnavailable,
                "Team page returned inconsistent Team authority",
            ));
        }
        let billing: server_contract::BillingEntitlementsResponse = flow
            .read(TeamPageHttpRoute::Entitlements)
            .await?
            .ok_or_else(|| missing("Team entitlements are missing"))?;
        let members: Vec<server_contract::TeamMemberResponse> =
            flow.pages(&team.id, TeamPageListKind::Members).await?;
        // An open Invitation can be cancelled without a plan, so it has to be visible.
        let can_view_invitations = matches!(
            details.user_role,
            server_contract::TeamRole::Owner | server_contract::TeamRole::Admin
        );
        let invitations: Vec<server_contract::InvitationListResponse> = if can_view_invitations {
            flow.pages(&team.id, TeamPageListKind::Invitations).await?
        } else {
            Vec::new()
        };
        let invitations = invitations.into_iter().map(|item| TeamPageInvitation {
            id: item.id,
            email: item.email,
            role: role(item.role),
            status: item.status,
            invited_by: item.invited_by,
            created_at: item.created_at,
            expires_at: item.expires_at,
        });
        let page = TeamPageData {
            user,
            team: Some(team_details(details)),
            members: members.into_iter().map(team_member).collect(),
            invitations: invitations.collect(),
            team_management_enabled: billing.entitlements.team_management,
        };
        flow.publish(RuntimeResponse::TeamPage {
            page: Box::new(page),
        })
    }

    pub(super) fn require_team_page_scope(
        &self,
        expected: &AccountState,
        cancellation: &RequestCancellation,
    ) -> Result<(), RuntimeError> {
        self.ensure_open()?;
        if cancellation.is_cancelled()
            || self.account_access_retirement_is_pending(&expected.account_id)
            || self.account_teardown_is_pending(&expected.account_id)
        {
            return Err(cancelled());
        }
        let current = self.require_snapshot(&expected.account_id)?;
        if current.incarnation != expected.incarnation || current.lock_epoch != expected.lock_epoch
        {
            return Err(cancelled());
        }
        if !self.generation_is_preparation_eligible(&current) {
            return Err(authentication_required());
        }
        Ok(())
    }
}

pub(super) fn team_details(details: server_contract::TeamDetailsResponse) -> TeamPageDetails {
    TeamPageDetails {
        id: details.id,
        name: details.name,
        image_url: details.image_url,
        owner_id: details.owner_id,
        owner_name: details.owner_name,
        user_role: role(details.user_role),
        member_count: details.member_count,
        member_limit: details.member_limit,
        created_at: details.created_at,
        updated_at: details.updated_at,
    }
}

pub(super) fn team_member(item: server_contract::TeamMemberResponse) -> TeamPageMember {
    TeamPageMember {
        user_id: item.user_id,
        name: item.name,
        email: item.email,
        role: role(item.role),
        joined_at: item.joined_at,
        skipped_vaults: item.skipped_vaults,
    }
}

pub(super) fn role(role: server_contract::TeamRole) -> TeamPageRole {
    match role {
        server_contract::TeamRole::Owner => TeamPageRole::Owner,
        server_contract::TeamRole::Admin => TeamPageRole::Admin,
        server_contract::TeamRole::Member => TeamPageRole::Member,
    }
}
fn cancelled() -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::Cancelled, "Team page read cancelled")
}
fn authentication_required() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationRequired,
        "Team page requires an unlocked Account and Session",
    )
}
