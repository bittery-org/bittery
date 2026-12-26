use axum::{
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, HeaderValue},
    response::{IntoResponse, Response},
    Json,
};
use time::format_description::well_known::Rfc3339;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
    app::NotifySyncExt,
    db::enums::{TeamRole, TeamType, VaultRole, VaultType},
    db::pages::Page,
    domains::{
        auth::{self, KdfParamsInput},
        sessions::service::{RenameDeviceInput, SessionIdInput},
    },
    error::AppError,
    shapes::{me_shape, refresh_session_shape, reset_password_shape, session_shape},
    AppState,
};

use crate::http::{
    dto::{request_dto, response_dto, CursorPage, PageRequest, SuccessResponse},
    error::ApiError,
    extractors::{ApiJson, ApiMergePatch, AuthenticatedRequest, PublicRequest},
    limits::{CLIENT_ID_MAX_BYTES, USER_AGENT_MAX_BYTES},
    openapi::ORDINARY_API_BODY_LIMIT_BYTES,
    pagination::{
        decode_page_key, page_prefetched_with_more, page_values, query_limit, timestamp_cursor_key,
        ApiPageQuery, CursorContext,
    },
};

request_dto!(EmailCheckRequest { email: String });
request_dto!(KdfParamsRequest {
    schema_version: u32,
    algorithm: String,
    iterations: u32,
});
request_dto!(SignupRequest {
    user_id: Option<String>,
    vault_id: Option<String>,
    email: String,
    invitation_token: Option<String>,
    name: String,
    /// What the first Vault is called, in the language of the person.
    vault_name: Option<String>,
    secret_key_hint: String,
    srp_salt: String,
    srp_verifier: String,
    public_key: String,
    encrypted_private_key: String,
    encrypted_master_key: String,
    recovery_key_hint: String,
    /// Proves the Recovery Key at a recovery. The Server stores only its SHA-256.
    recovery_key_proof: String,
    #[schema(max_length = 65536)]
    encrypted_vault_key: String,
    kdf_params: KdfParamsRequest,
});
request_dto!(StartLoginRequest {
    email: String,
    client_public_key: String,
});
request_dto!(FinishLoginRequest {
    client_public_key: String,
    client_proof: String,
});
request_dto!(RecoveryVerificationRequest { email: String });
request_dto!(VerifyRecoveryRequest {
    email: String,
    code: String,
});
request_dto!(RecoverySessionRequest {
    recovery_token: String,
});
request_dto!(EncryptedVaultKeyRequest {
    vault_id: String,
    #[schema(max_length = 65536)]
    encrypted_vault_key: String,
    #[schema(minimum = 1)]
    vault_key_version: i32,
});
request_dto!(ResetPasswordRequest {
    recovery_token: String,
    srp_salt: String,
    srp_verifier: String,
    encrypted_private_key: String,
    encrypted_master_key: String,
    recovery_key_hint: String,
    /// Of the new Recovery Key.
    recovery_key_proof: String,
    /// Of the Recovery Key that the person has typed.
    current_recovery_key_proof: String,
    secret_key_hint: Option<String>,
    #[schema(max_items = 500)]
    encrypted_vault_keys: Vec<EncryptedVaultKeyRequest>,
    kdf_params: KdfParamsRequest,
});
request_dto!(EmailChangeCodeRequest { new_email: String });
request_dto!(EmailChangeRequest {
    new_email: String,
    /// From the mail to the new address. A Server that sends no mail asks for none.
    code: Option<String>,
    srp_salt: String,
    srp_verifier: String,
    encrypted_private_key: String,
    #[schema(max_items = 500)]
    encrypted_vault_keys: Vec<EncryptedVaultKeyRequest>,
    kdf_params: KdfParamsRequest,
});
request_dto!(PasswordChangeRequest {
    srp_salt: String,
    srp_verifier: String,
    encrypted_private_key: String,
    #[schema(max_items = 500)]
    encrypted_vault_keys: Vec<EncryptedVaultKeyRequest>,
    kdf_params: KdfParamsRequest,
});
request_dto!(SecretKeyRotationRequest {
    secret_key_hint: String,
    srp_salt: String,
    srp_verifier: String,
    encrypted_private_key: String,
    #[schema(max_items = 500)]
    encrypted_vault_keys: Vec<EncryptedVaultKeyRequest>,
    kdf_params: KdfParamsRequest,
});
request_dto!(RecoveryKeyRequest {
    encrypted_master_key: String,
    recovery_key_hint: String,
    recovery_key_proof: String,
});
request_dto!(ChangeNameRequest {
    #[schema(min_length = 1, max_length = 100)]
    name: String,
});
request_dto!(DeleteAccountRequest {
    confirm_email: String,
});
request_dto!(RenameSessionRequest {
    device_name: String,
});
request_dto!(CreateExtensionSessionRequest {
    /// The `bittery-client-id` that the extension sends itself.
    #[schema(min_length = 1, max_length = 128)]
    client_id: String,
    /// The browser that the extension is in.
    #[schema(max_length = 512)]
    user_agent: String,
});

