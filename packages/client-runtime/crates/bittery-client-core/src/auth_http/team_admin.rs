//! Fixed Team administration routes: the audit-log query Core builds from typed filters, and
//! closed online commands on a Team or a Vault. Each command sets one value (a name, a role, a
//! picture, a type) or removes one, so a request refused with 401 was never executed and may be
//! sent again after one renewal.
use super::success_command::{SuccessCommand, SuccessCommandWording, MERGE_PATCH};
use super::*;
use crate::server_contract::{
    AddVaultMemberBody, RequestedVaultRequest, TeamRole, TestMailResponse, VaultRole,
};

const TEAM_ADMIN_MUTATION_RESPONSE_BYTES: u32 = 64 * 1024;

const TEAM_ADMIN_WORDING: SuccessCommandWording = SuccessCommandWording {
    invalid: "Team administration response is invalid",
    not_applied: "Team administration change was not applied",
    refused: "Team administration request was refused",
    cancelled: "Team administration request was cancelled",
    unreachable: "Team administration needs a connection to the Server",
    too_large: "Team administration answer was too large",
};

/// Validated audit filters. Every value was checked by Core; `None` sends no parameter.
#[derive(Clone, Copy)]
pub(crate) struct AuditEventsFilter<'a> {
    pub action_group: &'static str,
    pub result: &'static str,
    pub actor_user_id: Option<&'a str>,
    pub search: Option<&'a str>,
    pub from: Option<&'a str>,
    pub to: Option<&'a str>,
}

#[derive(Clone, Copy)]
pub(crate) enum TeamAdminMutationRoute<'a> {
    UpdateTeam {
        team_id: &'a str,
        name: &'a str,
    },
    UpdateVaultMemberRole {
        vault_id: &'a str,
        user_id: &'a str,
        role: &'a VaultRole,
    },
    UpdateTeamMemberRole {
        team_id: &'a str,
        user_id: &'a str,
        role: &'a TeamRole,
    },
    AddVaultMember {
        vault_id: &'a str,
        user_id: &'a str,
        body: &'a AddVaultMemberBody,
    },
    DismissWaitingVault {
        vault_id: &'a str,
        user_id: &'a str,
    },
    UnlockAccount {
        team_id: &'a str,
        user_id: &'a str,
    },
    HideFormerMember {
        vault_id: &'a str,
        user_id: &'a str,
    },
    SetInvitationVaults {
        team_id: &'a str,
        invitation_id: &'a str,
        vaults: &'a [RequestedVaultRequest],
    },
    SetTeamImage {
        team_id: &'a str,
        image: &'a [u8],
    },
    RemoveTeamImage {
        team_id: &'a str,
    },
    SetVaultImage {
        vault_id: &'a str,
        image: &'a [u8],
    },
    RemoveVaultImage {
        vault_id: &'a str,
    },
    ConvertVaultType {
        vault_id: &'a str,
        target_type: &'static str,
    },
}

/// The Server reads the type of a picture from its bytes.
const PICTURE: &str = "application/octet-stream";

