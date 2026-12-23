use super::{
    assert_optional_team_management_entitlement, assert_team_management_entitlement,
    ensure_team_admin, generate_secure_token, normalize_pending_vault_keys,
    parse_pending_vault_keys, validate_token, PendingVaultKeyEntry,
    TEAM_MANAGEMENT_UNAVAILABLE_MESSAGE,
};
use crate::config::DeploymentMode;
use crate::db::enums::{BillingPlan, BillingStatus, TeamRole};
use crate::db::events::hash_token;
use crate::error::AppErrorCode;
use crate::test_support::{
    assign_user_to_team, authenticated_json_headers, overtaken_by, seed_team, seed_user,
    seed_vault, seed_vault_key, with_api_test_app, with_api_test_app_state, RecordingObjectStorage,
};
use axum::http::{header::CONTENT_TYPE, HeaderMap, HeaderValue, Method, StatusCode};
use serde_json::{json, Value};
use sqlx::{query, query_scalar, PgPool};
use std::{future::Future, sync::Arc};
use time::{Duration, OffsetDateTime};

fn with_deployment_mode(mut state: crate::AppState, mode: DeploymentMode) -> crate::AppState {
    let mut config = (*state.config).clone();
    config.server.mode = mode;
    state.config = Arc::new(config);
    state
}

async fn with_team_storage_test_app<T, F, Fut>(test_name: &str, test_fn: F) -> T
where
    F: FnOnce(crate::test_support::ApiTestApp) -> Fut,
    Fut: Future<Output = T>,
{
    with_api_test_app_state(
        test_name,
        |state| {
            state.with_object_storage(Arc::new(RecordingObjectStorage::succeeding(Some(
                "https://cdn.example.invalid/assets",
            ))))
        },
        test_fn,
    )
    .await
}

fn unauthenticated_json_headers() -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    headers.insert(
        "bittery-client-platform",
        HeaderValue::from_static("desktop"),
    );
    headers.insert(
        "bittery-client-id",
        HeaderValue::from_static("integration-test"),
    );
    headers
}

fn assert_transport_error(body: &Value, code: &str, message: &str) {
    assert_eq!(body["detail"], json!(message));
    assert_eq!(body["code"], json!(code));
}

fn assert_handler_error(body: &Value, code: &str, message: &str) {
    assert_eq!(body["code"], json!(code));
    assert_eq!(body["detail"], json!(message));
}

fn assert_invalid_params_error(body: &Value) {
    assert!(
        body["code"].is_string(),
        "unexpected invalid params body: {body}"
    );
    let message = body["detail"]
        .as_str()
        .unwrap_or_default()
        .to_ascii_lowercase();
    assert!(
        (body["code"] == json!("INVALID_REQUEST") || message.contains("invalid")),
        "unexpected invalid params body: {body}"
    );
}

struct TeamRouterFixture {
    owner_user_id: String,
    member_user_id: String,
    no_team_user_id: String,
    outsider_user_id: String,
    team_id: String,
    _outsider_team_id: String,
    invitee_user_id: String,
    accept_user_id: String,
    decline_user_id: String,
    accessible_vault_id: String,
}

async fn build_team_router_fixture(pool: &PgPool) -> TeamRouterFixture {
    let owner_user_id = "team_owner_user".to_string();
    let member_user_id = "team_member_user".to_string();
    let no_team_user_id = "team_no_team_user".to_string();
    let outsider_user_id = "team_outsider_user".to_string();
    let invitee_user_id = "team_invitee_user".to_string();
    let accept_user_id = "team_accept_user".to_string();
    let decline_user_id = "team_decline_user".to_string();
    let team_id = "team_router_main".to_string();
    let outsider_team_id = "team_router_other".to_string();
    let accessible_vault_id = "team_router_accessible_vault".to_string();

    seed_user(pool, &owner_user_id, "Team Owner", "team-owner@example.com").await;
    seed_user(
        pool,
        &member_user_id,
        "Team Member",
        "team-member@example.com",
    )
    .await;
    seed_user(pool, &no_team_user_id, "No Team", "team-none@example.com").await;
    seed_user(
        pool,
        &outsider_user_id,
        "Outsider",
        "team-outsider@example.com",
    )
    .await;
    seed_user(
        pool,
        &invitee_user_id,
        "Invitee",
        "team-invitee@example.com",
    )
    .await;
    seed_user(
        pool,
        &accept_user_id,
        "Accept User",
        "team-accept@example.com",
    )
    .await;
    seed_user(
        pool,
        &decline_user_id,
        "Decline User",
        "team-decline@example.com",
    )
    .await;

    seed_team(
        pool,
        &team_id,
        "Router Team",
        &owner_user_id,
        "organization",
        "team",
        "active",
    )
    .await;
    assign_user_to_team(pool, &owner_user_id, &team_id, "owner").await;
    assign_user_to_team(pool, &member_user_id, &team_id, "member").await;

    seed_team(
        pool,
        &outsider_team_id,
        "Other Team",
        &outsider_user_id,
        "organization",
        "team",
        "active",
    )
    .await;
    assign_user_to_team(pool, &outsider_user_id, &outsider_team_id, "owner").await;

    seed_vault(
        pool,
        &accessible_vault_id,
        "Accessible Vault",
        "personal",
        &owner_user_id,
        Some(&team_id),
    )
    .await;

    seed_vault_key(
        pool,
        "team_router_accessible_owner_key",
        &accessible_vault_id,
        &owner_user_id,
        "owner-accessible-key",
        "owner",
    )
    .await;
    seed_vault_key(
        pool,
        "team_router_accessible_member_key",
        &accessible_vault_id,
        &member_user_id,
        "member-accessible-key",
        "member",
    )
    .await;
    TeamRouterFixture {
        owner_user_id,
        member_user_id,
        no_team_user_id,
        outsider_user_id,
        team_id,
        _outsider_team_id: outsider_team_id,
        invitee_user_id,
        accept_user_id,
        decline_user_id,
        accessible_vault_id,
    }
}

#[allow(clippy::too_many_arguments)]
async fn seed_team_invitation(
    pool: &PgPool,
    invitation_id: &str,
    team_id: &str,
    email: &str,
    role: &str,
    invited_by_id: &str,
    token: &str,
    pending_vault_keys: Option<&str>,
    expires_at: OffsetDateTime,
) {
    query(
			"INSERT INTO team_invitation (id, team_id, email, role, invited_by_id, token_hash, pending_vault_keys, expires_at) VALUES ($1, $2, $3, $4::team_role, $5, $6, $7, $8)",
		)
		.bind(invitation_id)
		.bind(team_id)
		.bind(email)
		.bind(role)
		.bind(invited_by_id)
		.bind(hash_token(token))
		.bind(pending_vault_keys)
		.bind(expires_at)
		.execute(pool)
		.await
		.expect("team invitation should seed");
}