response_dto!(RegistrationStatusResponse {
    /// True until the first person has signed up.
    allow_public_signup: bool,
});
response_dto!(DeleteAccountResponse {
    request_id: String,
    outcome: String,
});
response_dto!(EmailCheckResponse {
    exists: bool,
    secret_key_hint: String,
});
response_dto!(KdfParamsResponse {
    schema_version: u32,
    algorithm: String,
    iterations: u32,
});
response_dto!(LoginAttemptResponse {
    attempt_id: String,
    salt: String,
    server_public_key: String,
    kdf_params: KdfParamsResponse,
});
response_dto!(LoginUserResponse {
    id: String,
    email: String,
    name: String,
    secret_key_hint: String,
    public_key: String,
    encrypted_private_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    team_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    team_avatar_url: Option<String>,
});
response_dto!(FinishLoginResponse {
    token: String,
    session_id: String,
    expires_at: String,
    server_proof: String,
    user: LoginUserResponse,
    vault_keys: CursorPage<AuthVaultKeyResponse>,
});
response_dto!(VerifyRecoveryResponse {
    success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    recovery_token: Option<String>,
});
response_dto!(RecoveryVaultKeyResponse {
    vault_id: String,
    #[schema(max_length = 65536)]
    encrypted_vault_key: String,
    created_by_id: String,
});
response_dto!(RecoveryDataResponse {
    user_id: String,
    encrypted_master_key: String,
    encrypted_private_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    secret_key_hint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    recovery_key_hint: Option<String>,
    #[schema(max_items = 500)]
    vault_keys: Vec<RecoveryVaultKeyResponse>,
});
reset_password_shape!(wire_struct {
    #[derive(Debug, serde::Serialize, utoipa::ToSchema)]
    #[serde(rename_all = "camelCase")]
    pub(crate) struct ResetPasswordResponse
});
reset_password_shape!(shape_from {
    auth::ResetPasswordResponse => ResetPasswordResponse
});
response_dto!(AuthUserResponse {
    id: String,
    email: String,
    name: String,
    secret_key_hint: String,
    public_key: String,
    encrypted_private_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    team_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    team_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    team_type: Option<TeamType>,
    #[serde(skip_serializing_if = "Option::is_none")]
    team_avatar_url: Option<String>,
    role: TeamRole,
});
response_dto!(AuthVaultKeyResponse {
    vault_id: String,
    vault_name: String,
    vault_type: VaultType,
    #[serde(skip_serializing_if = "Option::is_none")]
    vault_icon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    vault_image_url: Option<String>,
    #[schema(max_length = 65536)]
    encrypted_vault_key: String,
    #[schema(minimum = 1)]
    key_version: i32,
    role: VaultRole,
    #[serde(skip)]
    #[schema(ignore)]
    cursor_key: String,
});
response_dto!(SignupResponse {
    success: bool,
    user_id: String,
    token: String,
    session_id: String,
    expires_at: String,
    user: AuthUserResponse,
    vault_keys: CursorPage<AuthVaultKeyResponse>,
});
response_dto!(EmailChangeCodeResponse {
    /// False on a Server that sends no mail. The change then needs no code.
    code_required: bool,
});
me_shape!(wire_struct {
    #[derive(Debug, serde::Serialize, utoipa::ToSchema)]
    #[serde(rename_all = "camelCase")]
    pub(crate) struct MeResponse
});
me_shape!(shape_from {
    auth::MeResponse => MeResponse
});

session_shape!(wire_struct {
    #[derive(Debug, serde::Serialize, utoipa::ToSchema)]
    #[serde(rename_all = "camelCase")]
    pub(crate) struct SessionResponse
});
session_shape!(shape_from {
    crate::domains::sessions::service::DeviceSessionResponse => SessionResponse
});

refresh_session_shape!(wire_struct {
    #[derive(Debug, serde::Serialize, utoipa::ToSchema)]
    #[serde(rename_all = "camelCase")]
    pub(crate) struct RefreshSessionResponse
});
refresh_session_shape!(shape_from {
    crate::domains::sessions::service::RefreshSessionResponse => RefreshSessionResponse
});

impl From<KdfParamsRequest> for KdfParamsInput {
    fn from(value: KdfParamsRequest) -> Self {
        Self {
            schema_version: value.schema_version,
            algorithm: value.algorithm,
            iterations: value.iterations,
        }
    }
}

fn encrypted_vault_keys(
    values: Vec<EncryptedVaultKeyRequest>,
) -> Vec<auth::EncryptedVaultKeyInput> {
    values
        .into_iter()
        .map(|value| auth::EncryptedVaultKeyInput {
            vault_id: value.vault_id,
            encrypted_vault_key: value.encrypted_vault_key,
            vault_key_version: value.vault_key_version,
        })
        .collect()
}

#[utoipa::path(post, path = "/auth/email-checks", operation_id = "checkEmail", request_body = EmailCheckRequest, responses((status = 200, body = EmailCheckResponse), (status = 400, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 429, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json", headers(("Retry-After" = String, description = "Seconds before retrying")))))]
async fn check_email(
    State(state): State<AppState>,
    request: PublicRequest,
    ApiJson(input): ApiJson<EmailCheckRequest>,
) -> Result<Json<EmailCheckResponse>, ApiError> {
    let input = auth::CheckEmailInput { email: input.email };
    let response = auth::check_email(&state, &request.metadata, input).await?;
    Ok(Json(EmailCheckResponse {
        exists: response.exists,
        secret_key_hint: response.secret_key_hint,
    }))
}