impl AuthHttpClient<'_> {
    /// `GET /api/v1/audit-events` with the page size and filters as query parameters; the
    /// caller appends the Server-minted cursor.
    pub(crate) fn audit_events_url(
        &self,
        filter: AuditEventsFilter<'_>,
        limit: u32,
    ) -> Result<Url, RuntimeError> {
        let mut url = self.endpoint(&["api", "v1", "audit-events"])?;
        {
            let mut query = url.query_pairs_mut();
            query.append_pair("limit", &limit.to_string());
            query.append_pair("actionGroup", filter.action_group);
            query.append_pair("result", filter.result);
            for (name, value) in [
                ("actorUserId", filter.actor_user_id),
                ("search", filter.search),
                ("from", filter.from),
                ("to", filter.to),
            ] {
                if let Some(value) = value {
                    query.append_pair(name, value);
                }
            }
        }
        Ok(url)
    }

    /// Sends one closed Team administration command over the shared success-command
    /// transport. An unreachable Server is `ConnectionRequired`: the command is never queued.
    pub(crate) async fn team_admin_mutation(
        &self,
        token: &str,
        route: TeamAdminMutationRoute<'_>,
        cancellation: RequestCancellation,
    ) -> Result<TeamPageHttpAnswer<()>, RuntimeError> {
        let (method, url, body) = match route {
            TeamAdminMutationRoute::UpdateTeam { team_id, name } => (
                HttpMethod::Patch,
                self.endpoint(&["api", "v1", "teams", team_id])?,
                Some((
                    MERGE_PATCH,
                    json_body(&serde_json::json!({ "name": name }))?,
                )),
            ),
            TeamAdminMutationRoute::UpdateVaultMemberRole {
                vault_id,
                user_id,
                role,
            } => (
                HttpMethod::Patch,
                self.endpoint(&["api", "v1", "vaults", vault_id, "members", user_id])?,
                Some((
                    MERGE_PATCH,
                    json_body(&serde_json::json!({ "role": role }))?,
                )),
            ),
            TeamAdminMutationRoute::UpdateTeamMemberRole {
                team_id,
                user_id,
                role,
            } => (
                HttpMethod::Patch,
                self.endpoint(&["api", "v1", "teams", team_id, "members", user_id])?,
                Some((
                    MERGE_PATCH,
                    json_body(&serde_json::json!({ "role": role }))?,
                )),
            ),
            TeamAdminMutationRoute::AddVaultMember {
                vault_id,
                user_id,
                body,
            } => (
                HttpMethod::Put,
                self.endpoint(&["api", "v1", "vaults", vault_id, "members", user_id])?,
                Some(("application/json", json_body(&serde_json::json!(body))?)),
            ),
            TeamAdminMutationRoute::DismissWaitingVault { vault_id, user_id } => (
                HttpMethod::Delete,
                self.endpoint(&["api", "v1", "vaults", vault_id, "waiting-members", user_id])?,
                None,
            ),
            TeamAdminMutationRoute::UnlockAccount { team_id, user_id } => (
                HttpMethod::Delete,
                self.endpoint(&["api", "v1", "teams", team_id, "locked-accounts", user_id])?,
                None,
            ),
            TeamAdminMutationRoute::HideFormerMember { vault_id, user_id } => (
                HttpMethod::Delete,
                self.endpoint(&["api", "v1", "vaults", vault_id, "former-members", user_id])?,
                None,
            ),
            TeamAdminMutationRoute::SetInvitationVaults {
                team_id,
                invitation_id,
                vaults,
            } => (
                HttpMethod::Put,
                self.endpoint(&[
                    "api",
                    "v1",
                    "teams",
                    team_id,
                    "invitations",
                    invitation_id,
                    "vaults",
                ])?,
                Some((
                    "application/json",
                    json_body(&serde_json::json!({ "vaults": vaults }))?,
                )),
            ),
            TeamAdminMutationRoute::SetTeamImage { team_id, image } => (
                HttpMethod::Put,
                self.endpoint(&["api", "v1", "teams", team_id, "image"])?,
                Some((PICTURE, image.to_vec())),
            ),
            TeamAdminMutationRoute::RemoveTeamImage { team_id } => (
                HttpMethod::Delete,
                self.endpoint(&["api", "v1", "teams", team_id, "image"])?,
                None,
            ),
            TeamAdminMutationRoute::SetVaultImage { vault_id, image } => (
                HttpMethod::Put,
                self.endpoint(&["api", "v1", "vaults", vault_id, "image"])?,
                Some((PICTURE, image.to_vec())),
            ),
            TeamAdminMutationRoute::RemoveVaultImage { vault_id } => (
                HttpMethod::Delete,
                self.endpoint(&["api", "v1", "vaults", vault_id, "image"])?,
                None,
            ),
            TeamAdminMutationRoute::ConvertVaultType {
                vault_id,
                target_type,
            } => (
                HttpMethod::Post,
                self.endpoint(&["api", "v1", "vaults", vault_id, "type-conversions"])?,
                Some((
                    "application/json",
                    json_body(&serde_json::json!({ "targetType": target_type }))?,
                )),
            ),
        };
        let command = SuccessCommand {
            method,
            url,
            body,
            response_bytes: TEAM_ADMIN_MUTATION_RESPONSE_BYTES,
            wording: &TEAM_ADMIN_WORDING,
        };
        self.success_command(token, &command, cancellation).await
    }

    /// Asks the Server for a mail to the admin's own address.
    pub(crate) async fn send_test_mail(
        &self,
        token: &str,
        cancellation: RequestCancellation,
    ) -> Result<TeamPageHttpAnswer<TestMailResponse>, RuntimeError> {
        let command = SuccessCommand {
            method: HttpMethod::Post,
            url: self.endpoint(&["api", "v1", "test-mails"])?,
            body: None,
            response_bytes: TEAM_ADMIN_MUTATION_RESPONSE_BYTES,
            wording: &TEAM_ADMIN_WORDING,
        };
        self.answered_command(token, &command, cancellation).await
    }
}

fn json_body(value: &serde_json::Value) -> Result<Vec<u8>, RuntimeError> {
    serde_json::to_vec(value).map_err(|_| {
        RuntimeError::new(
            RuntimeErrorCode::InvariantViolation,
            "Team administration body is invalid",
        )
    })
}