#[test]
fn assert_team_management_entitlement_respects_mode_and_billing() {
    assert!(assert_team_management_entitlement(
        DeploymentMode::SelfHosted,
        BillingPlan::Free,
        BillingStatus::None,
    )
    .is_ok());

    assert!(assert_team_management_entitlement(
        DeploymentMode::Cloud,
        BillingPlan::Team,
        BillingStatus::Active,
    )
    .is_ok());
    assert!(assert_team_management_entitlement(
        DeploymentMode::Cloud,
        BillingPlan::Family,
        BillingStatus::Trialing,
    )
    .is_ok());

    let error = assert_team_management_entitlement(
        DeploymentMode::Cloud,
        BillingPlan::Free,
        BillingStatus::None,
    )
    .unwrap_err();
    assert_eq!(error.code, AppErrorCode::Forbidden);
    assert_eq!(error.message, TEAM_MANAGEMENT_UNAVAILABLE_MESSAGE);
}

#[test]
fn assert_optional_team_management_entitlement_requires_team_billing_fields() {
    let missing_plan = assert_optional_team_management_entitlement(
        DeploymentMode::Cloud,
        None,
        Some(BillingStatus::Active),
    )
    .unwrap_err();
    assert_eq!(missing_plan.code, AppErrorCode::NotFound);
    assert_eq!(missing_plan.message, "Team not found");

    let missing_status = assert_optional_team_management_entitlement(
        DeploymentMode::Cloud,
        Some(BillingPlan::Team),
        None,
    )
    .unwrap_err();
    assert_eq!(missing_status.code, AppErrorCode::NotFound);
    assert_eq!(missing_status.message, "Team not found");
}

#[test]
fn validate_token_rejects_invalid_input() {
    let error = validate_token("not-a-valid-token").unwrap_err();
    assert_eq!(error.code, AppErrorCode::BadRequest);
    assert_eq!(error.message, "Invalid token");
}

#[test]
fn parse_pending_vault_keys_rejects_invalid_payload() {
    let error = parse_pending_vault_keys(Some("{not-json}")).unwrap_err();
    assert_eq!(error.code, AppErrorCode::BadRequest);
    assert_eq!(error.message, "Invalid pendingVaultKeys payload");
}

#[test]
fn parse_pending_vault_keys_accepts_missing_or_blank_values() {
    assert!(parse_pending_vault_keys(None).unwrap().is_empty());
    assert!(parse_pending_vault_keys(Some("   ")).unwrap().is_empty());
}

#[test]
fn normalize_pending_vault_keys_rejects_duplicate_vault_ids() {
    let error = normalize_pending_vault_keys(Some(vec![
        PendingVaultKeyEntry {
            vault_id: "vault_1".to_string(),
            encrypted_vault_key: "encrypted-a".to_string(),
            vault_key_version: 1,
        },
        PendingVaultKeyEntry {
            vault_id: "vault_1".to_string(),
            encrypted_vault_key: "encrypted-b".to_string(),
            vault_key_version: 1,
        },
    ]))
    .unwrap_err();

    assert_eq!(error.code, AppErrorCode::BadRequest);
    assert_eq!(
        error.message,
        "Duplicate vault IDs are not allowed in pendingVaultKeys",
    );
}

#[test]
fn normalize_pending_vault_keys_trims_valid_entries() {
    let entries = normalize_pending_vault_keys(Some(vec![PendingVaultKeyEntry {
        vault_id: " vault_1 ".to_string(),
        encrypted_vault_key: " wrapped-key ".to_string(),
        vault_key_version: 1,
    }]))
    .unwrap();

    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].vault_id, "vault_1");
    assert_eq!(entries[0].encrypted_vault_key, "wrapped-key");
}

#[test]
fn normalize_pending_vault_keys_rejects_blank_entries() {
    let error = normalize_pending_vault_keys(Some(vec![PendingVaultKeyEntry {
        vault_id: " ".to_string(),
        encrypted_vault_key: "wrapped-key".to_string(),
        vault_key_version: 1,
    }]))
    .unwrap_err();

    assert_eq!(error.code, AppErrorCode::BadRequest);
    assert_eq!(error.message, "Invalid pendingVaultKeys entry at index 0");
}

#[test]
fn team_invitation_rejects_oversized_vault_keys() {
    let oversized = "k".repeat(crate::domains::vaults::key::ENCRYPTED_VAULT_KEY_MAX_BYTES + 1);
    assert!(
        normalize_pending_vault_keys(Some(vec![PendingVaultKeyEntry {
            vault_id: "vault_pending_limit".to_string(),
            encrypted_vault_key: oversized.clone(),
            vault_key_version: 1,
        }]))
        .is_err()
    );
}

#[test]
fn ensure_team_admin_rejects_members() {
    assert!(ensure_team_admin(TeamRole::Owner).is_ok());
    assert!(ensure_team_admin(TeamRole::Admin).is_ok());

    let error = ensure_team_admin(TeamRole::Member).unwrap_err();
    assert_eq!(error.code, AppErrorCode::Forbidden);
    assert_eq!(error.message, "Insufficient permissions");
}

#[test]
fn generate_secure_token_returns_32_url_safe_characters() {
    let token = generate_secure_token();

    assert_eq!(token.len(), 32);
    assert!(token
        .chars()
        .all(|character| character.is_ascii_alphanumeric()));
}

#[tokio::test]
async fn team_protected_handlers_require_authentication() {
    with_api_test_app("team_auth_matrix", |app| async move {
        for (method, path, payload) in [
            (Method::GET, "/api/v1/teams/current", None),
            (Method::GET, "/api/v1/teams/team_test", None),
            (Method::GET, "/api/v1/teams/team_test/vaults", None),
            (
                Method::POST,
                "/api/v1/teams",
                Some(json!({ "name": "Example Team" })),
            ),
            (
                Method::PATCH,
                "/api/v1/teams/team_test",
                Some(json!({ "name": "Updated Team" })),
            ),
            (
                Method::PUT,
                "/api/v1/teams/team_test/image",
                Some(json!({})),
            ),
            (Method::DELETE, "/api/v1/teams/team_test/image", None),
            (Method::DELETE, "/api/v1/teams/team_test", None),
            (Method::GET, "/api/v1/teams/team_test/members", None),
            (Method::GET, "/api/v1/teams/team_test/invitations", None),
            (Method::GET, "/api/v1/users/me/team-invitations", None),
            (
                Method::POST,
                "/api/v1/teams/team_test/invitations",
                Some(json!({ "email": "invitee@example.com" })),
            ),
            (
                Method::POST,
                "/api/v1/public/team-invitations/A234567890123456789012345678901/accept",
                None,
            ),
            (
                Method::DELETE,
                "/api/v1/teams/team_test/invitations/invitation_test",
                None,
            ),
            (
                Method::POST,
                "/api/v1/teams/team_test/invitations/invitation_test/resend",
                None,
            ),
            (
                Method::POST,
                "/api/v1/public/team-invitations/A234567890123456789012345678901/decline",
                None,
            ),
            (
                Method::DELETE,
                "/api/v1/teams/team_test/members/user_test",
                None,
            ),
        ] {
            let response = app
                .api_json(method, path, payload, unauthenticated_json_headers())
                .await;

            response.assert_contract_status();
            assert_transport_error(
                &response.body,
                "UNAUTHORIZED",
                "A valid bearer session is required.",
            );
        }
    })
    .await;
}

