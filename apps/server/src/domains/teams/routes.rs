use axum::{
    extract::{DefaultBodyLimit, Path, State},
    http::HeaderMap,
    Json,
};
use serde::Serialize;
use utoipa::{IntoResponses, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
    app::NotifySyncExt,
    db::enums::{InvitationStatus, TeamRole, VaultRole},
    AppState,
};

use crate::domains::auth::email::TestMailOutcome;
use crate::domains::teams::{
    self as team,
    admin::{
        access::{self, MemberAccessInput},
        test_mail,
    },
    invitation_handlers, member_handlers,
    shape::{
        member_access_shape, member_device_shape, member_share_link_shape,
        member_vault_access_shape, team_details_shape, team_summary_shape,
    },
    RequestedVault,
};

use crate::http::{
    dto::{
        request_dto, response_dto, CursorPage, DecimalString, PageRequest, PatchField,
        ProblemDetails, SuccessResponse,
    },
    error::ApiError,
    error_code::ErrorCode,
    extractors::{ApiJson, ApiMergePatch, ApiPicture, AuthenticatedRequest},
    one_time_secret,
    openapi::ORDINARY_API_BODY_LIMIT_BYTES,
    pagination::{page_values, ApiPageQuery, CursorContext},
};

const TEAM_IMAGE_LIMIT_BYTES: usize = 5 * 1024 * 1024;

request_dto!(UpdateTeamRequest {
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    name: PatchField<String>,
});
request_dto!(PendingVaultKeyRequest {
    vault_id: String,
    #[schema(max_length = 65536)]
    encrypted_vault_key: String,
    #[schema(minimum = 1)]
    vault_key_version: i32,
});
request_dto!(RequestedVaultRequest {
    vault_id: String,
    role: VaultRole,
});
request_dto!(SetInvitationVaultsRequest {
    #[schema(max_items = 500)]
    vaults: Vec<RequestedVaultRequest>,
});
request_dto!(UpdateTeamMemberRoleRequest { role: TeamRole });
request_dto!(SendInvitationRequest {
    email: String,
    #[serde(default = "default_member_role")]
    role: TeamRole,
    #[schema(max_items = 100)]
    pending_vault_keys: Option<Vec<PendingVaultKeyRequest>>,
    /// Vaults that the person shall get. They wait after joining until a manager gives access.
    #[schema(max_items = 500)]
    requested_vaults: Option<Vec<RequestedVaultRequest>>,
});
team_summary_shape!(wire_struct {
    #[derive(Debug, Serialize, ToSchema)]
    #[serde(rename_all = "camelCase")]
    struct TeamSummaryResponse
}, count = DecimalString);
team_summary_shape!(shape_from {
    team::TeamSummaryResponse => TeamSummaryResponse
}, count = DecimalString);

team_details_shape!(wire_struct {
    #[derive(Debug, Serialize, ToSchema)]
    #[serde(rename_all = "camelCase")]
    struct TeamDetailsResponse
}, count = DecimalString);
team_details_shape!(shape_from {
    team::TeamDetailsResponse => TeamDetailsResponse
}, count = DecimalString);
response_dto!(TeamVaultResponse from team::TeamVaultResponse {
    id: String,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(max_length = 65536)]
    encrypted_vault_key: Option<String>,
});
response_dto!(TeamMemberResponse from team::TeamMemberResponse {
    user_id: String,
    name: String,
    email: String,
    role: TeamRole,
    joined_at: String,
    /// Vaults that this person shall get, of those that the caller manages.
    waiting_vaults: Vec<RequestedVault>,
});
response_dto!(InvitationDetailsResponse from team::TeamInvitationDetailsResponse {
    id: String,
    email: String,
    team_id: String,
    team_name: String,
    role: TeamRole,
    status: InvitationStatus,
    invited_by_name: String,
    expires_at: String,
    created_at: String,
});
response_dto!(PendingInvitationResponse from team::PendingTeamInvitationResponse {
    id: String,
    team_id: String,
    team_name: String,
    role: TeamRole,
    invited_by: String,
    expires_at: String,
});
response_dto!(InvitationListResponse from invitation_handlers::TeamInvitationListEntry {
    id: String,
    email: String,
    role: TeamRole,
    status: InvitationStatus,
    invited_by: String,
    created_at: String,
    expires_at: String,
    /// Of the Vaults that the Invitation asks for, those that the caller manages.
    requested_vaults: Vec<RequestedVault>,
});
response_dto!(SendInvitationResponse from team::SendInvitationResponse {
    invitation_id: String,
    token: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    /// Only for somebody who can join now, because the sender wraps Vault keys for them.
    existing_user_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    existing_user_public_key: Option<String>,
});
response_dto!(ResendInvitationResponse from team::ResendInvitationResponse {
    invitation_id: String,
    token: String,
});
response_dto!(TestMailResponse {
    outcome: TestMailOutcome,
});
response_dto!(AcceptInvitationResponse from team::AcceptInvitationResponse {
    team_id: String,
    team_name: String,
});