#[utoipa::path(get, path = "/auth/registration-status", operation_id = "getRegistrationStatus", tag = "auth", responses((status = 200, body = RegistrationStatusResponse, headers(("Cache-Control" = String, description = "Public policy responses must not be stored"))), (status = 500, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json")))]
async fn registration_status(
    State(state): State<AppState>,
) -> Result<Json<RegistrationStatusResponse>, ApiError> {
    let response = auth::registration_status(&state).await?;
    Ok(Json(RegistrationStatusResponse {
        allow_public_signup: response.allow_public_signup,
    }))
}

#[utoipa::path(post, path = "/auth/signups", operation_id = "signup", request_body = SignupRequest, responses((status = 201, body = SignupResponse), (status = 400, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 403, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 404, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 409, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 429, description = "Signup rate limit exceeded", body = crate::http::dto::ProblemDetails, content_type = "application/problem+json", headers(("Retry-After" = String, description = "Seconds before retrying")))))]
async fn signup(
    State(state): State<AppState>,
    request: PublicRequest,
    ApiJson(input): ApiJson<SignupRequest>,
) -> Result<(axum::http::StatusCode, Json<SignupResponse>), ApiError> {
    let response = if let Some(token) = input.invitation_token {
        auth::signup_with_invitation(
            &state,
            &request.metadata,
            auth::SignupWithInvitationInput {
                token,
                user_id: input.user_id,
                vault_id: input.vault_id,
                email: input.email,
                name: input.name,
                vault_name: input.vault_name,
                secret_key_hint: input.secret_key_hint,
                srp_salt: input.srp_salt,
                srp_verifier: input.srp_verifier,
                public_key: input.public_key,
                encrypted_private_key: input.encrypted_private_key,
                encrypted_master_key: input.encrypted_master_key,
                recovery_key_hint: input.recovery_key_hint,
                recovery_key_proof: input.recovery_key_proof,
                encrypted_vault_key: input.encrypted_vault_key,
                kdf_params: input.kdf_params.into(),
            },
        )
        .await?
    } else {
        auth::signup(
            &state,
            &request.metadata,
            auth::SignupInput {
                user_id: input.user_id,
                vault_id: input.vault_id,
                email: input.email,
                name: input.name,
                vault_name: input.vault_name,
                secret_key_hint: input.secret_key_hint,
                srp_salt: input.srp_salt,
                srp_verifier: input.srp_verifier,
                public_key: input.public_key,
                encrypted_private_key: input.encrypted_private_key,
                encrypted_master_key: input.encrypted_master_key,
                recovery_key_hint: input.recovery_key_hint,
                recovery_key_proof: input.recovery_key_proof,
                encrypted_vault_key: input.encrypted_vault_key,
                kdf_params: input.kdf_params.into(),
            },
        )
        .await?
    };
    Ok((
        axum::http::StatusCode::CREATED,
        Json(map_signup_response(
            response,
            &state.config.auth.jwt_secret,
        )?),
    ))
}

#[utoipa::path(post, path = "/auth/login-attempts", operation_id = "startLogin", request_body = StartLoginRequest, responses((status = 201, body = LoginAttemptResponse), (status = 400, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 404, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 429, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json", headers(("Retry-After" = String, description = "Seconds before retrying")))))]
async fn start_login(
    State(state): State<AppState>,
    request: PublicRequest,
    ApiJson(input): ApiJson<StartLoginRequest>,
) -> Result<(axum::http::StatusCode, Json<LoginAttemptResponse>), ApiError> {
    let response = auth::start_login(
        &state,
        &request.metadata,
        auth::StartLoginInput {
            email: input.email,
            client_public_key: input.client_public_key,
        },
    )
    .await?;
    Ok((axum::http::StatusCode::CREATED, Json(response.into())))
}

#[utoipa::path(post, path = "/auth/login-attempts/{attemptId}/finish", operation_id = "finishLogin", params(("attemptId" = String, Path)), request_body = FinishLoginRequest, responses((status = 200, body = FinishLoginResponse), (status = 403, description = "The password was right, and the Account is locked", body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 400, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 401, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 429, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json", headers(("Retry-After" = String, description = "Seconds before retrying"))), (status = 500, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json")))]
async fn finish_login(
    State(state): State<AppState>,
    request: PublicRequest,
    Path(attempt_id): Path<String>,
    ApiJson(input): ApiJson<FinishLoginRequest>,
) -> Result<Json<FinishLoginResponse>, ApiError> {
    let response = auth::finish_login(
        &state,
        &request.metadata,
        auth::FinishLoginInput {
            attempt_id,
            client_public_key: input.client_public_key,
            client_proof: input.client_proof,
        },
    )
    .await?;
    Ok(Json(map_finish_login_response(
        response,
        &state.config.auth.jwt_secret,
    )?))
}