#[tokio::test]
async fn team_handlers_reject_malformed_request_input() {
    with_api_test_app("team_bad_params", |app| async move {
        let token_response = app
            .api_json(
                Method::GET,
                &format!("/api/v1/public/team-invitations/{}", "missing-token"),
                None,
                unauthenticated_json_headers(),
            )
            .await;
        token_response.assert_contract_status();
        assert_invalid_params_error(&token_response.body);
    })
    .await;
}

#[tokio::test]
async fn team_invitation_lookup_send_list_pending_cancel_and_resend_paths() {
    with_api_test_app("team_invite_manage", |app| async move {
        let fixture = build_team_router_fixture(&app.pool).await;
        let owner_session = app.issue_session(&fixture.owner_user_id).await;
        let owner_headers = authenticated_json_headers(&owner_session.token);

        let send_response = app
            .api_json(
                Method::POST,
                &format!("/api/v1/teams/{}/invitations", fixture.team_id),
                Some(json!({

                    "email": "team-invitee@example.com",
                    "pendingVaultKeys": [{
                        "vaultId": fixture.accessible_vault_id,
                        "encryptedVaultKey": "invitee-wrapped-key",
                        "vaultKeyVersion": 1
                    }]
                })),
                owner_headers.clone(),
            )
            .await;
        send_response.assert_contract_status();
        assert_eq!(
            send_response.body["existingUserPublicKey"],
            json!("public-key")
        );
        assert_eq!(
            send_response.body["existingUserId"],
            json!(fixture.invitee_user_id)
        );
        let invitation_id = send_response.body["invitationId"]
            .as_str()
            .expect("invitation id should exist")
            .to_string();
        let invitation_token = send_response.body["token"]
            .as_str()
            .expect("invitation token should exist")
            .to_string();

        let list_response = app
            .api_json(
                Method::GET,
                &format!("/api/v1/teams/{}/invitations", fixture.team_id),
                None,
                owner_headers.clone(),
            )
            .await;
        list_response.assert_contract_status();
        assert_eq!(
            list_response.body["items"][0]["id"],
            json!(invitation_id.clone())
        );

        let invitee_session = app.issue_session(&fixture.invitee_user_id).await;
        let pending_response = app
            .api_json(
                Method::GET,
                "/api/v1/users/me/team-invitations",
                None,
                authenticated_json_headers(&invitee_session.token),
            )
            .await;
        pending_response.assert_contract_status();
        // The pending list addresses the invitation by id: the raw token is no
        // longer readable back out of the database.
        assert_eq!(
            pending_response.body["items"][0]["id"],
            json!(invitation_id.clone())
        );
        assert!(pending_response.body["items"][0]["token"].is_null());

        let public_lookup = app
            .api_json(
                Method::GET,
                &format!(
                    "/api/v1/public/team-invitations/{}",
                    invitation_token.clone()
                ),
                None,
                unauthenticated_json_headers(),
            )
            .await;
        public_lookup.assert_contract_status();
        assert_eq!(public_lookup.body["status"], json!("pending"));
        assert_eq!(public_lookup.body["teamId"], json!(fixture.team_id.clone()));

        let invalid_token_response = app
            .api_json(
                Method::GET,
                &format!("/api/v1/public/team-invitations/{}", "short-token"),
                None,
                unauthenticated_json_headers(),
            )
            .await;
        invalid_token_response.assert_contract_status();
        assert_handler_error(&invalid_token_response.body, "BAD_REQUEST", "Invalid token");

        let missing_token = "0123456789abcdefghijklmnopqrstuv";
        let missing_response = app
            .api_json(
                Method::GET,
                &format!("/api/v1/public/team-invitations/{}", missing_token),
                None,
                unauthenticated_json_headers(),
            )
            .await;
        missing_response.assert_contract_status();
        assert_handler_error(&missing_response.body, "NOT_FOUND", "Invitation not found");

        seed_team_invitation(
            &app.pool,
            "team_invitation_expired",
            &fixture.team_id,
            "team-decline@example.com",
            "member",
            &fixture.owner_user_id,
            "ZXCVBNMASDFGHJKLQWERTYUIOP123456",
            None,
            OffsetDateTime::now_utc() - Duration::days(1),
        )
        .await;
        let expired_lookup = app
            .api_json(
                Method::GET,
                &format!(
                    "/api/v1/public/team-invitations/{}",
                    "ZXCVBNMASDFGHJKLQWERTYUIOP123456"
                ),
                None,
                unauthenticated_json_headers(),
            )
            .await;
        expired_lookup.assert_contract_status();
        assert_eq!(expired_lookup.body["status"], json!("expired"));

        let member_session = app.issue_session(&fixture.member_user_id).await;
        let forbidden_list = app
            .api_json(
                Method::GET,
                &format!("/api/v1/teams/{}/invitations", fixture.team_id),
                None,
                authenticated_json_headers(&member_session.token),
            )
            .await;
        forbidden_list.assert_contract_status();
        assert_handler_error(
            &forbidden_list.body,
            "FORBIDDEN",
            "Insufficient permissions",
        );

        query("UPDATE team_invitation SET expires_at = $1 WHERE id = $2")
            .bind(OffsetDateTime::now_utc() - Duration::hours(1))
            .bind(&invitation_id)
            .execute(&app.pool)
            .await
            .expect("invitation should update");
        let resend_response = app
            .api_json(
                Method::POST,
                &format!(
                    "/api/v1/teams/{}/invitations/{}/resend",
                    fixture.team_id,
                    invitation_id.clone()
                ),
                None,
                owner_headers.clone(),
            )
            .await;
        resend_response.assert_contract_status();
        assert_eq!(
            resend_response.body["invitationId"],
            json!(invitation_id.clone())
        );
        assert!(
            resend_response.body["token"].is_string(),
            "resend must hand back the rotated invite token"
        );
        let resent_expires_at = query_scalar::<_, OffsetDateTime>(
            "SELECT expires_at FROM team_invitation WHERE id = $1",
        )
        .bind(&invitation_id)
        .fetch_one(&app.pool)
        .await
        .expect("resent invitation should exist");
        assert!(resent_expires_at > OffsetDateTime::now_utc());

        let cancel_response = app
            .api_json(
                Method::DELETE,
                &format!(
                    "/api/v1/teams/{}/invitations/{}",
                    fixture.team_id,
                    invitation_id.clone()
                ),
                None,
                owner_headers,
            )
            .await;
        cancel_response.assert_contract_status();
        assert_eq!(cancel_response.body["success"], json!(true));
        let invitation_exists =
            query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM team_invitation WHERE id = $1)")
                .bind(&invitation_id)
                .fetch_one(&app.pool)
                .await
                .expect("cancel existence query should succeed");
        assert!(!invitation_exists);
    })
    .await;
}