member_vault_access_shape!(wire_struct {
    #[derive(Debug, Serialize, ToSchema)]
    #[serde(rename_all = "camelCase")]
    struct MemberVaultAccessResponse
});
member_vault_access_shape!(shape_from { access::MemberVaultAccess => MemberVaultAccessResponse });

member_device_shape!(wire_struct {
    #[derive(Debug, Serialize, ToSchema)]
    #[serde(rename_all = "camelCase")]
    struct MemberDeviceResponse
});
member_device_shape!(shape_from { access::MemberDevice => MemberDeviceResponse });

member_share_link_shape!(wire_struct {
    #[derive(Debug, Serialize, ToSchema)]
    #[serde(rename_all = "camelCase")]
    struct MemberShareLinkResponse
});
member_share_link_shape!(shape_from { access::MemberShareLink => MemberShareLinkResponse });

member_access_shape!(wire_struct {
    #[derive(Debug, Serialize, ToSchema)]
    #[serde(rename_all = "camelCase")]
    struct MemberAccessResponse
});
member_access_shape!(shape_from { access::MemberAccessResponse => MemberAccessResponse });

#[derive(IntoResponses)]
#[allow(dead_code)]
enum TeamErrorResponses {
    #[response(
        status = 400,
        description = "Bad request",
        content_type = "application/problem+json"
    )]
    BadRequest(ProblemDetails),
    #[response(
        status = 401,
        description = "Authentication required",
        content_type = "application/problem+json"
    )]
    Unauthorized(ProblemDetails),
    #[response(
        status = 403,
        description = "Forbidden",
        content_type = "application/problem+json"
    )]
    Forbidden(ProblemDetails),
    #[response(
        status = 404,
        description = "Not found",
        content_type = "application/problem+json"
    )]
    NotFound(ProblemDetails),
    #[response(
        status = 415,
        description = "Unsupported media type",
        content_type = "application/problem+json"
    )]
    UnsupportedMediaType(ProblemDetails),
    #[response(
        status = 409,
        description = "Conflict",
        content_type = "application/problem+json"
    )]
    Conflict(ProblemDetails),
    #[response(
        status = 429,
        description = "Rate limited",
        content_type = "application/problem+json",
        headers(("Retry-After" = String, description = "Seconds before retrying"))
    )]
    RateLimited(ProblemDetails),
    #[response(
        status = 500,
        description = "Internal error",
        content_type = "application/problem+json"
    )]
    Internal(ProblemDetails),
}

fn default_member_role() -> TeamRole {
    TeamRole::Member
}

#[utoipa::path(get, path = "/teams/current", operation_id = "getCurrentTeam", tag = "teams", responses((status = 200, body = TeamSummaryResponse), TeamErrorResponses))]
async fn current_team(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
) -> Result<Json<TeamSummaryResponse>, ApiError> {
    Ok(Json(
        team::list_teams(
            &state.db_pool,
            state.object_storage.as_ref(),
            &request.session.user_id,
        )
        .await?
        .into(),
    ))
}