#[utoipa::path(get, path = "/users/me/vault-keys", operation_id = "listCurrentUserVaultKeys", tag = "auth", params(PageRequest), responses((status = 200, body = CursorPage<AuthVaultKeyResponse>), (status = 400, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 401, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 413, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 500, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json")))]
async fn list_vault_keys(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    ApiPageQuery(page): ApiPageQuery,
) -> Result<Json<CursorPage<AuthVaultKeyResponse>>, ApiError> {
    let cursor_key = decode_page_key(
        &page,
        CursorContext::new(
            &request.session.user_id,
            "current-user-vault-keys",
            "",
            &state.config.auth.jwt_secret,
        ),
    )?;
    let cursor = cursor_key
        .as_deref()
        .map(timestamp_cursor_key)
        .transpose()?;
    let service_page = auth::load_auth_vault_keys_page(
        &state.db_pool,
        state.object_storage.as_ref(),
        &request.session.user_id,
        cursor,
        query_limit(&page)?,
    )
    .await?;
    Ok(Json(map_vault_key_page(
        service_page,
        &page,
        &request.session.user_id,
        &state.config.auth.jwt_secret,
    )?))
}

#[utoipa::path(post, path = "/auth/recovery-verifications", operation_id = "requestRecoveryVerification", request_body = RecoveryVerificationRequest, responses((status = 202, body = SuccessResponse), (status = 400, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 404, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 429, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json", headers(("Retry-After" = String, description = "Seconds before retrying")))))]
async fn request_recovery_verification(
    State(state): State<AppState>,
    request: PublicRequest,
    ApiJson(input): ApiJson<RecoveryVerificationRequest>,
) -> Result<(axum::http::StatusCode, Json<SuccessResponse>), ApiError> {
    let response = auth::request_recovery_verification(
        &state,
        &request.metadata,
        auth::RequestRecoveryVerificationInput { email: input.email },
    )
    .await?;
    Ok((
        axum::http::StatusCode::ACCEPTED,
        Json(SuccessResponse {
            success: response.success,
        }),
    ))
}

#[utoipa::path(post, path = "/auth/recovery-verifications/verify", operation_id = "verifyRecovery", request_body = VerifyRecoveryRequest, responses((status = 200, body = VerifyRecoveryResponse), (status = 400, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 404, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 429, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json", headers(("Retry-After" = String, description = "Seconds before retrying"))), (status = 500, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json")))]
async fn verify_recovery(
    State(state): State<AppState>,
    request: PublicRequest,
    ApiJson(input): ApiJson<VerifyRecoveryRequest>,
) -> Result<Json<VerifyRecoveryResponse>, ApiError> {
    let response = auth::verify_recovery_code(
        &state,
        &request.metadata,
        auth::VerifyRecoveryCodeInput {
            email: input.email,
            code: input.code,
        },
    )
    .await?;
    Ok(Json(VerifyRecoveryResponse {
        success: response.success,
        recovery_token: response.recovery_token,
    }))
}

#[utoipa::path(post, path = "/auth/recovery-sessions/data", operation_id = "recoveryData", request_body = RecoverySessionRequest, responses((status = 200, body = RecoveryDataResponse), (status = 400, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 401, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 404, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json")))]
async fn recovery_data(
    State(state): State<AppState>,
    request: PublicRequest,
    ApiJson(input): ApiJson<RecoverySessionRequest>,
) -> Result<Json<RecoveryDataResponse>, ApiError> {
    let response = auth::get_recovery_data(
        &state,
        &request.metadata,
        auth::GetRecoveryDataInput {
            recovery_token: input.recovery_token,
        },
    )
    .await?;
    Ok(Json(response.into()))
}

#[utoipa::path(post, path = "/auth/recovery-sessions/reset-password", operation_id = "resetPassword", request_body = ResetPasswordRequest, responses((status = 200, body = ResetPasswordResponse), (status = 400, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 401, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 409, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json")))]
async fn reset_password(
    State(state): State<AppState>,
    request: PublicRequest,
    ApiJson(input): ApiJson<ResetPasswordRequest>,
) -> Result<Json<ResetPasswordResponse>, ApiError> {
    let response = auth::reset_password(
        &state,
        &request.metadata,
        auth::ResetPasswordInput {
            recovery_token: input.recovery_token,
            srp_salt: input.srp_salt,
            srp_verifier: input.srp_verifier,
            encrypted_private_key: input.encrypted_private_key,
            encrypted_master_key: input.encrypted_master_key,
            recovery_key_hint: input.recovery_key_hint,
            recovery_key_proof: input.recovery_key_proof,
            current_recovery_key_proof: input.current_recovery_key_proof,
            secret_key_hint: input.secret_key_hint,
            encrypted_vault_keys: encrypted_vault_keys(input.encrypted_vault_keys),
            kdf_params: input.kdf_params.into(),
        },
    )
    .await?;
    Ok(Json(response.into()))
}

#[utoipa::path(get, path = "/users/me", operation_id = "me", responses((status = 200, body = MeResponse), (status = 401, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 500, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json")))]
async fn me(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
) -> Result<Json<MeResponse>, ApiError> {
    Ok(Json(auth::get_me(&state, &request.session).await?.into()))
}

#[utoipa::path(patch, path = "/users/me", operation_id = "changeName", request_body(content = ChangeNameRequest, content_type = "application/merge-patch+json"), responses((status = 200, body = SuccessResponse), (status = 400, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 401, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 415, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 422, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 429, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json", headers(("Retry-After" = String, description = "Seconds before retrying")))))]
async fn change_name(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    ApiMergePatch(input): ApiMergePatch<ChangeNameRequest>,
) -> Result<Json<SuccessResponse>, ApiError> {
    let client_id = request.effective_client_id();
    auth::change_name(&state, &request.session, &input.name, client_id.as_deref())
        .await
        .notify_sync(&state)?;
    Ok(Json(SuccessResponse { success: true }))
}