#[tokio::test]
async fn team_list_get_create_and_update_paths() {
    with_team_storage_test_app("team_core_mutations", |app| async move {
        let fixture = build_team_router_fixture(&app.pool).await;
        let owner_session = app.issue_session(&fixture.owner_user_id).await;
        let owner_headers = authenticated_json_headers(&owner_session.token);

        let list_response = app
            .api_json(
                Method::GET,
                "/api/v1/teams/current",
                None,
                owner_headers.clone(),
            )
            .await;
        list_response.assert_contract_status();
        assert_eq!(list_response.body["id"], json!(fixture.team_id.clone()));
        assert_eq!(list_response.body["memberCount"], json!("2"));

        let no_team_session = app.issue_session(&fixture.no_team_user_id).await;
        let no_team_list = app
            .api_json(
                Method::GET,
                "/api/v1/teams/current",
                None,
                authenticated_json_headers(&no_team_session.token),
            )
            .await;
        no_team_list.assert_contract_status();
        assert_handler_error(&no_team_list.body, "NOT_FOUND", "User has no team");

        let get_response = app
            .api_json(
                Method::GET,
                &format!("/api/v1/teams/{}", fixture.team_id),
                None,
                owner_headers.clone(),
            )
            .await;
        get_response.assert_contract_status();
        assert_eq!(
            get_response.body["ownerId"],
            json!(fixture.owner_user_id.clone())
        );
        assert_eq!(get_response.body["userRole"], json!("owner"));

        let outsider_session = app.issue_session(&fixture.outsider_user_id).await;
        let forbidden_get = app
            .api_json(
                Method::GET,
                &format!("/api/v1/teams/{}", fixture.team_id),
                None,
                authenticated_json_headers(&outsider_session.token),
            )
            .await;
        forbidden_get.assert_contract_status();
        assert_handler_error(
            &forbidden_get.body,
            "FORBIDDEN",
            "You are not a member of this team",
        );

        let create_response = app
            .api_json(
                Method::POST,
                "/api/v1/teams",
                Some(json!({ "name": "Manual Team" })),
                owner_headers.clone(),
            )
            .await;
        create_response.assert_contract_status();
        assert_handler_error(
            &create_response.body,
            "BAD_REQUEST",
            "Teams are automatically created on signup. Contact support to upgrade your team type.",
        );

        let member_session = app.issue_session(&fixture.member_user_id).await;
        let forbidden_update = app
            .api_json(
                Method::PATCH,
                &format!("/api/v1/teams/{}", fixture.team_id),
                Some(json!({

                    "name": "Forbidden Rename"
                })),
                authenticated_json_headers(&member_session.token),
            )
            .await;
        forbidden_update.assert_contract_status();
        assert_handler_error(
            &forbidden_update.body,
            "FORBIDDEN",
            "Insufficient permissions",
        );

        let update_response = app
            .api_json(
                Method::PATCH,
                &format!("/api/v1/teams/{}", fixture.team_id),
                Some(json!({

                    "name": "Renamed Router Team"
                })),
                owner_headers.clone(),
            )
            .await;
        update_response.assert_contract_status();
        assert_eq!(update_response.body["success"], json!(true));
        let updated_name = query_scalar::<_, String>("SELECT name FROM team WHERE id = $1")
            .bind(&fixture.team_id)
            .fetch_one(&app.pool)
            .await
            .expect("team name should load");
        assert_eq!(updated_name, "Renamed Router Team");
    })
    .await;
}

#[tokio::test]
async fn team_vault_and_member_queries() {
    with_api_test_app("team_query_paths", |app| async move {
        let fixture = build_team_router_fixture(&app.pool).await;
        let owner_session = app.issue_session(&fixture.owner_user_id).await;
        let owner_headers = authenticated_json_headers(&owner_session.token);

        let vaults_response = app
            .api_json(
                Method::GET,
                &format!("/api/v1/teams/{}/vaults", fixture.team_id),
                None,
                owner_headers.clone(),
            )
            .await;
        vaults_response.assert_contract_status();
        assert_eq!(
            vaults_response
                .body
                .get("items")
                .and_then(Value::as_array)
                .expect("vaults should be an array")
                .len(),
            1
        );
        assert_eq!(
            vaults_response.body["items"][0]["encryptedVaultKey"],
            json!("owner-accessible-key")
        );

        let member_session = app.issue_session(&fixture.member_user_id).await;
        let forbidden_vaults = app
            .api_json(
                Method::GET,
                &format!("/api/v1/teams/{}/vaults", fixture.team_id),
                None,
                authenticated_json_headers(&member_session.token),
            )
            .await;
        forbidden_vaults.assert_contract_status();
        assert_handler_error(
            &forbidden_vaults.body,
            "FORBIDDEN",
            "Insufficient permissions",
        );

        let members_response = app
            .api_json(
                Method::GET,
                &format!("/api/v1/teams/{}/members", fixture.team_id),
                None,
                owner_headers.clone(),
            )
            .await;
        members_response.assert_contract_status();
        let members = members_response
            .body
            .get("items")
            .and_then(Value::as_array)
            .expect("members should be an array");
        assert_eq!(members.len(), 2);
        assert!(members
            .iter()
            .any(|member| member["role"] == json!("owner")));
        assert!(members
            .iter()
            .any(|member| member["role"] == json!("member")));

        let outsider_session = app.issue_session(&fixture.outsider_user_id).await;
        let forbidden_members = app
            .api_json(
                Method::GET,
                &format!("/api/v1/teams/{}/members", fixture.team_id),
                None,
                authenticated_json_headers(&outsider_session.token),
            )
            .await;
        forbidden_members.assert_contract_status();
        assert_handler_error(
            &forbidden_members.body,
            "FORBIDDEN",
            "You are not a member of this team",
        );
    })
    .await;
}