#[utoipa::path(get, path = "/teams/{teamId}", operation_id = "getTeam", tag = "teams", params(("teamId" = String, Path)), responses((status = 200, body = TeamDetailsResponse), TeamErrorResponses))]
async fn get_team(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    Path(team_id): Path<String>,
) -> Result<Json<TeamDetailsResponse>, ApiError> {
    Ok(Json(
        team::get_team(
            &state.db_pool,
            state.object_storage.as_ref(),
            &request.session.user_id,
            team::TeamIdInput { team_id },
        )
        .await?
        .into(),
    ))
}

#[utoipa::path(get, path = "/teams/{teamId}/vaults", operation_id = "listTeamVaults", tag = "teams", params(("teamId" = String, Path), PageRequest), responses((status = 200, body = CursorPage<TeamVaultResponse>), TeamErrorResponses))]
async fn list_team_vaults(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    Path(team_id): Path<String>,
    ApiPageQuery(page): ApiPageQuery,
) -> Result<Json<CursorPage<TeamVaultResponse>>, ApiError> {
    let values: Vec<TeamVaultResponse> = team::get_team_vaults(
        &state.db_pool,
        &request.session.user_id,
        team::TeamIdInput {
            team_id: team_id.clone(),
        },
    )
    .await?
    .into_iter()
    .map(Into::into)
    .collect();
    Ok(Json(page_values(
        values,
        &page,
        CursorContext::new(
            &request.session.user_id,
            "team-vaults",
            &team_id,
            &state.config.auth.jwt_secret,
        ),
        |vault| vault.id.clone(),
    )?))
}

#[utoipa::path(patch, path = "/teams/{teamId}", operation_id = "updateTeam", tag = "teams", params(("teamId" = String, Path)), request_body(content = UpdateTeamRequest, content_type = "application/merge-patch+json"), responses((status = 200, body = SuccessResponse), TeamErrorResponses))]
async fn update_team(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    Path(team_id): Path<String>,
    ApiMergePatch(body): ApiMergePatch<UpdateTeamRequest>,
) -> Result<Json<SuccessResponse>, ApiError> {
    let name = match body.name {
        PatchField::Missing => None,
        PatchField::Value(value) => Some(value),
        PatchField::Null => {
            return Err(ApiError::bad_request(
                ErrorCode::FieldCannotBeCleared,
                "/name cannot be null.",
            ))
        }
    };
    Ok(Json(
        team::update_team(
            &state.db_pool,
            &request.session.user_id,
            team::UpdateTeamInput { team_id, name },
        )
        .await?
        .into(),
    ))
}

#[utoipa::path(put, path = "/teams/{teamId}/image", operation_id = "setTeamImage", tag = "teams", params(("teamId" = String, Path)), request_body(description = "A JPEG, PNG, WebP, GIF or AVIF picture of at most 5 MiB", content(("application/octet-stream"))), responses((status = 200, body = SuccessResponse), (status = 413, description = "Picture too large", body = ProblemDetails, content_type = "application/problem+json"), TeamErrorResponses))]
async fn set_image(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    Path(team_id): Path<String>,
    ApiPicture(picture): ApiPicture<TEAM_IMAGE_LIMIT_BYTES>,
) -> Result<Json<SuccessResponse>, ApiError> {
    Ok(Json(
        team::set_team_image(
            &state.db_pool,
            state.object_storage.as_ref(),
            &request.session.user_id,
            &team_id,
            picture,
        )
        .await?
        .into(),
    ))
}

#[utoipa::path(delete, path = "/teams/{teamId}/image", operation_id = "removeTeamImage", tag = "teams", params(("teamId" = String, Path)), responses((status = 200, body = SuccessResponse), TeamErrorResponses))]
async fn remove_image(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    Path(team_id): Path<String>,
) -> Result<Json<SuccessResponse>, ApiError> {
    Ok(Json(
        team::remove_team_image(&state.db_pool, &request.session.user_id, &team_id)
            .await?
            .into(),
    ))
}