#[utoipa::path(put, path = "/users/me/kit-check", operation_id = "recordKitCheck", description = "The person has shown that they have their Emergency Kit. The client compared it; the Server stores the date until a key on the kit changes.", responses((status = 200, body = SuccessResponse), (status = 401, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json")))]
async fn record_kit_check(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
) -> Result<Json<SuccessResponse>, ApiError> {
    auth::record_kit_check(&state, &request.session).await?;
    Ok(Json(SuccessResponse { success: true }))
}

#[utoipa::path(get, path = "/sessions", operation_id = "listSessions", params(PageRequest), responses((status = 200, body = CursorPage<SessionResponse>), (status = 400, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 401, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 500, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json")))]
async fn list_sessions(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    ApiPageQuery(page): ApiPageQuery,
) -> Result<Json<CursorPage<SessionResponse>>, ApiError> {
    let values: Vec<SessionResponse> = auth::list_devices(&state, &request.session)
        .await?
        .into_iter()
        .map(Into::into)
        .collect();
    Ok(Json(page_values(
        values,
        &page,
        CursorContext::new(
            &request.session.user_id,
            "sessions",
            "",
            &state.config.auth.jwt_secret,
        ),
        |session| session.id.clone(),
    )?))
}

#[utoipa::path(post, path = "/users/me/email-change-codes", operation_id = "requestEmailChangeCode", description = "Sends a code to the new address. The answer is the same for every address.", request_body = EmailChangeCodeRequest, responses((status = 200, body = EmailChangeCodeResponse), (status = 400, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 401, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 403, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 429, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json", headers(("Retry-After" = String, description = "Seconds before retrying")))))]
async fn request_email_change_code(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    ApiJson(input): ApiJson<EmailChangeCodeRequest>,
) -> Result<Json<EmailChangeCodeResponse>, ApiError> {
    let code_required = auth::request_email_change_code(
        &state,
        &request.session,
        &input.new_email,
        request.metadata.language,
    )
    .await?;
    Ok(Json(EmailChangeCodeResponse { code_required }))
}

#[utoipa::path(post, path = "/users/me/email-changes", operation_id = "updateEmail", request_body = EmailChangeRequest, responses((status = 200, body = SuccessResponse), (status = 400, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 401, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 403, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 409, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 429, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json", headers(("Retry-After" = String, description = "Seconds before retrying")))))]
async fn update_email(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    ApiJson(input): ApiJson<EmailChangeRequest>,
) -> Result<Json<SuccessResponse>, ApiError> {
    let response = auth::update_email(
        &state,
        &request.session,
        auth::UpdateEmailInput {
            new_email: input.new_email,
            code: input.code,
            srp_salt: input.srp_salt,
            srp_verifier: input.srp_verifier,
            encrypted_private_key: input.encrypted_private_key,
            encrypted_vault_keys: encrypted_vault_keys(input.encrypted_vault_keys),
            kdf_params: input.kdf_params.into(),
        },
        request.metadata.language,
    )
    .await
    .notify_sync(&state)?;
    Ok(Json(SuccessResponse {
        success: response.success,
    }))
}

#[utoipa::path(post, path = "/users/me/password-changes", operation_id = "changePassword", request_body = PasswordChangeRequest, responses((status = 200, body = SuccessResponse), (status = 400, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 401, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 403, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 409, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 429, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json", headers(("Retry-After" = String, description = "Seconds before retrying"))), (status = 500, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json")))]
async fn change_password(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    ApiJson(input): ApiJson<PasswordChangeRequest>,
) -> Result<Json<SuccessResponse>, ApiError> {
    let response = auth::change_password(
        &state,
        &request.session,
        auth::ChangePasswordInput {
            srp_salt: input.srp_salt,
            srp_verifier: input.srp_verifier,
            encrypted_private_key: input.encrypted_private_key,
            encrypted_vault_keys: encrypted_vault_keys(input.encrypted_vault_keys),
            kdf_params: input.kdf_params.into(),
        },
    )
    .await?;
    Ok(Json(SuccessResponse {
        success: response.success,
    }))
}

#[utoipa::path(post, path = "/users/me/secret-key-rotations", operation_id = "regenerateSecretKey", request_body = SecretKeyRotationRequest, responses((status = 200, body = SuccessResponse), (status = 400, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 401, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 403, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 409, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 429, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json", headers(("Retry-After" = String, description = "Seconds before retrying")))))]
async fn regenerate_secret_key(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    ApiJson(input): ApiJson<SecretKeyRotationRequest>,
) -> Result<Json<SuccessResponse>, ApiError> {
    let response = auth::regenerate_secret_key(
        &state,
        &request.session,
        auth::RegenerateSecretKeyInput {
            secret_key_hint: input.secret_key_hint,
            srp_salt: input.srp_salt,
            srp_verifier: input.srp_verifier,
            encrypted_private_key: input.encrypted_private_key,
            encrypted_vault_keys: encrypted_vault_keys(input.encrypted_vault_keys),
            kdf_params: input.kdf_params.into(),
        },
    )
    .await?;
    Ok(Json(SuccessResponse {
        success: response.success,
    }))
}