/// Finding 5c: `team_invitation.token_hash` must never hold the invite token
/// itself. The raw token is returned once to the inviter (for the emailed link)
/// and is still redeemable, but a database read discloses only a digest.
#[tokio::test]
async fn team_invitation_token_is_stored_hashed_and_still_accepts() {
    with_api_test_app("team_invitation_token_hashed", |app| async move {
        let fixture = build_team_router_fixture(&app.pool).await;
        let owner_session = app.issue_session(&fixture.owner_user_id).await;
        let owner_headers = authenticated_json_headers(&owner_session.token);

        let send_response = app
            .api_json(
                Method::POST,
                &format!("/api/v1/teams/{}/invitations", fixture.team_id),
                Some(json!({

                    "email": "team-accept@example.com"
                })),
                owner_headers,
            )
            .await;
        send_response.assert_contract_status();
        let invitation_id = send_response.body["invitationId"]
            .as_str()
            .expect("invitation id should exist")
            .to_string();
        let token = send_response.body["token"]
            .as_str()
            .expect("invitation token should exist")
            .to_string();

        let stored =
            query_scalar::<_, String>("SELECT token_hash FROM team_invitation WHERE id = $1")
                .bind(&invitation_id)
                .fetch_one(&app.pool)
                .await
                .expect("invitation should load");
        assert_ne!(stored, token, "the raw invite token must not be persisted");
        assert_eq!(stored, hash_token(&token));
        assert_eq!(stored.len(), 64);

        // The stored digest is not a bearer token: replaying it must not resolve.
        let replayed = app
            .api_json(
                Method::GET,
                &format!("/api/v1/public/team-invitations/{}", stored),
                None,
                unauthenticated_json_headers(),
            )
            .await;
        assert_handler_error(&replayed.body, "BAD_REQUEST", "Invalid token");

        // A well-formed but wrong token still fails.
        let wrong = app
            .api_json(
                Method::GET,
                &format!(
                    "/api/v1/public/team-invitations/{}",
                    "0123456789abcdefghijklmnopqrstuv"
                ),
                None,
                unauthenticated_json_headers(),
            )
            .await;
        assert_handler_error(&wrong.body, "NOT_FOUND", "Invitation not found");

        // The raw token from the emailed link still resolves and accepts.
        let lookup = app
            .api_json(
                Method::GET,
                &format!("/api/v1/public/team-invitations/{}", token.clone()),
                None,
                unauthenticated_json_headers(),
            )
            .await;
        assert_eq!(lookup.body["status"], json!("pending"));

        let accept_session = app.issue_session(&fixture.accept_user_id).await;
        let accepted = app
            .api_json(
                Method::POST,
                &format!("/api/v1/public/team-invitations/{}/accept", token),
                None,
                authenticated_json_headers(&accept_session.token),
            )
            .await;
        assert_eq!(accepted.body["teamId"], json!(fixture.team_id.clone()));
    })
    .await;
}

/// Regression: resending must mint a brand new token. Only the digest of the
/// original token is stored, so reviving the row without rotating leaves a
/// `pending` invitation whose link nobody can produce. The caller therefore gets
/// a fresh raw token back, and the previous one must stop working.
#[tokio::test]
async fn team_invitation_resend_rotates_token_and_returns_a_working_link() {
    with_api_test_app("team_invitation_resend_rotates", |app| async move {
        let fixture = build_team_router_fixture(&app.pool).await;
        let owner_session = app.issue_session(&fixture.owner_user_id).await;
        let owner_headers = authenticated_json_headers(&owner_session.token);

        let send_response = app
            .api_json(
                Method::POST,
                &format!("/api/v1/teams/{}/invitations", fixture.team_id),
                Some(json!({

                    "email": "team-accept@example.com"
                })),
                owner_headers.clone(),
            )
            .await;
        send_response.assert_contract_status();
        let invitation_id = send_response.body["invitationId"]
            .as_str()
            .expect("invitation id should exist")
            .to_string();
        let original_token = send_response.body["token"]
            .as_str()
            .expect("invitation token should exist")
            .to_string();

        let hash_before =
            query_scalar::<_, String>("SELECT token_hash FROM team_invitation WHERE id = $1")
                .bind(&invitation_id)
                .fetch_one(&app.pool)
                .await
                .expect("invitation should load");

        let resend_response = app
            .api_json(
                Method::POST,
                &format!(
                    "/api/v1/teams/{}/invitations/{}/resend",
                    fixture.team_id,
                    invitation_id.clone()
                ),
                None,
                owner_headers,
            )
            .await;
        resend_response.assert_contract_status();
        assert_eq!(
            resend_response.body["invitationId"],
            json!(invitation_id.clone())
        );
        let rotated_token = resend_response.body["token"]
            .as_str()
            .expect("resend should return a fresh invitation token")
            .to_string();
        assert_ne!(
            rotated_token, original_token,
            "resend must not hand back the token it was given at creation time"
        );

        let hash_after =
            query_scalar::<_, String>("SELECT token_hash FROM team_invitation WHERE id = $1")
                .bind(&invitation_id)
                .fetch_one(&app.pool)
                .await
                .expect("invitation should load");
        assert_ne!(
            hash_after, hash_before,
            "resend must rotate the stored token digest"
        );
        assert_eq!(hash_after, hash_token(&rotated_token));
        assert_ne!(
            hash_after, rotated_token,
            "the raw invite token must not be persisted"
        );

        // The link handed out before the resend is dead.
        let stale_lookup = app
            .api_json(
                Method::GET,
                &format!("/api/v1/public/team-invitations/{}", original_token.clone()),
                None,
                unauthenticated_json_headers(),
            )
            .await;
        assert_handler_error(&stale_lookup.body, "NOT_FOUND", "Invitation not found");

        let accept_session = app.issue_session(&fixture.accept_user_id).await;
        let stale_accept = app
            .api_json(
                Method::POST,
                &format!("/api/v1/public/team-invitations/{}/accept", original_token),
                None,
                authenticated_json_headers(&accept_session.token),
            )
            .await;
        assert_handler_error(
            &stale_accept.body,
            "NOT_FOUND",
            "Invitation not found or already used",
        );

        // The link built from the resend response works end to end.
        let fresh_lookup = app
            .api_json(
                Method::GET,
                &format!("/api/v1/public/team-invitations/{}", rotated_token.clone()),
                None,
                unauthenticated_json_headers(),
            )
            .await;
        assert_eq!(fresh_lookup.body["status"], json!("pending"));

        let accepted = app
            .api_json(
                Method::POST,
                &format!("/api/v1/public/team-invitations/{}/accept", rotated_token),
                None,
                authenticated_json_headers(&accept_session.token),
            )
            .await;
        assert_eq!(accepted.body["teamId"], json!(fixture.team_id.clone()));
    })
    .await;
}