/// The Vaults that others still use. Each of them is due for a new key.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
struct RemoveTeamMemberResponse {
    shared_vault_ids: Vec<String>,
}

#[utoipa::path(delete, path = "/teams/{teamId}/members/{userId}", operation_id = "removeTeamMember", description = "Ends a Team membership and the member's Sessions. Removing yourself is leaving the Team.", tag = "teams", params(("teamId" = String, Path), ("userId" = String, Path)), responses((status = 200, body = RemoveTeamMemberResponse), TeamErrorResponses))]
async fn remove_member(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    Path((team_id, user_id)): Path<(String, String)>,
) -> Result<Json<RemoveTeamMemberResponse>, ApiError> {
    let shared_vault_ids = team::remove_team_member(
        &state.db_pool,
        &request.session.user_id,
        team::RemoveTeamMemberInput {
            team_id,
            user_id: user_id.clone(),
            client_id: request.effective_client_id(),
        },
    )
    .await
    .notify_sync(&state)?;
    state.notify_sessions_ended(&user_id);
    Ok(Json(RemoveTeamMemberResponse { shared_vault_ids }))
}

#[utoipa::path(get, path = "/public/team-invitations/{token}", operation_id = "getTeamInvitation", tag = "team-invitations", params(("token" = String, Path)), responses((status = 200, body = InvitationDetailsResponse), TeamErrorResponses))]
async fn invitation_by_token(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<Json<InvitationDetailsResponse>, ApiError> {
    Ok(Json(
        team::get_invitation_by_token(&state.db_pool, team::TokenInput { token })
            .await?
            .into(),
    ))
}

#[utoipa::path(get, path = "/users/me/team-invitations", operation_id = "listMyTeamInvitations", tag = "team-invitations", params(PageRequest), responses((status = 200, body = CursorPage<PendingInvitationResponse>), TeamErrorResponses))]
async fn pending_invitations(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    ApiPageQuery(page): ApiPageQuery,
) -> Result<Json<CursorPage<PendingInvitationResponse>>, ApiError> {
    let values: Vec<PendingInvitationResponse> =
        team::get_pending_invitations(&state.db_pool, &request.session.user_id)
            .await?
            .into_iter()
            .map(Into::into)
            .collect();
    Ok(Json(page_values(
        values,
        &page,
        CursorContext::new(
            &request.session.user_id,
            "pending-invitations",
            "",
            &state.config.auth.jwt_secret,
        ),
        |invitation| invitation.id.clone(),
    )?))
}

#[utoipa::path(get, path = "/teams/{teamId}/invitations", operation_id = "listTeamInvitations", tag = "team-invitations", params(("teamId" = String, Path), PageRequest), responses((status = 200, body = CursorPage<InvitationListResponse>), TeamErrorResponses))]
async fn list_invitations(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    Path(team_id): Path<String>,
    ApiPageQuery(page): ApiPageQuery,
) -> Result<Json<CursorPage<InvitationListResponse>>, ApiError> {
    let values: Vec<InvitationListResponse> = invitation_handlers::list_team_invitations(
        &state.db_pool,
        &request.session.user_id,
        team::TeamIdInput {
            team_id: team_id.clone(),
        },
    )
    .await?
    .into_iter()
    .map(Into::into)
    .collect();
    Ok(Json(page_values(
        values,
        &page,
        CursorContext::new(
            &request.session.user_id,
            "team-invitations",
            &team_id,
            &state.config.auth.jwt_secret,
        ),
        |invitation| invitation.id.clone(),
    )?))
}

#[utoipa::path(post, path = "/teams/{teamId}/invitations", operation_id = "sendTeamInvitation", tag = "team-invitations", params(("teamId" = String, Path), ("Idempotency-Key" = Option<String>, Header, description = "Not accepted because this operation returns a one-time secret")), request_body = SendInvitationRequest, responses((status = 200, body = SendInvitationResponse), (status = 422, description = "Idempotency is not allowed for one-time-secret responses", body = ProblemDetails, content_type = "application/problem+json"), TeamErrorResponses))]
async fn send_invitation(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    headers: HeaderMap,
    Path(team_id): Path<String>,
    ApiJson(body): ApiJson<SendInvitationRequest>,
) -> Result<Json<SendInvitationResponse>, ApiError> {
    one_time_secret::reject_one_time_secret(&headers)?;
    let pending_vault_keys = body.pending_vault_keys.map(|entries| {
        entries
            .into_iter()
            .map(|entry| team::PendingVaultKeyEntry {
                vault_id: entry.vault_id,
                encrypted_vault_key: entry.encrypted_vault_key,
                vault_key_version: entry.vault_key_version,
            })
            .collect()
    });
    Ok(Json(
        team::send_invitation(
            &state.db_pool,
            &request.session.user_id,
            team::SendInvitationInput {
                team_id,
                email: body.email,
                role: body.role,
                pending_vault_keys,
                requested_vaults: requested_vaults(body.requested_vaults.unwrap_or_default()),
            },
        )
        .await?
        .into(),
    ))
}

fn requested_vaults(vaults: Vec<RequestedVaultRequest>) -> Vec<(String, VaultRole)> {
    vaults
        .into_iter()
        .map(|vault| (vault.vault_id, vault.role))
        .collect()
}

#[utoipa::path(put, path = "/teams/{teamId}/invitations/{invitationId}/vaults", operation_id = "setTeamInvitationVaults", description = "Replaces the Vaults that an open Invitation asks for, of those that the caller manages.", tag = "team-invitations", params(("teamId" = String, Path), ("invitationId" = String, Path)), request_body = SetInvitationVaultsRequest, responses((status = 200, body = SuccessResponse), (status = 422, description = "Invalid request body", body = ProblemDetails, content_type = "application/problem+json"), TeamErrorResponses))]
async fn set_invitation_vaults(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    Path((team_id, invitation_id)): Path<(String, String)>,
    ApiJson(body): ApiJson<SetInvitationVaultsRequest>,
) -> Result<Json<SuccessResponse>, ApiError> {
    Ok(Json(
        team::set_invitation_vaults(
            &state.db_pool,
            &request.session.user_id,
            team::SetInvitationVaultsInput {
                invitation: team::ManagedInvitationInput {
                    team_id,
                    invitation_id,
                },
                vaults: requested_vaults(body.vaults),
            },
        )
        .await?
        .into(),
    ))
}

#[utoipa::path(post, path = "/public/team-invitations/{token}/accept", operation_id = "acceptTeamInvitation", tag = "team-invitations", params(("token" = String, Path)), responses((status = 200, body = AcceptInvitationResponse), TeamErrorResponses))]
async fn accept_invitation(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    Path(token): Path<String>,
) -> Result<Json<AcceptInvitationResponse>, ApiError> {
    Ok(Json(
        team::accept_invitation(
            &state.db_pool,
            &request.session.user_id,
            team::TokenInput { token },
        )
        .await
        .notify_sync(&state)?
        .into(),
    ))
}

#[utoipa::path(post, path = "/users/me/team-invitations/{invitationId}/accept", operation_id = "acceptTeamInvitationById", tag = "team-invitations", params(("invitationId" = String, Path)), responses((status = 200, body = AcceptInvitationResponse), TeamErrorResponses))]
async fn accept_invitation_by_id(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    Path(invitation_id): Path<String>,
) -> Result<Json<AcceptInvitationResponse>, ApiError> {
    Ok(Json(
        team::accept_invitation_by_id(
            &state.db_pool,
            &request.session.user_id,
            team::InvitationIdInput { invitation_id },
        )
        .await
        .notify_sync(&state)?
        .into(),
    ))
}

#[utoipa::path(post, path = "/public/team-invitations/{token}/decline", operation_id = "declineTeamInvitation", tag = "team-invitations", params(("token" = String, Path)), responses((status = 200, body = SuccessResponse), TeamErrorResponses))]
async fn decline_invitation(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    Path(token): Path<String>,
) -> Result<Json<SuccessResponse>, ApiError> {
    Ok(Json(
        team::decline_invitation(
            &state.db_pool,
            &request.session.user_id,
            team::TokenInput { token },
        )
        .await?
        .into(),
    ))
}

#[utoipa::path(post, path = "/users/me/team-invitations/{invitationId}/decline", operation_id = "declineTeamInvitationById", tag = "team-invitations", params(("invitationId" = String, Path)), responses((status = 200, body = SuccessResponse), TeamErrorResponses))]
async fn decline_invitation_by_id(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    Path(invitation_id): Path<String>,
) -> Result<Json<SuccessResponse>, ApiError> {
    Ok(Json(
        team::decline_invitation_by_id(
            &state.db_pool,
            &request.session.user_id,
            team::InvitationIdInput { invitation_id },
        )
        .await?
        .into(),
    ))
}

#[utoipa::path(delete, path = "/teams/{teamId}/invitations/{invitationId}", operation_id = "cancelTeamInvitation", tag = "team-invitations", params(("teamId" = String, Path), ("invitationId" = String, Path)), responses((status = 200, body = SuccessResponse), TeamErrorResponses))]
async fn cancel_invitation(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    Path((team_id, invitation_id)): Path<(String, String)>,
) -> Result<Json<SuccessResponse>, ApiError> {
    Ok(Json(
        team::cancel_invitation(
            &state.db_pool,
            &request.session.user_id,
            team::ManagedInvitationInput {
                team_id,
                invitation_id,
            },
        )
        .await?
        .into(),
    ))
}

#[utoipa::path(post, path = "/teams/{teamId}/invitations/{invitationId}/resend", operation_id = "resendTeamInvitation", tag = "team-invitations", params(("teamId" = String, Path), ("invitationId" = String, Path), ("Idempotency-Key" = Option<String>, Header, description = "Not accepted because this operation returns a one-time secret")), responses((status = 200, body = ResendInvitationResponse), (status = 422, description = "Idempotency is not allowed for one-time-secret responses", body = ProblemDetails, content_type = "application/problem+json"), TeamErrorResponses))]
async fn resend_invitation(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    headers: HeaderMap,
    Path((team_id, invitation_id)): Path<(String, String)>,
) -> Result<Json<ResendInvitationResponse>, ApiError> {
    one_time_secret::reject_one_time_secret(&headers)?;
    Ok(Json(
        team::resend_invitation(
            &state.db_pool,
            &request.session.user_id,
            team::ManagedInvitationInput {
                team_id,
                invitation_id,
            },
        )
        .await?
        .into(),
    ))
}

#[utoipa::path(get, path = "/teams/{teamId}/members", operation_id = "listTeamMembers", tag = "team-members", params(("teamId" = String, Path), PageRequest), responses((status = 200, body = CursorPage<TeamMemberResponse>), TeamErrorResponses))]
async fn list_members(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    Path(team_id): Path<String>,
    ApiPageQuery(page): ApiPageQuery,
) -> Result<Json<CursorPage<TeamMemberResponse>>, ApiError> {
    let values: Vec<TeamMemberResponse> = member_handlers::list_team_members(
        &state.db_pool,
        &request.session.user_id,
        team::TeamIdInput {
            team_id: team_id.clone(),
        },
    )
    .await?
    .into_iter()
    .map(Into::into)
    .collect();
    Ok(Json(page_values(
        values,
        &page,
        CursorContext::new(
            &request.session.user_id,
            "team-members",
            &team_id,
            &state.config.auth.jwt_secret,
        ),
        |member| member.user_id.clone(),
    )?))
}

#[utoipa::path(patch, path = "/teams/{teamId}/members/{userId}", operation_id = "updateTeamMemberRole", description = "Makes a Member an admin or an admin a Member. Open Invitations of somebody who may no longer invite are withdrawn.", tag = "team-members", params(("teamId" = String, Path), ("userId" = String, Path)), request_body(content = UpdateTeamMemberRoleRequest, content_type = "application/merge-patch+json"), responses((status = 200, body = SuccessResponse), (status = 422, description = "Invalid request body", body = ProblemDetails, content_type = "application/problem+json"), TeamErrorResponses))]
async fn update_member_role(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    Path((team_id, user_id)): Path<(String, String)>,
    ApiMergePatch(body): ApiMergePatch<UpdateTeamMemberRoleRequest>,
) -> Result<Json<SuccessResponse>, ApiError> {
    Ok(Json(
        member_handlers::update_team_member_role(
            &state.db_pool,
            &request.session.user_id,
            member_handlers::UpdateTeamMemberRoleInput {
                team_id,
                user_id,
                role: body.role,
            },
        )
        .await?
        .into(),
    ))
}

#[utoipa::path(get, path = "/teams/{teamId}/members/{userId}/access", operation_id = "getTeamMemberAccess", tag = "team-members", params(("teamId" = String, Path), ("userId" = String, Path)), responses((status = 200, body = MemberAccessResponse), TeamErrorResponses))]
async fn member_access(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    Path((_team_id, user_id)): Path<(String, String)>,
) -> Result<Json<MemberAccessResponse>, ApiError> {
    Ok(Json(
        access::get_member_access(
            &state.db_pool,
            &request.session.user_id,
            MemberAccessInput { user_id },
        )
        .await?
        .into(),
    ))
}

#[utoipa::path(post, path = "/test-mails", operation_id = "sendTestMail", tag = "teams", description = "Sends a mail to the admin's own address and answers with what the mail server said.", responses((status = 200, body = TestMailResponse), TeamErrorResponses))]
async fn send_test_mail(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
) -> Result<Json<TestMailResponse>, ApiError> {
    let outcome =
        test_mail::send_test_mail(&state, &request.session.user_id, request.metadata.language)
            .await?;
    Ok(Json(TestMailResponse { outcome }))
}

pub(crate) fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(current_team))
        .routes(routes!(get_team))
        .routes(routes!(list_team_vaults))
        .routes(routes!(update_team))
        .routes(routes!(set_image, remove_image))
        .routes(routes!(remove_member, update_member_role))
        .routes(routes!(invitation_by_token))
        .routes(routes!(pending_invitations))
        .routes(routes!(list_invitations))
        .routes(routes!(send_invitation))
        .routes(routes!(set_invitation_vaults))
        .routes(routes!(accept_invitation))
        .routes(routes!(accept_invitation_by_id))
        .routes(routes!(decline_invitation))
        .routes(routes!(decline_invitation_by_id))
        .routes(routes!(cancel_invitation))
        .routes(routes!(resend_invitation))
        .routes(routes!(list_members))
        .routes(routes!(member_access))
        .routes(routes!(send_test_mail))
        .route_layer(DefaultBodyLimit::max(ORDINARY_API_BODY_LIMIT_BYTES))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{router, UpdateTeamRequest};
    use crate::http::dto::PatchField;

    #[test]
    fn all_used_team_operations_are_registered() {
        let document = serde_json::to_value(router().split_for_parts().1).unwrap();
        let operation_count = document["paths"]
            .as_object()
            .unwrap()
            .values()
            .map(|path| path.as_object().unwrap().len())
            .sum::<usize>();
        assert_eq!(operation_count, 22);
    }

    #[test]
    fn update_team_preserves_patch_tristate_and_rejects_unknown_fields() {
        let missing: UpdateTeamRequest = serde_json::from_value(json!({})).unwrap();
        assert!(matches!(missing.name, PatchField::Missing));
        let null: UpdateTeamRequest = serde_json::from_value(json!({ "name": null })).unwrap();
        assert!(matches!(null.name, PatchField::Null));
        let value: UpdateTeamRequest = serde_json::from_value(json!({ "name": "Team" })).unwrap();
        assert_eq!(value.name, PatchField::Value("Team".to_string()));
        assert!(serde_json::from_value::<UpdateTeamRequest>(json!({ "unknown": true })).is_err());
    }
}