#[utoipa::path(put, path = "/users/me/recovery-key", operation_id = "storeRecoveryKey", request_body = RecoveryKeyRequest, responses((status = 200, body = SuccessResponse), (status = 400, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 401, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 403, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 500, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json")))]
async fn store_recovery_key(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    ApiJson(input): ApiJson<RecoveryKeyRequest>,
) -> Result<Json<SuccessResponse>, ApiError> {
    let response = auth::store_recovery_key(
        &state,
        &request.session,
        auth::StoreRecoveryKeyInput {
            encrypted_master_key: input.encrypted_master_key,
            recovery_key_hint: input.recovery_key_hint,
            recovery_key_proof: input.recovery_key_proof,
        },
    )
    .await?;
    Ok(Json(SuccessResponse {
        success: response.success,
    }))
}

#[utoipa::path(delete, path = "/users/me", operation_id = "deleteAccount", params(("Idempotency-Key" = String, Header, description = "Required canonical UUID v4 deletion request identity")), request_body = DeleteAccountRequest, responses((status = 200, body = DeleteAccountResponse, headers(("Idempotency-Replayed" = String, description = "true when this is a retained exact replay"))), (status = 400, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 401, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 403, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 409, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 429, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json", headers(("Retry-After" = String, description = "Seconds before retrying"))), (status = 500, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json")))]
async fn delete_account(
    State(state): State<AppState>,
    request: PublicRequest,
    headers: HeaderMap,
    ApiJson(input): ApiJson<DeleteAccountRequest>,
) -> Result<Response, ApiError> {
    let request_id = headers
        .get("idempotency-key")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    let answer = auth::delete_server_account(
        &state,
        request.metadata.auth_token.as_deref(),
        request_id,
        &input.confirm_email,
    )
    .await?;
    let mut response = match answer.outcome {
        auth::AccountDeletionOutcome::Deleted => Json(DeleteAccountResponse {
            request_id: answer.request_id.clone(),
            outcome: "deleted".to_string(),
        })
        .into_response(),
        auth::AccountDeletionOutcome::ConfirmationEmailMismatch => {
            ApiError::account_deletion_confirmation_mismatch(&answer.request_id).into_response()
        }
        auth::AccountDeletionOutcome::Blocked => {
            ApiError::account_deletion_blocked(&answer.request_id).into_response()
        }
    };
    if answer.replayed {
        response
            .headers_mut()
            .insert("idempotency-replayed", HeaderValue::from_static("true"));
    }
    Ok(response)
}

#[utoipa::path(delete, path = "/sessions/{sessionId}", operation_id = "revokeSession", params(("sessionId" = String, Path)), responses((status = 200, body = SuccessResponse), (status = 400, description = "The current session cannot revoke itself", body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 401, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 403, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 404, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 429, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json", headers(("Retry-After" = String, description = "Seconds before retrying"))), (status = 500, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json")))]
async fn revoke_session(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    Path(session_id): Path<String>,
) -> Result<Json<SuccessResponse>, ApiError> {
    let response =
        auth::revoke_device(&state, &request.session, SessionIdInput { session_id }).await?;
    Ok(Json(SuccessResponse {
        success: response.success,
    }))
}

#[utoipa::path(delete, path = "/sessions/current", operation_id = "endSession", responses((status = 200, body = SuccessResponse), (status = 401, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json")))]
async fn end_session(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
) -> Result<Json<SuccessResponse>, ApiError> {
    let response = auth::end_session(&state, &request.session).await?;
    Ok(Json(SuccessResponse {
        success: response.success,
    }))
}

#[utoipa::path(patch, path = "/sessions/{sessionId}", operation_id = "renameSession", params(("sessionId" = String, Path)), request_body(content = RenameSessionRequest, content_type = "application/merge-patch+json"), responses((status = 200, body = SuccessResponse), (status = 400, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 401, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 403, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 404, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 415, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 429, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json", headers(("Retry-After" = String, description = "Seconds before retrying")))))]
async fn rename_session(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    Path(session_id): Path<String>,
    ApiMergePatch(input): ApiMergePatch<RenameSessionRequest>,
) -> Result<Json<SuccessResponse>, ApiError> {
    let response = auth::rename_device(
        &state,
        &request.session,
        RenameDeviceInput {
            session_id,
            device_name: input.device_name,
        },
    )
    .await?;
    Ok(Json(SuccessResponse {
        success: response.success,
    }))
}

#[utoipa::path(post, path = "/sessions/current/refresh", operation_id = "refreshSession", responses((status = 200, body = RefreshSessionResponse), (status = 401, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 500, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json")))]
async fn refresh_session(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
) -> Result<Json<RefreshSessionResponse>, ApiError> {
    Ok(Json(
        auth::do_refresh_session(&state, &request.session)
            .await?
            .into(),
    ))
}