/// Regression: an invitation that already lapsed is the main reason an admin hits
/// resend. It must come back as `pending` with a token the admin can actually
/// hand out, not with the unreachable digest it was stored with.
#[tokio::test]
async fn team_invitation_resend_revives_expired_invitation_with_a_fresh_token() {
    with_api_test_app("team_invitation_resend_expired", |app| async move {
        let fixture = build_team_router_fixture(&app.pool).await;
        let invitation_id = "team_invitation_resend_expired";
        let original_token = "ZXCVBNMASDFGHJKLQWERTYUIOP123456";
        seed_team_invitation(
            &app.pool,
            invitation_id,
            &fixture.team_id,
            "team-accept@example.com",
            "member",
            &fixture.owner_user_id,
            original_token,
            None,
            OffsetDateTime::now_utc() - Duration::days(1),
        )
        .await;
        query("UPDATE team_invitation SET status = 'expired' WHERE id = $1")
            .bind(invitation_id)
            .execute(&app.pool)
            .await
            .expect("invitation should expire");

        let owner_session = app.issue_session(&fixture.owner_user_id).await;
        let resend_response = app
            .api_json(
                Method::POST,
                &format!(
                    "/api/v1/teams/{}/invitations/{}/resend",
                    fixture.team_id, invitation_id
                ),
                None,
                authenticated_json_headers(&owner_session.token),
            )
            .await;
        resend_response.assert_contract_status();
        let rotated_token = resend_response.body["token"]
            .as_str()
            .expect("resend should return a fresh invitation token")
            .to_string();
        assert_ne!(rotated_token, original_token);

        let stored =
            query_scalar::<_, String>("SELECT token_hash FROM team_invitation WHERE id = $1")
                .bind(invitation_id)
                .fetch_one(&app.pool)
                .await
                .expect("invitation should load");
        assert_eq!(stored, hash_token(&rotated_token));
        assert_ne!(stored, hash_token(original_token));

        let stale_lookup = app
            .api_json(
                Method::GET,
                &format!("/api/v1/public/team-invitations/{}", original_token),
                None,
                unauthenticated_json_headers(),
            )
            .await;
        assert_handler_error(&stale_lookup.body, "NOT_FOUND", "Invitation not found");

        let accept_session = app.issue_session(&fixture.accept_user_id).await;
        let accepted = app
            .api_json(
                Method::POST,
                &format!("/api/v1/public/team-invitations/{}/accept", rotated_token),
                None,
                authenticated_json_headers(&accept_session.token),
            )
            .await;
        assert_eq!(accepted.body["teamId"], json!(fixture.team_id.clone()));
    })
    .await;
}

/// Finding 5c follow-on: the in-app pending list can no longer hand back the raw
/// token, so accepting/declining from it addresses the invitation by id.
#[tokio::test]
async fn team_invitation_accept_and_decline_by_id_paths() {
    with_api_test_app("team_accept_decline_by_id", |app| async move {
        let fixture = build_team_router_fixture(&app.pool).await;
        let owner_session = app.issue_session(&fixture.owner_user_id).await;
        let owner_headers = authenticated_json_headers(&owner_session.token);

        let accept_invitation = app
            .api_json(
                Method::POST,
                &format!("/api/v1/teams/{}/invitations", fixture.team_id),
                Some(json!({

                    "email": "team-accept@example.com"
                })),
                owner_headers.clone(),
            )
            .await;
        let accept_invitation_id = accept_invitation.body["invitationId"]
            .as_str()
            .expect("accept invitation id should exist")
            .to_string();

        // Someone else's invitation id is not a credential.
        let wrong_user_session = app.issue_session(&fixture.no_team_user_id).await;
        let wrong_user_accept = app
            .api_json(
                Method::POST,
                &format!(
                    "/api/v1/users/me/team-invitations/{}/accept",
                    accept_invitation_id.clone()
                ),
                None,
                authenticated_json_headers(&wrong_user_session.token),
            )
            .await;
        assert_handler_error(
            &wrong_user_accept.body,
            "FORBIDDEN",
            "This invitation is not for you",
        );

        let unknown_accept = app
            .api_json(
                Method::POST,
                &format!(
                    "/api/v1/users/me/team-invitations/{}/accept",
                    "team_invitation_missing"
                ),
                None,
                authenticated_json_headers(&wrong_user_session.token),
            )
            .await;
        assert_handler_error(
            &unknown_accept.body,
            "NOT_FOUND",
            "Invitation not found or already used",
        );

        let accept_user_session = app.issue_session(&fixture.accept_user_id).await;
        let accepted = app
            .api_json(
                Method::POST,
                &format!(
                    "/api/v1/users/me/team-invitations/{}/accept",
                    accept_invitation_id.clone()
                ),
                None,
                authenticated_json_headers(&accept_user_session.token),
            )
            .await;
        assert_eq!(accepted.body["teamId"], json!(fixture.team_id.clone()));
        let accepted_status =
            query_scalar::<_, String>("SELECT status::text FROM team_invitation WHERE id = $1")
                .bind(&accept_invitation_id)
                .fetch_one(&app.pool)
                .await
                .expect("accepted invitation status should load");
        assert_eq!(accepted_status, "accepted");

        let decline_invitation = app
            .api_json(
                Method::POST,
                &format!("/api/v1/teams/{}/invitations", fixture.team_id),
                Some(json!({

                    "email": "team-decline@example.com"
                })),
                owner_headers,
            )
            .await;
        let decline_invitation_id = decline_invitation.body["invitationId"]
            .as_str()
            .expect("decline invitation id should exist")
            .to_string();

        let decline_user_session = app.issue_session(&fixture.decline_user_id).await;
        let declined = app
            .api_json(
                Method::POST,
                &format!(
                    "/api/v1/users/me/team-invitations/{}/decline",
                    decline_invitation_id.clone()
                ),
                None,
                authenticated_json_headers(&decline_user_session.token),
            )
            .await;
        assert_eq!(declined.body["success"], json!(true));
        let declined_status =
            query_scalar::<_, String>("SELECT status::text FROM team_invitation WHERE id = $1")
                .bind(&decline_invitation_id)
                .fetch_one(&app.pool)
                .await
                .expect("declined invitation status should load");
        assert_eq!(declined_status, "declined");
    })
    .await;
}

/// The inviter may lose the Vault, or withdraw the Invitation, right before it is accepted.
#[tokio::test]
async fn accepting_an_invitation_checks_it_when_its_turn_comes() {
    for (change, expected) in [
        ("DELETE FROM team_invitation", StatusCode::NOT_FOUND),
        (
            "UPDATE vault_key SET role = 'read-only'",
            StatusCode::FORBIDDEN,
        ),
    ] {
        with_api_test_app("team_accept_order", |app| async move {
            let fixture = build_team_router_fixture(&app.pool).await;
            let owner = &fixture.owner_user_id;
            seed_vault(&app.pool, "invite-vault", "Vault", "team", owner, Some(&fixture.team_id)).await;
            seed_vault_key(&app.pool, "invite-key", "invite-vault", owner, "wrapped", "owner").await;
            let owner_session = app.issue_session(owner).await;
            let invitation = app
                .api_json(
                    Method::POST,
                    &format!("/api/v1/teams/{}/invitations", fixture.team_id),
                    Some(json!({
                        "email": "team-accept@example.com",
                        "pendingVaultKeys": [{ "vaultId": "invite-vault", "encryptedVaultKey": "wrapped", "vaultKeyVersion": 1 }]
                    })),
                    authenticated_json_headers(&owner_session.token),
                )
                .await;
            let session = app.issue_session(&fixture.accept_user_id).await;
            let path = format!(
                "/api/v1/users/me/team-invitations/{}/accept",
                invitation.body["invitationId"].as_str().unwrap()
            );
            let accept = app.api_json(
                Method::POST,
                &path,
                None,
                authenticated_json_headers(&session.token),
            );

            let answer = overtaken_by(&app.pool, change, accept).await;

            assert_eq!(answer.status, expected, "{}", answer.body);
            let keys: i64 = query_scalar("SELECT COUNT(*) FROM vault_key WHERE user_id = $1")
                .bind(&fixture.accept_user_id)
                .fetch_one(&app.pool)
                .await
                .unwrap();
            assert_eq!(keys, 0);
        })
        .await;
    }
}

