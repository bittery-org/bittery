//! Reads the Team page from the Server. It is not stored.
use super::foreground_server::ForegroundServerFlow;
use super::give_access::vaults_here;
use super::worker::session_required;
use super::*;
use crate::{
    auth_http::{ServerList, TeamPageHttpRoute},
    platform_storage::AccountMetadataDocument,
    protocol::{
        TeamPageData, TeamPageDetails, TeamPageInvitation, TeamPageLockedAccount, TeamPageMember,
        TeamPageUser,
    },
    server_contract,
};

const UNREACHABLE: RuntimeErrorCode = RuntimeErrorCode::RetryableTransport;

impl Runtime {
    pub(super) async fn read_team_page(
        &self,
        account_id: AccountId,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let flow =
            ForegroundServerFlow::open(self, &account_id, &cancellation, UNREACHABLE).await?;
        let user: server_contract::MeResponse = flow
            .read(TeamPageHttpRoute::User)
            .await?
            .ok_or_else(session_required)?;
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
        let Some((details, members)) = flow.current_team().await? else {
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
        let manages_team = matches!(
            details.user_role,
            server_contract::TeamRole::Owner | server_contract::TeamRole::Admin
        );
        let invitations: Vec<server_contract::InvitationListResponse> = if manages_team {
            flow.pages(ServerList::Invitations(&details.id)).await?
        } else {
            Vec::new()
        };
        let locked: Vec<server_contract::LockedAccountResponse> = if manages_team {
            flow.pages(ServerList::LockedAccounts(&details.id)).await?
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
            role: item.role,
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

impl ForegroundServerFlow<'_> {
    /// The current Team with its members, unless somebody is in none.
    pub(super) async fn current_team(
        &self,
    ) -> Result<
        Option<(
            server_contract::TeamDetailsResponse,
            Vec<server_contract::TeamMemberResponse>,
        )>,
        RuntimeError,
    > {
        let team: Option<server_contract::TeamSummaryResponse> =
            self.read(TeamPageHttpRoute::CurrentTeam).await?;
        let Some(team) = team else {
            return Ok(None);
        };
        let details: Option<server_contract::TeamDetailsResponse> =
            self.read(TeamPageHttpRoute::Details(&team.id)).await?;
        let details = details.ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::AuthorityMissing,
                "Team details are missing",
            )
        })?;
        if details.id != team.id {
            return Err(RuntimeError::new(
                RuntimeErrorCode::AuthenticationUnavailable,
                "the Server described another Team",
            ));
        }
        let members = self.pages(ServerList::Members(&team.id)).await?;
        let mut details = details;
        self.http.stable_picture(&mut details.image_url);
        Ok(Some((details, members)))
    }
}

pub(super) fn team_details(
    details: server_contract::TeamDetailsResponse,
    account: &AccountMetadataDocument,
) -> TeamPageDetails {
    let mut image_url = details.image_url;
    let key = picture_key(account.door.as_ref());
    crate::server_address::account_picture(
        &mut image_url,
        &account.normalized_server_url,
        &account.routes,
        key.as_deref(),
    );
    TeamPageDetails {
        id: details.id,
        name: details.name,
        image_url,
        user_role: details.user_role,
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
        role: member.role,
        joined_at: member.joined_at,
        waiting_vaults: vaults_here(state, member.waiting_vaults),
        can_be_locked: member.can_be_locked,
    });
    members.collect()
}