#[utoipa::path(post, path = "/sessions/current/extension", operation_id = "createExtensionSession", description = "The desktop app signs the browser extension on the same computer in. The extension gets a Session of its own, which does not count as a recent sign-in.", request_body = CreateExtensionSessionRequest, responses((status = 201, body = RefreshSessionResponse), (status = 400, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 401, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 403, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json"), (status = 429, body = crate::http::dto::ProblemDetails, content_type = "application/problem+json", headers(("Retry-After" = String, description = "Seconds before retrying")))))]
async fn create_extension_session(
    State(state): State<AppState>,
    request: AuthenticatedRequest,
    ApiJson(input): ApiJson<CreateExtensionSessionRequest>,
) -> Result<(axum::http::StatusCode, Json<RefreshSessionResponse>), ApiError> {
    if input.client_id.trim().is_empty()
        || input.client_id.len() > CLIENT_ID_MAX_BYTES
        || input.user_agent.len() > USER_AGENT_MAX_BYTES
    {
        return Err(AppError::bad_request("This is not a browser extension").into());
    }
    let created = auth::create_extension_session(
        &state,
        &request.session,
        &request.metadata,
        input.client_id,
        input.user_agent,
    )
    .await?;
    Ok((axum::http::StatusCode::CREATED, Json(created.into())))
}

pub(crate) fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(registration_status))
        .routes(routes!(check_email))
        .routes(routes!(signup))
        .routes(routes!(start_login))
        .routes(routes!(finish_login))
        .routes(routes!(list_vault_keys))
        .routes(routes!(request_recovery_verification))
        .routes(routes!(verify_recovery))
        .routes(routes!(recovery_data))
        .routes(routes!(reset_password))
        .routes(routes!(me, change_name))
        .routes(routes!(record_kit_check))
        .routes(routes!(list_sessions))
        .routes(routes!(request_email_change_code))
        .routes(routes!(update_email))
        .routes(routes!(change_password))
        .routes(routes!(regenerate_secret_key))
        .routes(routes!(store_recovery_key))
        .routes(routes!(delete_account))
        .routes(routes!(end_session))
        .routes(routes!(revoke_session))
        .routes(routes!(rename_session))
        .routes(routes!(refresh_session))
        .routes(routes!(create_extension_session))
        .layer(DefaultBodyLimit::max(ORDINARY_API_BODY_LIMIT_BYTES))
}

impl From<auth::StartLoginResponse> for LoginAttemptResponse {
    fn from(value: auth::StartLoginResponse) -> Self {
        Self {
            attempt_id: value.attempt_id,
            salt: value.salt,
            server_public_key: value.server_public_key,
            kdf_params: KdfParamsResponse {
                schema_version: value.kdf_params.schema_version,
                algorithm: value.kdf_params.algorithm,
                iterations: value.kdf_params.iterations,
            },
        }
    }
}

fn map_auth_vault_key(value: auth::AuthVaultKeyResponse) -> Result<AuthVaultKeyResponse, ApiError> {
    let created_at = value
        .created_at
        .format(&Rfc3339)
        .map_err(|_| ApiError::internal())?;
    Ok(AuthVaultKeyResponse {
        cursor_key: format!("{created_at}\0{}", value.vault_id),
        vault_id: value.vault_id,
        vault_name: value.vault_name,
        vault_type: value.vault_type,
        vault_icon: value.vault_icon,
        vault_image_url: value.vault_image_url,
        encrypted_vault_key: value.encrypted_vault_key,
        key_version: value.key_version,
        role: value.role,
    })
}

fn map_vault_key_page(
    value: Page<auth::AuthVaultKeyResponse>,
    request: &PageRequest,
    user_id: &str,
    jwt_secret: &str,
) -> Result<CursorPage<AuthVaultKeyResponse>, ApiError> {
    page_prefetched_with_more(
        value
            .rows
            .into_iter()
            .map(map_auth_vault_key)
            .collect::<Result<Vec<_>, _>>()?,
        value.has_more,
        request,
        CursorContext::new(user_id, "current-user-vault-keys", "", jwt_secret),
        |key| key.cursor_key.clone(),
    )
}

fn initial_vault_key_page(
    value: Page<auth::AuthVaultKeyResponse>,
    user_id: &str,
    jwt_secret: &str,
) -> Result<CursorPage<AuthVaultKeyResponse>, ApiError> {
    map_vault_key_page(
        value,
        &PageRequest {
            cursor: None,
            limit: crate::http::dto::DEFAULT_PAGE_SIZE,
        },
        user_id,
        jwt_secret,
    )
}

fn map_finish_login_response(
    value: auth::FinishLoginResponse,
    jwt_secret: &str,
) -> Result<FinishLoginResponse, ApiError> {
    let user_id = value.user.id.clone();
    Ok(FinishLoginResponse {
        token: value.token,
        session_id: value.session_id,
        expires_at: value.expires_at,
        server_proof: value.server_proof,
        user: LoginUserResponse {
            id: value.user.id,
            email: value.user.email,
            name: value.user.name,
            secret_key_hint: value.user.secret_key_hint,
            public_key: value.user.public_key,
            encrypted_private_key: value.user.encrypted_private_key,
            team_name: value.user.team_name,
            team_avatar_url: value.user.team_avatar_url,
        },
        vault_keys: initial_vault_key_page(value.vault_keys, &user_id, jwt_secret)?,
    })
}