/// A key that was replaced after the Invitation was sent opens nothing. The person joins without that
/// Vault, and whoever manages it can see that until they add the person.
#[tokio::test]
async fn an_accepted_invitation_leaves_out_a_vault_whose_key_was_replaced() {
    with_api_test_app("team_accept_skips_vault", |app| async move {
        let fixture = build_team_router_fixture(&app.pool).await;
        let (owner, joining) = (&fixture.owner_user_id, &fixture.accept_user_id);
        for vault in ["replaced-vault", "current-vault"] {
            seed_vault(&app.pool, vault, vault, "team", owner, Some(&fixture.team_id)).await;
            seed_vault_key(&app.pool, &format!("key-{vault}"), vault, owner, "wrapped", "owner").await;
        }
        let owner_session = app.issue_session(owner).await;
        let owner_headers = || authenticated_json_headers(&owner_session.token);
        let invitation = app
            .api_json(
                Method::POST,
                &format!("/api/v1/teams/{}/invitations", fixture.team_id),
                Some(json!({
                    "email": "team-accept@example.com",
                    "pendingVaultKeys": [
                        { "vaultId": "replaced-vault", "encryptedVaultKey": "old", "vaultKeyVersion": 1 },
                        { "vaultId": "current-vault", "encryptedVaultKey": "current", "vaultKeyVersion": 1 }
                    ]
                })),
                owner_headers(),
            )
            .await;
        let session = app.issue_session(joining).await;
        let path = format!(
            "/api/v1/users/me/team-invitations/{}/accept",
            invitation.body["invitationId"].as_str().unwrap()
        );
        let accept = app.api_json(
            Method::POST,
            &path,
            None,
            authenticated_json_headers(&session.token),
        );

        let answer = overtaken_by(
            &app.pool,
            "UPDATE vault SET key_version = 2 WHERE id = 'replaced-vault'",
            accept,
        )
        .await;

        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        let joined: Vec<String> = query_scalar("SELECT vault_id FROM vault_key WHERE user_id = $1")
            .bind(joining)
            .fetch_all(&app.pool)
            .await
            .unwrap();
        assert_eq!(joined, ["current-vault"]);

        let members = format!("/api/v1/teams/{}/members", fixture.team_id);
        let skipped = |headers| {
            let (app, members) = (&app, &members);
            async move {
                let page = app.api_json(Method::GET, members, None, headers).await;
                page.assert_contract_status();
                page.body["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|member| member["userId"] == json!(joining))
                    .unwrap()["skippedVaults"]
                    .clone()
            }
        };
        assert_eq!(skipped(owner_headers()).await, json!(["replaced-vault"]));
        // The name of a Vault is only for people who manage it.
        let own = authenticated_json_headers(&session.token);
        assert_eq!(skipped(own).await, json!([]));

        let added = app
            .api_json(
                Method::PUT,
                &format!("/api/v1/vaults/replaced-vault/members/{joining}"),
                Some(json!({ "role": "member", "encryptedVaultKey": "new", "vaultKeyVersion": 2 })),
                owner_headers(),
            )
            .await;
        assert_eq!(added.status, StatusCode::OK, "{}", added.body);
        assert_eq!(skipped(owner_headers()).await, json!([]));
    })
    .await;
}

#[tokio::test]
async fn team_invitation_accept_and_decline_paths() {
    with_api_test_app("team_accept_decline", |app| async move {
        let fixture = build_team_router_fixture(&app.pool).await;
        let owner_session = app.issue_session(&fixture.owner_user_id).await;
        let owner_headers = authenticated_json_headers(&owner_session.token);

        let accept_invitation = app
            .api_json(
                Method::POST,
                &format!("/api/v1/teams/{}/invitations", fixture.team_id),
                Some(json!({

                    "email": "team-accept@example.com",
                    "pendingVaultKeys": [{
                        "vaultId": fixture.accessible_vault_id,
                        "encryptedVaultKey": "accepted-user-key",
                        "vaultKeyVersion": 1
                    }]
                })),
                owner_headers.clone(),
            )
            .await;
        accept_invitation.assert_contract_status();
        let accept_invitation_id = accept_invitation.body["invitationId"]
            .as_str()
            .expect("accept invitation id should exist")
            .to_string();
        let accept_token = accept_invitation.body["token"]
            .as_str()
            .expect("accept token should exist")
            .to_string();

        let wrong_user_session = app.issue_session(&fixture.no_team_user_id).await;
        let wrong_user_accept = app
            .api_json(
                Method::POST,
                &format!(
                    "/api/v1/public/team-invitations/{}/accept",
                    accept_token.clone()
                ),
                None,
                authenticated_json_headers(&wrong_user_session.token),
            )
            .await;
        wrong_user_accept.assert_contract_status();
        assert_handler_error(
            &wrong_user_accept.body,
            "FORBIDDEN",
            "This invitation is not for you",
        );

        let accept_user_session = app.issue_session(&fixture.accept_user_id).await;
        let accept_response = app
            .api_json(
                Method::POST,
                &format!(
                    "/api/v1/public/team-invitations/{}/accept",
                    accept_token.clone()
                ),
                None,
                authenticated_json_headers(&accept_user_session.token),
            )
            .await;
        accept_response.assert_contract_status();
        assert_eq!(
            accept_response.body["teamId"],
            json!(fixture.team_id.clone())
        );
        let accepted_team_id =
            query_scalar::<_, Option<String>>("SELECT team_id FROM \"user\" WHERE id = $1")
                .bind(&fixture.accept_user_id)
                .fetch_one(&app.pool)
                .await
                .expect("accepted user team should load");
        let accepted_role =
            query_scalar::<_, String>("SELECT role::text FROM \"user\" WHERE id = $1")
                .bind(&fixture.accept_user_id)
                .fetch_one(&app.pool)
                .await
                .expect("accepted user role should load");
        let accepted_vault_role = query_scalar::<_, String>(
            "SELECT role::text FROM vault_key WHERE vault_id = $1 AND user_id = $2",
        )
        .bind(&fixture.accessible_vault_id)
        .bind(&fixture.accept_user_id)
        .fetch_one(&app.pool)
        .await
        .expect("accepted vault key should load");
        let accepted_status =
            query_scalar::<_, String>("SELECT status::text FROM team_invitation WHERE id = $1")
                .bind(&accept_invitation_id)
                .fetch_one(&app.pool)
                .await
                .expect("accepted invitation status should load");
        assert_eq!(accepted_team_id, Some(fixture.team_id.clone()));
        assert_eq!(accepted_role, "member");
        assert_eq!(accepted_vault_role, "member");
        assert_eq!(accepted_status, "accepted");

        let decline_invitation = app
            .api_json(
                Method::POST,
                &format!("/api/v1/teams/{}/invitations", fixture.team_id),
                Some(json!({

                    "email": "team-decline@example.com"
                })),
                owner_headers,
            )
            .await;
        decline_invitation.assert_contract_status();
        let decline_invitation_id = decline_invitation.body["invitationId"]
            .as_str()
            .expect("decline invitation id should exist")
            .to_string();
        let decline_token = decline_invitation.body["token"]
            .as_str()
            .expect("decline token should exist")
            .to_string();

        let decline_user_session = app.issue_session(&fixture.decline_user_id).await;
        let decline_response = app
            .api_json(
                Method::POST,
                &format!("/api/v1/public/team-invitations/{}/decline", decline_token),
                None,
                authenticated_json_headers(&decline_user_session.token),
            )
            .await;
        decline_response.assert_contract_status();
        assert_eq!(decline_response.body["success"], json!(true));
        let declined_status =
            query_scalar::<_, String>("SELECT status::text FROM team_invitation WHERE id = $1")
                .bind(&decline_invitation_id)
                .fetch_one(&app.pool)
                .await
                .expect("declined invitation status should load");
        assert_eq!(declined_status, "declined");
    })
    .await;
}

#[tokio::test]
async fn team_delete_paths() {
    with_api_test_app_state(
        "team_delete_self_hosted",
        |state| with_deployment_mode(state, DeploymentMode::SelfHosted),
        |app| async move {
            let fixture = build_team_router_fixture(&app.pool).await;
            let owner_session = app.issue_session(&fixture.owner_user_id).await;
            let response = app
                .api_json(
                    Method::DELETE,
                    &format!("/api/v1/teams/{}", fixture.team_id),
                    None,
                    authenticated_json_headers(&owner_session.token),
                )
                .await;
            response.assert_contract_status();
            assert_handler_error(
                &response.body,
                "BAD_REQUEST",
                "Team deletion is disabled in self-hosted mode. This instance uses a single team.",
            );
        },
    )
    .await;

    with_api_test_app("team_delete", |app| async move {
        let fixture = build_team_router_fixture(&app.pool).await;

        let member_session = app.issue_session(&fixture.member_user_id).await;
        let forbidden_delete = app
            .api_json(
                Method::DELETE,
                &format!("/api/v1/teams/{}", fixture.team_id),
                None,
                authenticated_json_headers(&member_session.token),
            )
            .await;
        forbidden_delete.assert_contract_status();
        assert_handler_error(
            &forbidden_delete.body,
            "FORBIDDEN",
            "Only the team owner can delete the team",
        );

        let owner_session = app.issue_session(&fixture.owner_user_id).await;
        let members_blocked = app
            .api_json(
                Method::DELETE,
                &format!("/api/v1/teams/{}", fixture.team_id),
                None,
                authenticated_json_headers(&owner_session.token),
            )
            .await;
        members_blocked.assert_contract_status();
        assert_handler_error(
            &members_blocked.body,
            "BAD_REQUEST",
            "Team deletion is blocked until the owner is the only remaining member.",
        );

        let vault_owner_id = "team_delete_vault_owner";
        let vault_team_id = "team_delete_vault_team";
        seed_user(
            &app.pool,
            vault_owner_id,
            "Vault Delete Owner",
            "team-delete-vault-owner@example.com",
        )
        .await;
        seed_team(
            &app.pool,
            vault_team_id,
            "Vault Delete Team",
            vault_owner_id,
            "organization",
            "team",
            "active",
        )
        .await;
        assign_user_to_team(&app.pool, vault_owner_id, vault_team_id, "owner").await;
        seed_vault(
            &app.pool,
            "team_delete_blocking_vault",
            "Blocking Vault",
            "personal",
            vault_owner_id,
            Some(vault_team_id),
        )
        .await;
        let vault_owner_session = app.issue_session(vault_owner_id).await;
        let vault_blocked = app
            .api_json(
                Method::DELETE,
                &format!("/api/v1/teams/{}", vault_team_id),
                None,
                authenticated_json_headers(&vault_owner_session.token),
            )
            .await;
        vault_blocked.assert_contract_status();
        assert_handler_error(
            &vault_blocked.body,
            "BAD_REQUEST",
            "Team deletion is blocked until all team vaults have been removed or converted.",
        );

        let success_owner_id = "team_delete_success_owner";
        let success_team_id = "team_delete_success_team";
        seed_user(
            &app.pool,
            success_owner_id,
            "Delete Success Owner",
            "team-delete-success-owner@example.com",
        )
        .await;
        seed_team(
            &app.pool,
            success_team_id,
            "Delete Success Team",
            success_owner_id,
            "organization",
            "team",
            "active",
        )
        .await;
        assign_user_to_team(&app.pool, success_owner_id, success_team_id, "owner").await;
        let success_session = app.issue_session(success_owner_id).await;
        let delete_success = app
            .api_json(
                Method::DELETE,
                &format!("/api/v1/teams/{}", success_team_id),
                None,
                authenticated_json_headers(&success_session.token),
            )
            .await;
        delete_success.assert_contract_status();
        assert_eq!(delete_success.body["success"], json!(true));
        let deleted_team_exists =
            query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM team WHERE id = $1)")
                .bind(success_team_id)
                .fetch_one(&app.pool)
                .await
                .expect("deleted team existence query should load");
        let reassigned_team_type = query_scalar::<_, String>(
				"SELECT t.type::text FROM team t INNER JOIN \"user\" u ON u.team_id = t.id WHERE u.id = $1",
			)
			.bind(success_owner_id)
			.fetch_one(&app.pool)
			.await
			.expect("reassigned team type should load");
        assert!(!deleted_team_exists);
        assert_eq!(reassigned_team_type, "personal");
    })
    .await;
}

/// Somebody joins while the deletion waits for its turn.
#[tokio::test]
async fn deleting_a_team_decides_at_its_turn() {
    with_api_test_app("team_delete_order", |app| async move {
        for user in ["alice", "bob"] {
            seed_user(&app.pool, user, user, &format!("{user}@example.com")).await;
        }
        seed_team(
            &app.pool, "team", "Team", "alice", "family", "family", "active",
        )
        .await;
        assign_user_to_team(&app.pool, "alice", "team", "owner").await;
        let session = app.issue_session("alice").await;
        let request = app.api_json(
            Method::DELETE,
            "/api/v1/teams/team",
            None,
            authenticated_json_headers(&session.token),
        );

        let answer = overtaken_by(
            &app.pool,
            "UPDATE \"user\" SET team_id = 'team' WHERE id = 'bob'",
            request,
        )
        .await;

        assert_eq!(answer.status, StatusCode::BAD_REQUEST, "{}", answer.body);
    })
    .await;
}