impl From<auth::GetRecoveryDataResponse> for RecoveryDataResponse {
    fn from(value: auth::GetRecoveryDataResponse) -> Self {
        Self {
            user_id: value.user_id,
            encrypted_master_key: value.encrypted_master_key,
            encrypted_private_key: value.encrypted_private_key,
            secret_key_hint: value.secret_key_hint,
            recovery_key_hint: value.recovery_key_hint,
            vault_keys: value
                .vault_keys
                .into_iter()
                .map(|key| RecoveryVaultKeyResponse {
                    vault_id: key.vault_id,
                    encrypted_vault_key: key.encrypted_vault_key,
                    created_by_id: key.created_by_id,
                })
                .collect(),
        }
    }
}

fn map_signup_response(
    value: auth::SignupResponse,
    jwt_secret: &str,
) -> Result<SignupResponse, ApiError> {
    let user_id = value.user.id.clone();
    Ok(SignupResponse {
        success: value.success,
        user_id: value.user_id,
        token: value.token,
        session_id: value.session_id,
        expires_at: value.expires_at,
        user: AuthUserResponse {
            id: value.user.id,
            email: value.user.email,
            name: value.user.name,
            secret_key_hint: value.user.secret_key_hint,
            public_key: value.user.public_key,
            encrypted_private_key: value.user.encrypted_private_key,
            team_id: value.user.team_id,
            team_name: value.user.team_name,
            team_type: value.user.team_type,
            team_avatar_url: value.user.team_avatar_url,
            role: value.user.role,
        },
        vault_keys: initial_vault_key_page(value.vault_keys, &user_id, jwt_secret)?,
    })
}

#[cfg(test)]
mod tests {
    use axum::{
        body::{to_bytes, Body},
        http::{header, Request, StatusCode},
    };
    use serde_json::{json, Value};
    use tower::ServiceExt;

    use crate::{test_support::create_test_router, AppState};

    #[test]
    fn all_used_auth_operations_are_registered() {
        let document = serde_json::to_value(super::router().split_for_parts().1).unwrap();
        let paths = document["paths"].as_object().unwrap();
        let expected = [
            ("/auth/registration-status", "get"),
            ("/auth/email-checks", "post"),
            ("/auth/signups", "post"),
            ("/auth/login-attempts", "post"),
            ("/auth/login-attempts/{attemptId}/finish", "post"),
            ("/users/me/vault-keys", "get"),
            ("/auth/recovery-verifications", "post"),
            ("/auth/recovery-verifications/verify", "post"),
            ("/auth/recovery-sessions/data", "post"),
            ("/auth/recovery-sessions/reset-password", "post"),
            ("/users/me", "get"),
            ("/sessions", "get"),
            ("/users/me/email-change-codes", "post"),
            ("/users/me/email-changes", "post"),
            ("/users/me/password-changes", "post"),
            ("/users/me/secret-key-rotations", "post"),
            ("/users/me/recovery-key", "put"),
            ("/users/me", "patch"),
            ("/users/me/kit-check", "put"),
            ("/users/me", "delete"),
            ("/sessions/current", "delete"),
            ("/sessions/{sessionId}", "delete"),
            ("/sessions/{sessionId}", "patch"),
            ("/sessions/current/refresh", "post"),
            ("/sessions/current/extension", "post"),
        ];

        for (path, method) in expected {
            assert!(
                paths.get(path).and_then(|item| item.get(method)).is_some(),
                "missing {method} {path}"
            );
        }
        assert_eq!(
            paths
                .values()
                .map(|item| item.as_object().unwrap().len())
                .sum::<usize>(),
            expected.len()
        );
        assert!(!document.to_string().contains("heartbeat"));
        assert!(!document.to_string().contains("logout"));

        let deletion = &document["paths"]["/users/me"]["delete"];
        let idempotency_key = deletion["parameters"]
            .as_array()
            .unwrap()
            .iter()
            .find(|parameter| parameter["name"] == "Idempotency-Key")
            .expect("Account deletion must publish its request identity header");
        assert_eq!(idempotency_key["in"], "header");
        assert_eq!(idempotency_key["required"], true);
        assert_eq!(
            deletion["responses"]["200"]["content"]["application/json"]["schema"]["$ref"],
            "#/components/schemas/DeleteAccountResponse"
        );

        for (path, method, status) in [
            ("/auth/signups", "post", "429"),
            ("/users/me/password-changes", "post", "500"),
            ("/sessions/{sessionId}", "delete", "400"),
        ] {
            assert_eq!(
                document["paths"][path][method]["responses"][status]["content"]
                    ["application/problem+json"]["schema"]["$ref"],
                "#/components/schemas/ProblemDetails",
                "missing problem contract for {method} {path} status {status}"
            );
        }
    }

    #[tokio::test]
    async fn email_check_rejects_unknown_fields_as_problem_json() {
        let response = create_test_router(AppState::database_free_test())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/email-checks")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"email":"user@example.com","extra":true}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            response.headers().get(header::CONTENT_TYPE).unwrap(),
            "application/problem+json"
        );
        let body: Value =
            serde_json::from_slice(&to_bytes(response.into_body(), usize::MAX).await.unwrap())
                .unwrap();
        assert_eq!(body["code"], json!("INVALID_REQUEST"));
    }

    #[tokio::test]
    async fn authenticated_routes_reject_missing_sessions() {
        let response = create_test_router(AppState::database_free_test())
            .oneshot(
                Request::builder()
                    .uri("/api/v1/users/me")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            response.headers().get(header::CONTENT_TYPE).unwrap(),
            "application/problem+json"
        );
    }
}
