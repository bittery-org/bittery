use axum::http::{header::CONTENT_TYPE, HeaderMap, HeaderValue, Method, StatusCode};
use serde_json::{json, Value};
use sqlx::postgres::PgPoolOptions;
use sqlx::{query, query_as, query_scalar, FromRow};
use std::time::Duration;

use super::*;
use crate::config::Config;
use crate::db::enums::ShareLinkAccessMode;
use crate::db::events::hash_token;
use crate::domains::auth::email::emailed_code_capture;
use crate::error::AppErrorCode;
use crate::jobs::sql::cleanup_share_links;
use crate::shared::generate_secure_token;
use crate::test_support::{
    accept_log_entries, assign_user_to_team, authenticated_json_headers, seed_item, seed_team,
    seed_user, seed_vault, seed_vault_key, with_api_test_app, with_api_test_app_state,
    with_test_config, ApiTestApp, ApiTestResponse,
};

struct ShareActorFixture {
    user_id: String,
    item_id: String,
}

struct ShareRouterFixture {
    owner_user_id: String,
    admin_user_id: String,
    member_user_id: String,
    read_only_user_id: String,
    outsider_user_id: String,
    item_id: String,
    owner_link_id: String,
    email_link_id: String,
    email_link_token: String,
    member_link_id: String,
    read_only_link_id: String,
    one_time_link_id: String,
    one_time_token: String,
    revoked_token: String,
    allowed_email: String,
    verification_code: String,
}

const FIXTURE_ENCRYPTED_ITEM_DATA: &str = "fixture-encrypted-item-data";
const FIXTURE_ENCRYPTION_IV: &str = "fixture-item-iv";
const FIXTURE_RAW_SHARE_TOKEN: &str = "RuntimeOwnsThisToken1234567890ab";

fn share_operation_headers(token: &str, operation_id: &'static str) -> HeaderMap {
    let mut headers = authenticated_json_headers(token);
    headers.insert("idempotency-key", HeaderValue::from_static(operation_id));
    headers
}

fn sample_create_share_input() -> CreateShareLinkInput {
    CreateShareLinkInput {
        access_mode: ShareLinkAccessMode::Anyone,
        expires_in: "1day".to_string(),
        allowed_email: None,
        encrypted_item_data: "encrypted-item-data".to_string(),
        encryption_iv: "item-iv".to_string(),
    }
}

#[derive(FromRow)]
struct ShareLinkTestRow {
    id: String,
    created_by_id: String,
    access_mode: String,
    is_one_time_use: bool,
    max_access_count: Option<i32>,
}

#[derive(FromRow)]
struct ShareLinkStateRow {
    status: String,
    access_count: i32,
    max_access_count: Option<i32>,
    is_one_time_use: bool,
    last_accessed_at: Option<time::OffsetDateTime>,
}

#[derive(FromRow)]
struct ShareVerificationStateRow {
    attempts: i32,
    used_at: Option<time::OffsetDateTime>,
}

#[test]
fn validate_create_share_input_accepts_anyone_and_rejects_invalid_email_restrictions() {
    assert!(validate_create_share_input(&sample_create_share_input()).is_ok());

    let mut without_address = sample_create_share_input();
    without_address.access_mode = ShareLinkAccessMode::EmailRestricted;
    let mut open_with_address = sample_create_share_input();
    open_with_address.allowed_email = Some("bob@example.com".to_string());
    for input in [without_address, open_with_address] {
        let error = validate_create_share_input(&input)
            .expect_err("a link has an address exactly if it is email-restricted");
        assert_eq!(error.code, AppErrorCode::BadRequest);
    }

    let mut invalid_email_input = sample_create_share_input();
    invalid_email_input.access_mode = ShareLinkAccessMode::EmailRestricted;
    invalid_email_input.allowed_email = Some("not-an-email".to_string());
    let error = validate_create_share_input(&invalid_email_input)
        .expect_err("invalid email addresses should be rejected");
    assert_eq!(error.code, AppErrorCode::BadRequest);
    assert_eq!(error.message, "Invalid email format: not-an-email");
}

#[test]
fn calculate_expiration_supports_known_values_and_rejects_unknown_values() {
    let before = time::OffsetDateTime::now_utc();
    let expires_at =
        calculate_expiration("1day").expect("known expiration options should be accepted");
    let after = time::OffsetDateTime::now_utc();

    assert!(expires_at >= before + time::Duration::days(1));
    assert!(expires_at <= after + time::Duration::days(1));

    let error =
        calculate_expiration("2weeks").expect_err("unknown expiration options should be rejected");
    assert_eq!(error.code, AppErrorCode::BadRequest);
    assert_eq!(error.message, "Invalid expiration option");
}

#[test]
fn validate_public_token_requires_expected_length_and_charset() {
    assert!(validate_public_token("AbCdEf1234567890AbCdEf1234567890").is_ok());

    let short_error = validate_public_token("short").expect_err("short tokens should be rejected");
    assert_eq!(short_error.code, AppErrorCode::NotFound);
    assert_eq!(short_error.message, "Share link not found or invalid");

    let invalid_char_error = validate_public_token("AbCdEf1234567890AbCdEf123456789!")
        .expect_err("tokens with invalid characters should be rejected");
    assert_eq!(invalid_char_error.code, AppErrorCode::NotFound);
    assert_eq!(
        invalid_char_error.message,
        "Share link not found or invalid"
    );
}

/// The share token is the entire secret half of a share URL, so its entropy is
/// the only thing standing between a guesser and a link: 32 characters drawn from
/// a 62-symbol alphabet is ~190 bits. Shrinking either the length or the alphabet
/// silently weakens every link, so both are pinned here.
#[test]
fn generate_secure_token_yields_distinct_32_character_tokens() {
    const ALPHABET: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

    let token = generate_secure_token();
    assert_eq!(token.len(), 32);
    assert!(
        token.chars().all(|ch| ALPHABET.contains(ch)),
        "token {token} contains characters outside the expected alphabet",
    );
    // Whatever it generates must also survive the inbound validator.
    assert!(validate_public_token(&token).is_ok());

    assert_ne!(
        token,
        generate_secure_token(),
        "two tokens should never collide",
    );
}

#[test]
fn a_share_link_leads_to_the_address_of_this_server() {
    let mut configured = Config::for_test().server;
    configured.web_app_url = "https://passwords.example.com/".to_string();
    assert_eq!(
        base_share_url(&configured),
        "https://passwords.example.com/share/"
    );
}

fn share_token(fill: char) -> String {
    std::iter::repeat_n(fill, 32).collect()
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

fn assert_handler_error(body: &Value, code: &str, message: &str) {
    assert_eq!(body["code"], json!(code));
    assert_eq!(body["detail"], json!(message));
}

fn assert_transport_error(body: &Value, code: &str, message: &str) {
    assert_eq!(body["detail"], json!(message));
    assert_eq!(body["code"], json!(code));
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
        "unexpected invalid params message: {body}",
    );
}

#[tokio::test]
async fn protected_share_handlers_require_authentication() {
    with_api_test_app("share_handlers_require_authentication", |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;

        let protected_calls = vec![
            (
                Method::POST,
                format!("/api/v1/items/{}/share-links", fixture.item_id),
                Some(json!({
                    "accessMode": "anyone",
                    "isOneTimeUse": false,
                    "expiresIn": "1day",
                    "allowedEmail": null,
                    "encryptedItemData": FIXTURE_ENCRYPTED_ITEM_DATA,
                    "encryptionIv": FIXTURE_ENCRYPTION_IV
                })),
            ),
            (
                Method::GET,
                format!("/api/v1/items/{}/share-links", fixture.item_id),
                None,
            ),
            (
                Method::DELETE,
                format!("/api/v1/share-links/{}", fixture.owner_link_id),
                None,
            ),
            (
                Method::GET,
                format!("/api/v1/share-links/{}/access-logs", fixture.owner_link_id),
                None,
            ),
        ];

        for (method, path, payload) in protected_calls {
            let response = app
                .api_json(method, &path, payload, unauthenticated_json_headers())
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

/// Whatever fits into an Item can be shared.
#[tokio::test]
async fn an_item_of_the_largest_size_can_be_shared() {
    with_api_test_app("share_largest_item", |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;
        let session = app.issue_session(&fixture.owner_user_id).await;
        let mut headers = authenticated_json_headers(&session.token);
        headers.insert("idempotency-key", "largest-share".parse().unwrap());

        let response = app
            .api_json(
                Method::POST,
                &format!("/api/v1/items/{}/share-links", fixture.item_id),
                Some(json!({
                    "tokenHash": "a".repeat(64),
                    "accessMode": "anyone",
                    "isOneTimeUse": false,
                    "expiresIn": "1day",
                    "encryptedItemData": "a".repeat(crate::http::limits::ITEM_CIPHERTEXT_BYTES as usize),
                    "encryptionIv": FIXTURE_ENCRYPTION_IV
                })),
                headers,
            )
            .await;

        assert_eq!(response.status.as_u16(), 200, "{}", response.body);
        assert_eq!(response.body["result"]["status"], "applied");
    })
    .await;
}

#[tokio::test]
async fn share_handlers_reject_malformed_params() {
    with_api_test_app("share_handlers_reject_malformed_params", |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;
        let session = app.issue_session(&fixture.owner_user_id).await;
        let headers = authenticated_json_headers(&session.token);
        let response = app
            .api_json(
                Method::POST,
                &format!("/api/v1/items/{}/share-links", fixture.item_id),
                Some(json!({ "accessMode": "anyone" })),
                headers,
            )
            .await;
        response.assert_contract_status();
        assert_invalid_params_error(&response.body);
    })
    .await;
}

#[tokio::test]
async fn create_share_via_api_rejects_read_only_users() {
    with_api_test_app("share_create_read_only_forbidden", |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;
        let session = app.issue_session(&fixture.read_only_user_id).await;

        let response = app
            .api_json(
                Method::POST,
                &format!("/api/v1/items/{}/share-links", fixture.item_id),
                Some(json!({

                    "tokenHash": hash_token(FIXTURE_RAW_SHARE_TOKEN),
                    "accessMode": "anyone",
                    "isOneTimeUse": false,
                    "expiresIn": "1day",
                    "allowedEmail": null,
                    "encryptedItemData": FIXTURE_ENCRYPTED_ITEM_DATA,
                    "encryptionIv": FIXTURE_ENCRYPTION_IV
                })),
                share_operation_headers(&session.token, "share-read-only"),
            )
            .await;

        response.assert_contract_status();
        assert_eq!(response.body["kind"], json!("create_share"));
        assert_eq!(response.body["result"]["status"], json!("rejected"));
        assert_eq!(response.body["result"]["code"], json!("vault_read_only"));
        let rejection_audits: i64 = query_scalar(
            "SELECT COUNT(*)::bigint FROM audit_log WHERE user_id = $1 AND action = 'share_create_rejected' AND entity_type = 'operation' AND (metadata::jsonb)->>'code' = 'vault_read_only'",
        )
        .bind(&fixture.read_only_user_id)
        .fetch_one(&app.pool)
        .await
        .expect("Share rejection audit should load");
        assert_eq!(rejection_audits, 1);

        let share_link_count = query_scalar::<_, i64>(
            "SELECT COUNT(*)::bigint FROM share_link WHERE created_by_id = $1",
        )
        .bind(&fixture.read_only_user_id)
        .fetch_one(&app.pool)
        .await
        .expect("read-only share link count should load");

        assert_eq!(share_link_count, 1);
    })
    .await;
}

#[tokio::test]
async fn list_by_item_returns_visible_links_for_owners_and_members() {
    with_api_test_app("share_list_by_item_visibility", |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;
        let owner_session = app.issue_session(&fixture.owner_user_id).await;
        let member_session = app.issue_session(&fixture.member_user_id).await;

        let owner_response = app
            .api_json(
                Method::GET,
                &format!("/api/v1/items/{}/share-links", fixture.item_id.clone()),
                None,
                authenticated_json_headers(&owner_session.token),
            )
            .await;
        owner_response.assert_contract_status();
        let owner_links = owner_response.body["links"]
            .as_array()
            .expect("owner links should be an array");
        let owner_link_ids = owner_links
            .iter()
            .map(|link| link["id"].as_str().expect("link id should be present"))
            .collect::<Vec<_>>();
        assert_eq!(owner_links.len(), 6);
        for expected_id in [
            fixture.owner_link_id.as_str(),
            fixture.email_link_id.as_str(),
            fixture.member_link_id.as_str(),
            fixture.read_only_link_id.as_str(),
            fixture.one_time_link_id.as_str(),
        ] {
            assert!(owner_link_ids.contains(&expected_id));
        }

        let member_response = app
            .api_json(
                Method::GET,
                &format!("/api/v1/items/{}/share-links", fixture.item_id),
                None,
                authenticated_json_headers(&member_session.token),
            )
            .await;
        member_response.assert_contract_status();
        let member_links = member_response.body["links"]
            .as_array()
            .expect("member links should be an array");
        assert_eq!(member_links.len(), 1);
        assert_eq!(
            member_links[0]["id"],
            json!(fixture.member_link_id),
            "members should only see links they created",
        );
    })
    .await;
}

#[tokio::test]
async fn list_by_item_returns_not_found_for_inaccessible_items() {
    with_api_test_app("share_list_by_item_not_found", |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;
        let outsider_session = app.issue_session(&fixture.outsider_user_id).await;

        let response = app
            .api_json(
                Method::GET,
                &format!("/api/v1/items/{}/share-links", fixture.item_id),
                None,
                authenticated_json_headers(&outsider_session.token),
            )
            .await;

        response.assert_contract_status();
        assert_handler_error(&response.body, "NOT_FOUND", "Item not found");
    })
    .await;
}

async fn delete(app: &ApiTestApp, user_id: &str, path: &str) -> ApiTestResponse {
    let session = app.issue_session(user_id).await;
    let headers = authenticated_json_headers(&session.token);
    let answer = app.api_json(Method::DELETE, path, None, headers).await;
    answer.assert_contract_status();
    answer
}

async fn active_links(pool: &PgPool) -> Vec<String> {
    query_scalar("SELECT id FROM share_link WHERE status = 'active' ORDER BY id")
        .fetch_all(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn an_owner_or_admin_revokes_every_link_and_everybody_else_their_own() {
    with_api_test_app("share_revoke_paths", |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;
        let path = |link_id: &str| format!("/api/v1/share-links/{link_id}");
        for (user, link) in [
            (&fixture.member_user_id, &fixture.owner_link_id),
            (&fixture.outsider_user_id, &fixture.owner_link_id),
            (&fixture.read_only_user_id, &fixture.member_link_id),
        ] {
            let answer = delete(&app, user, &path(link)).await;
            assert_handler_error(&answer.body, "NOT_FOUND", "Share link not found");
        }
        // The creator of this link is not in the Vault any more.
        query("DELETE FROM vault_key WHERE user_id = $1")
            .bind(&fixture.member_user_id)
            .execute(&app.pool)
            .await
            .unwrap();
        for (user, link) in [
            (&fixture.owner_user_id, &fixture.member_link_id),
            (&fixture.admin_user_id, &fixture.owner_link_id),
            (&fixture.read_only_user_id, &fixture.read_only_link_id),
        ] {
            let answer = delete(&app, user, &path(link)).await;
            assert_eq!(answer.body, json!({ "success": true }));
        }
        assert_eq!(
            active_links(&app.pool).await,
            ["share_link_email", "share_link_one_time"]
        );
    })
    .await;
}

#[tokio::test]
async fn links_end_with_the_vault_access_of_the_person_who_made_them() {
    for path in ["vaults/share_vault_main", "teams/share_team_main"] {
        with_api_test_app("share_access_ends", |app| async move {
            let fixture = build_share_router_fixture(&app.pool).await;
            // The same person shared an Item of a Vault that stays theirs.
            seed_vault(
                &app.pool,
                "own_vault",
                "Own",
                "personal",
                &fixture.member_user_id,
                None,
            )
            .await;
            seed_vault_key(
                &app.pool,
                "own_key",
                "own_vault",
                &fixture.member_user_id,
                "key",
                "owner",
            )
            .await;
            seed_item(
                &app.pool,
                "own_item",
                "own_vault",
                "login",
                "data",
                "iv",
                &fixture.member_user_id,
            )
            .await;
            let expires_at = time::OffsetDateTime::now_utc() + time::Duration::days(2);
            seed_share_link(
                &app.pool,
                "share_link_own",
                "own_item",
                &fixture.member_user_id,
                &share_token('9'),
                "anyone",
                "active",
                false,
                0,
                None,
                expires_at,
            )
            .await;

            let path = format!("/api/v1/{path}/members/{}", fixture.member_user_id);
            let answer = delete(&app, &fixture.owner_user_id, &path).await;

            assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
            assert_eq!(
                active_links(&app.pool).await,
                [
                    "share_link_email",
                    "share_link_one_time",
                    "share_link_own",
                    "share_link_owner",
                    "share_link_read_only",
                ]
            );
        })
        .await;
    }
}

#[tokio::test]
async fn get_access_logs_returns_entries_and_not_found_for_hidden_links() {
    with_api_test_app("share_access_logs_paths", |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;
        let owner_session = app.issue_session(&fixture.owner_user_id).await;
        let member_session = app.issue_session(&fixture.member_user_id).await;

        let success_response = app
            .api_json(
                Method::GET,
                &format!(
                    "/api/v1/share-links/{}/access-logs?limit=1",
                    fixture.owner_link_id.clone()
                ),
                None,
                authenticated_json_headers(&owner_session.token),
            )
            .await;
        success_response.assert_contract_status();
        let logs = success_response
            .body
            .get("items")
            .and_then(serde_json::Value::as_array)
            .expect("share access log page should contain items");
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0]["accessedByEmail"], json!("viewer@example.com"));
        assert_eq!(logs[0]["success"], json!(true));
        assert_eq!(success_response.body["hasMore"], json!(true));
        let cursor = success_response.body["nextCursor"]
            .as_str()
            .expect("first access log page should have a cursor");

        let second_response = app
            .api_json(
                Method::GET,
                &format!(
                    "/api/v1/share-links/{}/access-logs?limit=1&cursor={cursor}",
                    fixture.owner_link_id
                ),
                None,
                authenticated_json_headers(&owner_session.token),
            )
            .await;
        second_response.assert_contract_status();
        let second_logs = second_response.body["items"]
            .as_array()
            .expect("second access log page should contain items");
        assert_eq!(second_logs.len(), 1);
        assert_eq!(second_logs[0]["failureReason"], json!("Invalid code"));
        assert_eq!(second_response.body["hasMore"], json!(false));

        let hidden_response = app
            .api_json(
                Method::GET,
                &format!("/api/v1/share-links/{}/access-logs", fixture.owner_link_id),
                None,
                authenticated_json_headers(&member_session.token),
            )
            .await;
        hidden_response.assert_contract_status();
        assert_handler_error(&hidden_response.body, "NOT_FOUND", "Share link not found");
    })
    .await;
}

#[tokio::test]
async fn get_public_info_returns_valid_and_invalid_states() {
    with_api_test_app("share_public_info_paths", |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;

        let valid_response = app
            .api_json(
                Method::GET,
                &format!(
                    "/api/v1/public/share-links/{}",
                    fixture.one_time_token.clone()
                ),
                None,
                unauthenticated_json_headers(),
            )
            .await;
        valid_response.assert_contract_status();
        assert_eq!(valid_response.body["valid"], json!(true));
        assert_eq!(valid_response.body["accessMode"], json!("anyone"));
        assert_eq!(valid_response.body["isOneTimeUse"], json!(true));
        assert!(valid_response.body["expiresAt"].is_string());

        let revoked_response = app
            .api_json(
                Method::GET,
                &format!(
                    "/api/v1/public/share-links/{}",
                    fixture.revoked_token.clone()
                ),
                None,
                unauthenticated_json_headers(),
            )
            .await;
        revoked_response.assert_contract_status();
        assert_eq!(revoked_response.body["valid"], json!(false));
        assert_eq!(revoked_response.body["reason"], json!("revoked"));
        assert_eq!(revoked_response.body["isOneTimeUse"], Value::Null);

        let missing_response = app
            .api_json(
                Method::GET,
                &format!("/api/v1/public/share-links/{}", share_token('9')),
                None,
                unauthenticated_json_headers(),
            )
            .await;
        missing_response.assert_contract_status();
        assert_handler_error(
            &missing_response.body,
            "NOT_FOUND",
            "Share link not found or invalid",
        );
    })
    .await;
}

#[tokio::test]
async fn access_public_returns_payload_and_exhausts_one_time_links() {
    with_api_test_app("share_access_public_one_time", |app| async move {
			let fixture = build_share_router_fixture(&app.pool).await;

			let success_response = app
				.api_json(Method::POST, &format!("/api/v1/public/share-links/{}/accesses", fixture.one_time_token.clone()), None, unauthenticated_json_headers())
				.await;
			success_response.assert_contract_status();
			assert_eq!(
				success_response.body["encryptedItemData"],
				json!(FIXTURE_ENCRYPTED_ITEM_DATA),
			);

			let link_state = query_as::<_, ShareLinkStateRow>(
				"SELECT status::text AS status, access_count, max_access_count, is_one_time_use, last_accessed_at FROM share_link WHERE id = $1 LIMIT 1",
			)
			.bind(&fixture.one_time_link_id)
			.fetch_one(&app.pool)
			.await
			.expect("one-time share link state should load");
			assert_eq!(link_state.status, "exhausted");
			assert_eq!(link_state.access_count, 1);
			assert_eq!(link_state.max_access_count, Some(1));
			assert!(link_state.is_one_time_use);
			assert!(link_state.last_accessed_at.is_some());

			let exhausted_response = app
				.api_json(Method::POST, &format!("/api/v1/public/share-links/{}/accesses", fixture.one_time_token.clone()), None, unauthenticated_json_headers())
				.await;
			exhausted_response.assert_contract_status();
			assert_handler_error(
				&exhausted_response.body,
				"BAD_REQUEST",
				"This share link has been exhausted",
			);

			let access_log_count = query_scalar::<_, i64>(
				"SELECT COUNT(*)::bigint FROM share_access_log WHERE share_link_id = $1",
			)
			.bind(&fixture.one_time_link_id)
			.fetch_one(&app.pool)
			.await
			.expect("share access log count should load");
			assert_eq!(access_log_count, 2);
		})
		.await;
}

/// Shares the Item of the fixture as its owner and answers the ID of the link.
async fn share(
    app: &ApiTestApp,
    item_id: &str,
    user_id: &str,
    token: &str,
    extra: Value,
) -> String {
    let session = app.issue_session(user_id).await;
    let mut body = sample_create_share_params();
    body["tokenHash"] = json!(hash_token(token));
    for (name, value) in extra.as_object().unwrap() {
        body[name] = value.clone();
    }
    let mut headers = authenticated_json_headers(&session.token);
    headers.insert("idempotency-key", HeaderValue::from_str(token).unwrap());
    let path = format!("/api/v1/items/{item_id}/share-links");
    let answer = app.api_json(Method::POST, &path, Some(body), headers).await;
    let id = answer.body["result"]["shareLinkId"].as_str();
    id.unwrap_or_else(|| panic!("{}", answer.body)).to_string()
}

async fn public_info(app: &ApiTestApp, token: &str) -> ApiTestResponse {
    let path = format!("/api/v1/public/share-links/{token}");
    app.api_json(Method::GET, &path, None, unauthenticated_json_headers())
        .await
}

async fn open(app: &ApiTestApp, token: &str) -> ApiTestResponse {
    let path = format!("/api/v1/public/share-links/{token}/accesses");
    app.api_json(Method::POST, &path, None, unauthenticated_json_headers())
        .await
}

#[tokio::test]
async fn an_opening_that_cannot_be_logged_takes_nothing_from_the_link() {
    with_api_test_app("share_opening_log", |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;
        let code = json!({ "email": fixture.allowed_email, "code": fixture.verification_code });
        let with_code = |token: &str| {
            let path = format!("/api/v1/public/share-links/{token}/email-accesses");
            let headers = unauthenticated_json_headers();
            let body = Some(code.clone());
            let app = &app;
            async move { app.api_json(Method::POST, &path, body, headers).await }
        };

        accept_log_entries(&app, "share_access_log", false).await;
        let refused = open(&app, &fixture.one_time_token).await;
        assert_eq!(refused.status, StatusCode::INTERNAL_SERVER_ERROR);
        let refused = with_code(&fixture.email_link_token).await;
        assert_eq!(refused.status, StatusCode::INTERNAL_SERVER_ERROR);

        accept_log_entries(&app, "share_access_log", true).await;
        let opened = open(&app, &fixture.one_time_token).await;
        assert_eq!(opened.status, StatusCode::OK, "{}", opened.body);
        let opened = with_code(&fixture.email_link_token).await;
        assert_eq!(opened.status, StatusCode::OK, "{}", opened.body);
    })
    .await;
}

#[tokio::test]
async fn a_link_names_its_sender_only_if_they_chose_that_and_only_while_it_is_open() {
    with_api_test_app("share_sender_name", |app| async move {
        let fixture = build_share_actor_fixture(&app.pool).await;
        let (named, unnamed) = (share_token('a'), share_token('b'));
        let extra = json!({ "showSenderName": true, "isOneTimeUse": true });
        share(&app, &fixture.item_id, &fixture.user_id, &named, extra).await;
        share(
            &app,
            &fixture.item_id,
            &fixture.user_id,
            &unnamed,
            json!({}),
        )
        .await;
        query("UPDATE \"user\" SET name = 'Karla' WHERE id = $1")
            .bind(&fixture.user_id)
            .execute(&app.pool)
            .await
            .unwrap();

        // Asking twice does not use up a link that works once.
        for _ in 0..2 {
            let answer = public_info(&app, &named).await;
            assert_eq!(answer.body["valid"], json!(true));
            assert_eq!(answer.body["senderName"], json!("Karla"));
        }
        let answer = public_info(&app, &unnamed).await;
        assert_eq!(answer.body["valid"], json!(true));
        assert!(answer.body.get("senderName").is_none());

        assert_eq!(open(&app, &named).await.status, StatusCode::OK);
        assert_eq!(
            public_info(&app, &named).await.body,
            json!({ "valid": false, "reason": "exhausted", "accessMode": "anyone" })
        );
    })
    .await;
}

#[tokio::test]
async fn a_link_that_ended_leaves_only_the_reason_and_for_thirty_days() {
    with_api_test_app("share_ends", |app| async move {
        let fixture = build_share_actor_fixture(&app.pool).await;
        let (item, user) = (&fixture.item_id, &fixture.user_id);
        let session = app.issue_session(user).await;
        let headers = authenticated_json_headers(&session.token);
        let tokens = [share_token('a'), share_token('b'), share_token('c')];
        let [revoked, used_up, expired] = &tokens;
        let revoked_id = share(&app, item, user, revoked, json!({})).await;
        let used_up_id = share(&app, item, user, used_up, json!({ "isOneTimeUse": true })).await;
        let expired_id = share(&app, item, user, expired, json!({})).await;

        delete(&app, user, &format!("/api/v1/share-links/{revoked_id}")).await;
        let content = open(&app, used_up).await;
        assert_eq!(
            content.body["encryptedItemData"],
            json!(FIXTURE_ENCRYPTED_ITEM_DATA)
        );
        query("UPDATE share_link SET expires_at = now() - interval '1 second' WHERE id = $1")
            .bind(&expired_id)
            .execute(&app.pool)
            .await
            .unwrap();
        // Nobody gets the content of an expired link, also before the clean-up.
        assert_eq!(open(&app, expired).await.status, StatusCode::BAD_REQUEST);
        assert_eq!(public_info(&app, expired).await.body["reason"], "expired");
        assert_eq!(cleanup_share_links(&app.pool).await.unwrap(), 1);
        // Revoking what has ended does not change why.
        delete(&app, user, &format!("/api/v1/share-links/{used_up_id}")).await;

        let left: i64 = query_scalar("SELECT count(*) FROM share_link WHERE num_nonnulls(encrypted_item_data, encryption_iv) > 0")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(left, 0);
        for (token, reason) in tokens.iter().zip(["revoked", "exhausted", "expired"]) {
            assert_eq!(public_info(&app, token).await.body["reason"], reason);
            assert_eq!(open(&app, token).await.status, StatusCode::BAD_REQUEST);
        }

        for (days, status) in [(29, StatusCode::OK), (31, StatusCode::NOT_FOUND)] {
            query("UPDATE share_link SET ended_at = now() - make_interval(days => $1)")
                .bind(days)
                .execute(&app.pool)
                .await
                .unwrap();
            cleanup_share_links(&app.pool).await.unwrap();
            for token in &tokens {
                assert_eq!(public_info(&app, token).await.status, status);
            }
        }
        let path = format!("/api/v1/share-links/{used_up_id}/access-logs");
        let logs = app.api_json(Method::GET, &path, None, headers).await;
        assert_eq!(logs.body["items"].as_array().unwrap().len(), 2);
    })
    .await;
}

#[tokio::test]
async fn two_people_who_open_a_one_time_link_together_get_its_content_once() {
    with_api_test_app("share_one_time_race", |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;
        let token = &fixture.one_time_token;

        let (first, second) = tokio::join!(open(&app, token), open(&app, token));

        let mut answers = [first.status, second.status];
        answers.sort();
        assert_eq!(answers, [StatusCode::OK, StatusCode::BAD_REQUEST]);
    })
    .await;
}

#[tokio::test]
async fn own_open_links_are_listed_over_all_vaults_in_pages() {
    with_api_test_app("share_own_list", |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;
        let owner = &fixture.owner_user_id;
        for name in ["second", "hidden", "lost"] {
            seed_vault(&app.pool, name, name, "personal", owner, None).await;
            seed_vault_key(&app.pool, name, name, owner, "key", "owner").await;
            seed_item(&app.pool, name, name, "login", "data", "iv", owner).await;
        }
        let list = async |query: &str| {
            let session = app.issue_session(owner).await;
            let headers = authenticated_json_headers(&session.token);
            let path = format!("/api/v1/share-links?{query}");
            let answer = app.api_json(Method::GET, &path, None, headers).await;
            answer.assert_contract_status();
            answer.body
        };
        let second = share(&app, "second", owner, &share_token('a'), json!({})).await;
        share(&app, "hidden", owner, &share_token('b'), json!({})).await;
        share(&app, "lost", owner, &share_token('c'), json!({})).await;
        query("INSERT INTO user_travel_mode (user_id, staying_vault_ids) SELECT $1, array_agg(id) FROM vault WHERE id <> 'hidden'")
            .bind(owner)
            .execute(&app.pool)
            .await
            .unwrap();
        query("DELETE FROM vault_key WHERE id = 'lost'")
            .execute(&app.pool)
            .await
            .unwrap();

        let first_page = list("limit=1").await;
        assert_eq!(first_page["items"][0]["id"], json!(second));
        assert_eq!(first_page["items"][0]["itemId"], json!("second"));
        let mut listed = Vec::new();
        let mut page = first_page;
        loop {
            for link in page["items"].as_array().unwrap() {
                listed.push(link["id"].as_str().unwrap().to_string());
            }
            let Some(cursor) = page["nextCursor"].as_str().map(str::to_owned) else {
                break;
            };
            page = list(&format!("limit=1&cursor={cursor}")).await;
        }
        listed.sort();
        // Neither links of others, nor the revoked one, nor those of Vaults they do not see.
        let mut expected = [
            second,
            fixture.owner_link_id.clone(),
            fixture.email_link_id.clone(),
            fixture.one_time_link_id.clone(),
        ];
        expected.sort();
        assert_eq!(listed, expected);
    })
    .await;
}

#[tokio::test]
async fn access_public_rejects_non_public_and_revoked_links() {
    with_api_test_app("share_access_public_rejections", |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;

        let email_restricted_response = app
            .api_json(
                Method::POST,
                &format!(
                    "/api/v1/public/share-links/{}/accesses",
                    fixture.email_link_token.clone()
                ),
                None,
                unauthenticated_json_headers(),
            )
            .await;
        email_restricted_response.assert_contract_status();
        assert_handler_error(
            &email_restricted_response.body,
            "NOT_FOUND",
            "Share link not found",
        );

        let revoked_response = app
            .api_json(
                Method::POST,
                &format!(
                    "/api/v1/public/share-links/{}/accesses",
                    fixture.revoked_token
                ),
                None,
                unauthenticated_json_headers(),
            )
            .await;
        revoked_response.assert_contract_status();
        assert_handler_error(
            &revoked_response.body,
            "BAD_REQUEST",
            "This share link has been revoked",
        );
    })
    .await;
}

#[tokio::test]
async fn request_email_verification_persists_codes_for_the_allowed_email_and_rejects_invalid_access(
) {
    with_api_test_app("share_request_email_verification_paths", |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;

        let success_response = app
            .api_json(
                Method::POST,
                &format!(
                    "/api/v1/public/share-links/{}/email-verifications",
                    fixture.email_link_token.clone()
                ),
                Some(json!({

                    "email": fixture.allowed_email.clone()
                })),
                unauthenticated_json_headers(),
            )
            .await;
        success_response.assert_contract_status();
        assert_eq!(success_response.body["success"], json!(true));
        assert_eq!(
            success_response.body["message"],
            json!("Verification code sent to your email"),
        );

        let verification_count = query_scalar::<_, i64>(
				"SELECT COUNT(*)::bigint FROM verification_code WHERE share_link_id = $1 AND email = $2",
			)
			.bind(&fixture.email_link_id)
			.bind(&fixture.allowed_email)
			.fetch_one(&app.pool)
			.await
			.expect("verification count should load");
        assert_eq!(
            verification_count, 2,
            "the one of the fixture and the new one"
        );

        let forbidden_response = app
            .api_json(
                Method::POST,
                &format!(
                    "/api/v1/public/share-links/{}/email-verifications",
                    fixture.email_link_token.clone()
                ),
                Some(json!({

                    "email": "intruder@example.com"
                })),
                unauthenticated_json_headers(),
            )
            .await;
        forbidden_response.assert_contract_status();
        assert_handler_error(
            &forbidden_response.body,
            "FORBIDDEN",
            "This email is not authorized to access this link",
        );

        let not_found_response = app
            .api_json(
                Method::POST,
                &format!(
                    "/api/v1/public/share-links/{}/email-verifications",
                    fixture.one_time_token
                ),
                Some(json!({

                    "email": fixture.allowed_email
                })),
                unauthenticated_json_headers(),
            )
            .await;
        not_found_response.assert_contract_status();
        assert_handler_error(
            &not_found_response.body,
            "NOT_FOUND",
            "Share link not found",
        );
    })
    .await;
}

/// An email-restricted link is only usable if the recipient actually receives the
/// code: issuing one and dropping it made the whole access mode a dead end.
#[tokio::test]
async fn request_email_verification_delivers_a_code_the_recipient_can_use() {
    with_api_test_app(
        "share_request_email_verification_delivers",
        |app| async move {
            let fixture = build_share_router_fixture(&app.pool).await;

            let requested = app
                .api_json(
                    Method::POST,
                    &format!(
                        "/api/v1/public/share-links/{}/email-verifications",
                        fixture.email_link_token.clone()
                    ),
                    Some(json!({

                        "email": fixture.allowed_email.clone()
                    })),
                    unauthenticated_json_headers(),
                )
                .await;
            requested.assert_contract_status();
            assert_eq!(requested.body["success"], json!(true));

            let verification_id = query_scalar::<_, String>(
                "SELECT id FROM verification_code WHERE share_link_id = $1 AND email = $2 ORDER BY created_at DESC LIMIT 1",
            )
            .bind(&fixture.email_link_id)
            .bind(&fixture.allowed_email)
            .fetch_one(&app.pool)
            .await
            .expect("share email verification row should exist in this test database");
            let code = emailed_code_capture::latest(&verification_id)
                .expect("share email verification code should have been emailed");

            let accessed = app
                .api_json(
                    Method::POST,
                    &format!(
                        "/api/v1/public/share-links/{}/email-accesses",
                        fixture.email_link_token.clone()
                    ),
                    Some(json!({

                        "email": fixture.allowed_email.clone(),
                        "code": code
                    })),
                    unauthenticated_json_headers(),
                )
                .await;
            accessed.assert_contract_status();
            assert_eq!(
                accessed.body["encryptedItemData"],
                json!(FIXTURE_ENCRYPTED_ITEM_DATA),
            );
        },
    )
    .await;
}

/// A database read must not hand out a working code: `code_hash` holds the
/// digest, and the digest itself is not replayable as a code.
#[tokio::test]
async fn share_email_verification_code_is_stored_hashed_and_still_verifies() {
    with_api_test_app("share_verification_code_hashed", |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;

        // The seeded code: the column holds its digest, not the code.
        let seeded = query_scalar::<_, String>(
			"SELECT code_hash FROM verification_code WHERE share_link_id = $1 AND email = $2 LIMIT 1",
		)
		.bind(&fixture.email_link_id)
		.bind(&fixture.allowed_email)
		.fetch_one(&app.pool)
		.await
		.expect("seeded verification row should load");
        assert_ne!(seeded, fixture.verification_code);
        assert_eq!(seeded, hash_token(&fixture.verification_code));
        assert_eq!(seeded.len(), 64);

        // A server-generated code is persisted the same way.
        let requested = app
            .api_json(Method::POST, &format!("/api/v1/public/share-links/{}/email-verifications", fixture.email_link_token.clone()), Some(json!({

                    "email": fixture.allowed_email.clone()
                })), unauthenticated_json_headers())
            .await;
        assert_eq!(requested.body["success"], json!(true));
        let generated = query_scalar::<_, String>(
			"SELECT code_hash FROM verification_code WHERE share_link_id = $1 AND email = $2 ORDER BY created_at DESC LIMIT 1",
		)
		.bind(&fixture.email_link_id)
		.bind(&fixture.allowed_email)
		.fetch_one(&app.pool)
		.await
		.expect("generated verification row should load");
        assert_eq!(generated.len(), 64);
        assert!(generated.chars().all(|ch| ch.is_ascii_hexdigit()));

        // Replaying the stored digest as the code is rejected.
        let replayed = app
            .api_json(Method::POST, &format!("/api/v1/public/share-links/{}/email-accesses", fixture.email_link_token.clone()), Some(json!({

                    "email": fixture.allowed_email.clone(),
                    "code": seeded
                })), unauthenticated_json_headers())
            .await;
        assert_handler_error(
            &replayed.body,
            "BAD_REQUEST",
            "Invalid or expired verification code",
        );

        // A wrong 6-digit code is still rejected.
        let wrong = app
            .api_json(Method::POST, &format!("/api/v1/public/share-links/{}/email-accesses", fixture.email_link_token.clone()), Some(json!({

                    "email": fixture.allowed_email.clone(),
                    "code": "000000"
                })), unauthenticated_json_headers())
            .await;
        assert_handler_error(
            &wrong.body,
            "BAD_REQUEST",
            "Invalid or expired verification code",
        );

        // The raw code still resolves the hashed row.
        let verified = app
            .api_json(Method::POST, &format!("/api/v1/public/share-links/{}/email-accesses", fixture.email_link_token.clone()), Some(json!({

                    "email": fixture.allowed_email.clone(),
                    "code": fixture.verification_code.clone()
                })), unauthenticated_json_headers())
            .await;
        assert_eq!(
            verified.body["encryptedItemData"],
            json!(FIXTURE_ENCRYPTED_ITEM_DATA),
        );
    })
    .await;
}

fn sample_create_share_params() -> Value {
    json!({
        "tokenHash": hash_token(FIXTURE_RAW_SHARE_TOKEN),
        "accessMode": "anyone",
        "isOneTimeUse": false,
        "expiresIn": "1day",
        "allowedEmail": null,
        "encryptedItemData": FIXTURE_ENCRYPTED_ITEM_DATA,
        "encryptionIv": FIXTURE_ENCRYPTION_IV
    })
}

/// Finding 5d: `share_link.token_hash` must never hold the share token. Both a
/// seeded link and a freshly created one are persisted as a digest, and the raw
/// token a caller holds still resolves end to end through the public API routes.
#[tokio::test]
async fn share_link_token_is_stored_hashed_and_still_resolves() {
    with_api_test_app("share_link_token_hashed", |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;

        // The seeded link: the column holds its digest, not the token.
        let seeded =
            query_scalar::<_, String>("SELECT token_hash FROM share_link WHERE id = $1 LIMIT 1")
                .bind(&fixture.one_time_link_id)
                .fetch_one(&app.pool)
                .await
                .expect("seeded share link should load");
        assert_ne!(seeded, fixture.one_time_token);
        assert_eq!(seeded, hash_token(&fixture.one_time_token));
        assert_eq!(seeded.len(), 64);

        // Runtime supplies the digest and keeps the raw token; the Server returns neither.
        let session = app.issue_session(&fixture.owner_user_id).await;
        let created = app
            .api_json(
                Method::POST,
                &format!("/api/v1/items/{}/share-links", fixture.item_id),
                Some(sample_create_share_params()),
                share_operation_headers(&session.token, "share-hash-resolution"),
            )
            .await;
        created.assert_contract_status();
        let created_link_id = created.body["result"]["shareLinkId"]
            .as_str()
            .expect("create should return a link id")
            .to_string();
        assert!(created.body.get("token").is_none());

        let stored =
            query_scalar::<_, String>("SELECT token_hash FROM share_link WHERE id = $1 LIMIT 1")
                .bind(&created_link_id)
                .fetch_one(&app.pool)
                .await
                .expect("created share link should load");
        assert_ne!(stored, FIXTURE_RAW_SHARE_TOKEN);
        assert_eq!(stored, hash_token(FIXTURE_RAW_SHARE_TOKEN));
        assert_eq!(stored.len(), 64);
        assert!(stored.chars().all(|ch| ch.is_ascii_hexdigit()));

        // The raw token still resolves the hashed row, end to end.
        let info = app
            .api_json(
                Method::GET,
                &format!("/api/v1/public/share-links/{FIXTURE_RAW_SHARE_TOKEN}"),
                None,
                unauthenticated_json_headers(),
            )
            .await;
        info.assert_contract_status();
        assert_eq!(info.body["valid"], json!(true));
        assert_eq!(info.body["accessMode"], json!("anyone"));

        let accessed = app
            .api_json(
                Method::POST,
                &format!(
                    "/api/v1/public/share-links/{}/accesses",
                    FIXTURE_RAW_SHARE_TOKEN
                ),
                None,
                unauthenticated_json_headers(),
            )
            .await;
        accessed.assert_contract_status();
        assert_eq!(
            accessed.body["encryptedItemData"],
            json!(FIXTURE_ENCRYPTED_ITEM_DATA),
        );
    })
    .await;
}

/// A database reader who lifts `token_hash` must not be able to use it: the digest
/// is not itself a valid token, on any public entry point.
#[tokio::test]
async fn share_link_token_hash_cannot_be_replayed_as_a_token() {
    with_api_test_app("share_link_token_hash_replay", |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;

        let stored =
            query_scalar::<_, String>("SELECT token_hash FROM share_link WHERE id = $1 LIMIT 1")
                .bind(&fixture.owner_link_id)
                .fetch_one(&app.pool)
                .await
                .expect("seeded share link should load");
        assert_eq!(stored.len(), 64);

        for (method, suffix) in [(Method::GET, ""), (Method::POST, "/accesses")] {
            let response = app
                .api_json(
                    method,
                    &format!("/api/v1/public/share-links/{stored}{suffix}"),
                    None,
                    unauthenticated_json_headers(),
                )
                .await;
            response.assert_contract_status();
            assert_handler_error(
                &response.body,
                "NOT_FOUND",
                "Share link not found or invalid",
            );
        }

        let email_stored =
            query_scalar::<_, String>("SELECT token_hash FROM share_link WHERE id = $1 LIMIT 1")
                .bind(&fixture.email_link_id)
                .fetch_one(&app.pool)
                .await
                .expect("seeded email-restricted share link should load");
        let requested = app
            .api_json(
                Method::POST,
                &format!(
                    "/api/v1/public/share-links/{}/email-verifications",
                    email_stored
                ),
                Some(json!({

                    "email": fixture.allowed_email.clone()
                })),
                unauthenticated_json_headers(),
            )
            .await;
        assert_handler_error(
            &requested.body,
            "NOT_FOUND",
            "Share link not found or invalid",
        );
    })
    .await;
}

/// The owner-facing read paths must not hand the token back: the server only holds
/// a digest, and a token without its URL fragment is a dead link anyway.
#[tokio::test]
async fn list_by_item_and_get_do_not_expose_share_tokens() {
    with_api_test_app("share_list_and_get_hide_tokens", |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;
        let session = app.issue_session(&fixture.owner_user_id).await;

        let listed = app
            .api_json(
                Method::GET,
                &format!("/api/v1/items/{}/share-links", fixture.item_id.clone()),
                None,
                authenticated_json_headers(&session.token),
            )
            .await;
        listed.assert_contract_status();
        let links = listed.body["links"]
            .as_array()
            .expect("links should be an array");
        assert!(!links.is_empty());
        for link in links {
            assert!(
                link["token"].is_null(),
                "the item share-link list must not expose a token: {link}",
            );
        }
    })
    .await;
}

#[tokio::test]
async fn create_share_retains_a_hash_only_operation_outcome_for_exact_replay() {
    with_api_test_app("share_create_operation_replay", |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;
        let session = app.issue_session(&fixture.owner_user_id).await;
        let operation_id = "share-operation-replay";
        let token_hash = "07ef5131b9c182e8ae8a0c135e43ad2f5df86a07020f897bf7d4ee312f765a54";
        let payload = json!({
            "tokenHash": token_hash,
            "accessMode": "anyone",
            "isOneTimeUse": false,
            "expiresIn": "1day",
            "allowedEmail": null,
            "encryptedItemData": FIXTURE_ENCRYPTED_ITEM_DATA,
            "encryptionIv": FIXTURE_ENCRYPTION_IV
        });
        let mut headers = authenticated_json_headers(&session.token);
        headers.insert("idempotency-key", HeaderValue::from_static(operation_id));

        let created = app
            .api_json(
                Method::POST,
                &format!("/api/v1/items/{}/share-links", fixture.item_id),
                Some(payload.clone()),
                headers.clone(),
            )
            .await;
        created.assert_contract_status();
        assert_eq!(created.body["operationId"], json!(operation_id));
        assert_eq!(created.body["kind"], json!("create_share"));
        assert_eq!(created.body["result"]["status"], json!("applied"));
        assert!(created.body.get("token").is_none());
        let created_link_id = created.body["result"]["shareLinkId"]
            .as_str()
            .expect("create should return a link id")
            .to_string();

        let stored_token_hash: String =
            query_scalar("SELECT token_hash FROM share_link WHERE id = $1")
                .bind(&created_link_id)
                .fetch_one(&app.pool)
                .await
                .expect("created share token hash should load");
        assert_eq!(stored_token_hash, token_hash);
        let sync_events = query_scalar::<_, String>(
            "SELECT event_type::text FROM sync_event WHERE user_id = $1 AND entity_id = ANY($2) ORDER BY seq ASC",
        )
        .bind(&fixture.owner_user_id)
        .bind(vec![fixture.item_id.clone(), operation_id.to_string()])
        .fetch_all(&app.pool)
        .await
        .expect("Share Operation Sync events should load");
        assert_eq!(sync_events, vec!["item_updated", "operation_resolved"]);

        let replayed = app
            .api_json(
                Method::POST,
                &format!("/api/v1/items/{}/share-links", fixture.item_id),
                Some(payload),
                headers,
            )
            .await;
        replayed.assert_contract_status();
        assert_eq!(replayed.body, created.body);
        let link_count: i64 = query_scalar("SELECT COUNT(*)::bigint FROM share_link WHERE id = $1")
            .bind(&created_link_id)
            .fetch_one(&app.pool)
            .await
            .expect("created share count should load");
        assert_eq!(link_count, 1);
        let applied_audit_count: i64 = query_scalar(
            "SELECT COUNT(*)::bigint FROM audit_log WHERE user_id = $1 AND action = 'share_created' AND entity_type = 'share_link' AND entity_id = $2",
        )
        .bind(&fixture.owner_user_id)
        .bind(&created_link_id)
        .fetch_one(&app.pool)
        .await
        .expect("applied Share audit count should load");
        assert_eq!(applied_audit_count, 1);
    })
    .await;
}

#[tokio::test]
async fn create_share_needs_one_connection_only() {
    with_api_test_app("share_create_single_connection", |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;
        let one_connection_pool = PgPoolOptions::new()
            .max_connections(1)
            .connect_with(app.pool.connect_options().as_ref().clone())
            .await
            .expect("single-connection Share pool should connect");
        let operation_id = "share-single-connection".to_string();
        let result = tokio::time::timeout(
            Duration::from_secs(2),
            crate::domains::operations::execute_create_share_operation(
                &one_connection_pool,
                crate::domains::operations::CreateShareOperationInput {
                    operation_id: operation_id.clone(),
                    user_id: fixture.owner_user_id,
                    item_id: fixture.item_id,
                    raw_body: br#"{"tokenHash":"single-connection"}"#.to_vec(),
                    token_hash: "10ef5131b9c182e8ae8a0c135e43ad2f5df86a07020f897bf7d4ee312f765a54"
                        .to_string(),
                    access_mode: ShareLinkAccessMode::Anyone,
                    is_one_time_use: false,
                    shows_sender: false,
                    expires_at: time::OffsetDateTime::now_utc() + time::Duration::days(1),
                    allowed_email: None,
                    encrypted_item_data: FIXTURE_ENCRYPTED_ITEM_DATA.to_string(),
                    encryption_iv: FIXTURE_ENCRYPTION_IV.to_string(),
                    client_id: Some("share-single-connection-client".to_string()),
                    base_share_url: "https://share.example.test/share/".to_string(),
                },
            ),
        )
        .await
        .expect("Share creation must not wait for a second pool connection")
        .expect("Share creation should resolve");
        match result {
            crate::domains::operations::OperationResolution::Outcome {
                outcome,
                newly_committed,
            } => {
                assert!(newly_committed);
                assert_eq!(
                    serde_json::to_value(outcome).expect("Share outcome should encode")
                        ["operationId"],
                    json!(operation_id),
                );
            }
            crate::domains::operations::OperationResolution::IdReused => {
                panic!("fresh Share Operation ID cannot be reused")
            }
        }
        one_connection_pool.close().await;
    })
    .await;
}

#[tokio::test]
async fn verify_email_and_access_returns_payload_and_counts_the_access() {
    with_api_test_app("share_verify_email_success", |app| async move {
			let fixture = build_share_router_fixture(&app.pool).await;

			let response = app
				.api_json(Method::POST, &format!("/api/v1/public/share-links/{}/email-accesses", fixture.email_link_token.clone()), Some(json!({

						"email": fixture.allowed_email.clone(),
						"code": fixture.verification_code.clone()
					})), unauthenticated_json_headers())
				.await;

			response.assert_contract_status();
			assert_eq!(
				response.body["encryptedItemData"],
				json!(FIXTURE_ENCRYPTED_ITEM_DATA),
			);

			let verification_state = query_as::<_, ShareVerificationStateRow>(
				"SELECT attempts, used_at FROM verification_code WHERE share_link_id = $1 AND email = $2 LIMIT 1",
			)
			.bind(&fixture.email_link_id)
			.bind(&fixture.allowed_email)
			.fetch_one(&app.pool)
			.await
			.expect("verification state should load");
			assert_eq!(verification_state.attempts, 0);
			assert!(verification_state.used_at.is_some());

			let link_state = query_as::<_, ShareLinkStateRow>(
				"SELECT status::text AS status, access_count, max_access_count, is_one_time_use, last_accessed_at FROM share_link WHERE id = $1 LIMIT 1",
			)
			.bind(&fixture.email_link_id)
			.fetch_one(&app.pool)
			.await
			.expect("email-restricted link state should load");
			assert_eq!(link_state.status, "active");
			assert_eq!(link_state.access_count, 1);
		})
		.await;
}

#[tokio::test]
async fn verify_email_and_access_rejects_invalid_codes_and_increments_attempts() {
    with_api_test_app("share_verify_email_invalid_code", |app| async move {
			let fixture = build_share_router_fixture(&app.pool).await;

			let response = app
				.api_json(Method::POST, &format!("/api/v1/public/share-links/{}/email-accesses", fixture.email_link_token.clone()), Some(json!({

						"email": fixture.allowed_email.clone(),
						"code": "000000"
					})), unauthenticated_json_headers())
				.await;

			response.assert_contract_status();
			assert_handler_error(
				&response.body,
				"BAD_REQUEST",
				"Invalid or expired verification code",
			);

			let verification_state = query_as::<_, ShareVerificationStateRow>(
				"SELECT attempts, used_at FROM verification_code WHERE share_link_id = $1 AND email = $2 LIMIT 1",
			)
			.bind(&fixture.email_link_id)
			.bind(&fixture.allowed_email)
			.fetch_one(&app.pool)
			.await
			.expect("verification attempts should load");
			assert_eq!(verification_state.attempts, 1);
			assert!(verification_state.used_at.is_none());
		})
		.await;
}

#[tokio::test]
async fn share_email_verification_lockout_burns_pending_code() {
    with_api_test_app_state(
        "share_email_verification_lockout",
        |state| {
            with_test_config(
                state,
                &[
                    ("RATE_LIMIT_SHARE_EMAIL_VERIFY_MAX", "2"),
                    ("RATE_LIMIT_SHARE_EMAIL_VERIFY_LOCK_MINUTES", "15"),
                ],
            )
        },
        |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;

        let wrong = || async {
            app.api_json(Method::POST, &format!("/api/v1/public/share-links/{}/email-accesses", fixture.email_link_token.clone()), Some(json!({

                    "email": fixture.allowed_email.clone(),
                    "code": "000000"
                })), unauthenticated_json_headers())
            .await
        };

        let first = wrong().await;
        assert_handler_error(
            &first.body,
            "BAD_REQUEST",
            "Invalid or expired verification code",
        );

        let locked = wrong().await;
        assert_handler_error(
            &locked.body,
            "RATE_LIMITED",
            crate::shared::rate_limit::RATE_LIMITED_MESSAGE,
        );

        let state = query_as::<_, ShareVerificationStateRow>(
            "SELECT attempts, used_at FROM verification_code WHERE share_link_id = $1 AND email = $2 LIMIT 1",
        )
        .bind(&fixture.email_link_id)
        .bind(&fixture.allowed_email)
        .fetch_one(&app.pool)
        .await
        .expect("share verification state should load");
        assert_eq!(state.attempts, 2);
        assert!(state.used_at.is_some());

        let correct = app
            .api_json(Method::POST, &format!("/api/v1/public/share-links/{}/email-accesses", fixture.email_link_token), Some(json!({

                    "email": fixture.allowed_email,
                    "code": fixture.verification_code
                })), unauthenticated_json_headers())
            .await;
        assert_handler_error(
            &correct.body,
            "RATE_LIMITED",
            crate::shared::rate_limit::RATE_LIMITED_MESSAGE,
        );
        },
    )
    .await;
}

#[tokio::test]
async fn create_share_via_api_persists_link_and_allowed_email() {
    with_api_test_app("share_create_happy_path", |app| async move {
			let fixture = build_share_actor_fixture(&app.pool).await;
			let session = app.issue_session(&fixture.user_id).await;
			let expected_base_share_url = format!(
				"{}/share/",
				app.state
					.config
					.server
					.web_app_url
					.trim_end_matches('/'),
			);

			let response = app
				.api_json(Method::POST, &format!("/api/v1/items/{}/share-links", fixture.item_id), Some(json!({

						"tokenHash": hash_token(FIXTURE_RAW_SHARE_TOKEN),
						"accessMode": "email-restricted",
						"isOneTimeUse": true,
						"expiresIn": "1day",
						"allowedEmail": "Bob@example.com",
						"encryptedItemData": "encrypted-item-data",
						"encryptionIv": "item-iv"
					})), share_operation_headers(&session.token, "share-email-operation"))
				.await;

			response.assert_contract_status();
			assert_eq!(response.body["result"]["baseShareUrl"], json!(expected_base_share_url));

			let link_id = response.body["result"]["shareLinkId"]
				.as_str()
				.expect("share link id should be present");

			let stored_link = query_as::<_, ShareLinkTestRow>(
				"SELECT id, created_by_id, access_mode::text AS access_mode, is_one_time_use, max_access_count FROM share_link WHERE id = $1 LIMIT 1",
			)
			.bind(link_id)
			.fetch_one(&app.pool)
			.await
			.expect("share link should be stored");

			assert_eq!(stored_link.id, link_id);
			assert_eq!(stored_link.created_by_id, fixture.user_id);
			assert_eq!(stored_link.access_mode, "email-restricted");
			assert!(stored_link.is_one_time_use);
			assert_eq!(stored_link.max_access_count, Some(1));

			let allowed_email = query_scalar::<_, Option<String>>(
				"SELECT allowed_email FROM share_link WHERE id = $1",
			)
			.bind(link_id)
			.fetch_one(&app.pool)
			.await
			.expect("the allowed email should be stored");

			assert_eq!(allowed_email.as_deref(), Some("bob@example.com"));
		})
		.await;
}

#[tokio::test]
async fn create_share_rejects_reused_operation_identity_with_different_bytes() {
    with_api_test_app("share_create_rejects_identity_reuse", |app| async move {
        let fixture = build_share_actor_fixture(&app.pool).await;
        let session = app.issue_session(&fixture.user_id).await;
        let headers = share_operation_headers(&session.token, "share-reused-identity");
        let first = app
            .api_json(
                Method::POST,
                &format!("/api/v1/items/{}/share-links", fixture.item_id),
                Some(sample_create_share_params()),
                headers.clone(),
            )
            .await;
        first.assert_contract_status();

        let mut changed = sample_create_share_params();
        changed["tokenHash"] =
            json!("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        let response = app
            .api_json(
                Method::POST,
                &format!("/api/v1/items/{}/share-links", fixture.item_id),
                Some(changed),
                headers,
            )
            .await;

        assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_handler_error(
            &response.body,
            "OPERATION_ID_REUSED",
            "The Operation ID was already used for different immutable request bytes.",
        );
        let created: i64 = query_scalar(
            "SELECT COUNT(*)::bigint FROM share_link WHERE item_id = $1 AND created_by_id = $2",
        )
        .bind(&fixture.item_id)
        .bind(&fixture.user_id)
        .fetch_one(&app.pool)
        .await
        .expect("share link count should load");
        assert_eq!(created, 1);
    })
    .await;
}

#[tokio::test]
async fn create_share_via_api_rejects_invalid_access_mode() {
    with_api_test_app("share_create_invalid_access_mode", |app| async move {
        let fixture = build_share_actor_fixture(&app.pool).await;
        let session = app.issue_session(&fixture.user_id).await;

        let response = app
            .api_json(
                Method::POST,
                &format!("/api/v1/items/{}/share-links", fixture.item_id),
                Some(json!({

                    "accessMode": "invalid-mode",
                    "isOneTimeUse": false,
                    "expiresIn": "1day",
                    "allowedEmail": null,
                    "encryptedItemData": "encrypted-item-data",
                    "encryptionIv": "item-iv"
                })),
                authenticated_json_headers(&session.token),
            )
            .await;

        response.assert_contract_status();
        assert_eq!(response.body["code"], json!("INVALID_REQUEST"));

        let share_link_count = query_scalar::<_, i64>("SELECT COUNT(*)::bigint FROM share_link")
            .fetch_one(&app.pool)
            .await
            .expect("share link count should load");

        assert_eq!(share_link_count, 0);
    })
    .await;
}

#[tokio::test]
async fn api_content_type_rejects_non_json_share_requests() {
    with_api_test_app("share_api_content_type_non_json", |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;
        let session = app.issue_session(&fixture.owner_user_id).await;
        let mut headers = authenticated_json_headers(&session.token);
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("text/plain"));

        let response = app
            .api_bytes(
                axum::http::Method::POST,
                &format!("/api/v1/items/{}/share-links", fixture.item_id),
                b"not-json".to_vec(),
                headers,
            )
            .await;

        assert_eq!(response.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
        assert_eq!(response.body["code"], json!("UNSUPPORTED_MEDIA_TYPE"));
    })
    .await;
}

async fn build_share_actor_fixture(pool: &PgPool) -> ShareActorFixture {
    let user_id = "user_share_owner".to_string();
    let team_id = "team_share_owner".to_string();
    let vault_id = "vault_share_owner".to_string();
    let item_id = "item_share_owner".to_string();

    seed_user(pool, &user_id, "Share Owner", "owner@example.com").await;
    seed_team(pool, &team_id, "Personal Team", &user_id, "personal").await;
    assign_user_to_team(pool, &user_id, &team_id, "owner").await;
    seed_vault(
        pool,
        &vault_id,
        "Personal Vault",
        "personal",
        &user_id,
        Some(&team_id),
    )
    .await;
    seed_vault_key(
        pool,
        "vault_key_share_owner",
        &vault_id,
        &user_id,
        "encrypted-vault-key",
        "owner",
    )
    .await;
    seed_item(
        pool,
        &item_id,
        &vault_id,
        "login",
        "encrypted-item",
        "item-iv",
        &user_id,
    )
    .await;

    ShareActorFixture { user_id, item_id }
}

async fn build_share_router_fixture(pool: &PgPool) -> ShareRouterFixture {
    let owner_user_id = "share_owner_user".to_string();
    let admin_user_id = "share_admin_user".to_string();
    let member_user_id = "share_member_user".to_string();
    let read_only_user_id = "share_read_only_user".to_string();
    let outsider_user_id = "share_outsider_user".to_string();
    let team_id = "share_team_main".to_string();
    let vault_id = "share_vault_main".to_string();
    let item_id = "share_item_main".to_string();

    seed_user(
        pool,
        &owner_user_id,
        "Share Owner",
        "share-owner@example.com",
    )
    .await;
    seed_user(
        pool,
        &admin_user_id,
        "Share Admin",
        "share-admin@example.com",
    )
    .await;
    seed_user(
        pool,
        &member_user_id,
        "Share Member",
        "share-member@example.com",
    )
    .await;
    seed_user(
        pool,
        &read_only_user_id,
        "Share Read Only",
        "share-read-only@example.com",
    )
    .await;
    seed_user(
        pool,
        &outsider_user_id,
        "Share Outsider",
        "share-outsider@example.com",
    )
    .await;

    seed_team(pool, &team_id, "Share Team", &owner_user_id, "organization").await;
    assign_user_to_team(pool, &owner_user_id, &team_id, "owner").await;
    assign_user_to_team(pool, &admin_user_id, &team_id, "admin").await;
    assign_user_to_team(pool, &member_user_id, &team_id, "member").await;
    assign_user_to_team(pool, &read_only_user_id, &team_id, "member").await;
    assign_user_to_team(pool, &outsider_user_id, &team_id, "member").await;

    seed_vault(
        pool,
        &vault_id,
        "Share Vault",
        "team",
        &owner_user_id,
        Some(&team_id),
    )
    .await;
    seed_vault_key(
        pool,
        "share_vault_key_owner",
        &vault_id,
        &owner_user_id,
        "encrypted-vault-key-owner",
        "owner",
    )
    .await;
    seed_vault_key(
        pool,
        "share_vault_key_admin",
        &vault_id,
        &admin_user_id,
        "encrypted-vault-key-admin",
        "admin",
    )
    .await;
    seed_vault_key(
        pool,
        "share_vault_key_member",
        &vault_id,
        &member_user_id,
        "encrypted-vault-key-member",
        "member",
    )
    .await;
    seed_vault_key(
        pool,
        "share_vault_key_read_only",
        &vault_id,
        &read_only_user_id,
        "encrypted-vault-key-read-only",
        "read-only",
    )
    .await;

    seed_item(
        pool,
        &item_id,
        &vault_id,
        "login",
        "encrypted-item",
        "item-iv",
        &owner_user_id,
    )
    .await;

    let owner_link_id = "share_link_owner".to_string();
    let owner_token = share_token('1');
    let email_link_id = "share_link_email".to_string();
    let email_link_token = share_token('2');
    let member_link_id = "share_link_member".to_string();
    let member_token = share_token('3');
    let read_only_link_id = "share_link_read_only".to_string();
    let read_only_token = share_token('4');
    let one_time_link_id = "share_link_one_time".to_string();
    let one_time_token = share_token('5');
    let revoked_link_id = "share_link_revoked".to_string();
    let revoked_token = share_token('6');
    let now = time::OffsetDateTime::now_utc();

    seed_share_link(
        pool,
        &owner_link_id,
        &item_id,
        &owner_user_id,
        &owner_token,
        "anyone",
        "active",
        false,
        0,
        None,
        now + time::Duration::days(2),
    )
    .await;
    seed_share_link(
        pool,
        &email_link_id,
        &item_id,
        &owner_user_id,
        &email_link_token,
        "email-restricted",
        "active",
        false,
        0,
        None,
        now + time::Duration::days(2),
    )
    .await;
    seed_share_link(
        pool,
        &member_link_id,
        &item_id,
        &member_user_id,
        &member_token,
        "anyone",
        "active",
        false,
        0,
        None,
        now + time::Duration::days(2),
    )
    .await;
    seed_share_link(
        pool,
        &read_only_link_id,
        &item_id,
        &read_only_user_id,
        &read_only_token,
        "anyone",
        "active",
        false,
        0,
        None,
        now + time::Duration::days(2),
    )
    .await;
    seed_share_link(
        pool,
        &one_time_link_id,
        &item_id,
        &owner_user_id,
        &one_time_token,
        "anyone",
        "active",
        true,
        0,
        Some(1),
        now + time::Duration::days(2),
    )
    .await;
    seed_share_link(
        pool,
        &revoked_link_id,
        &item_id,
        &owner_user_id,
        &revoked_token,
        "anyone",
        "revoked",
        false,
        0,
        None,
        now + time::Duration::days(2),
    )
    .await;

    let allowed_email = "allowed@example.com".to_string();
    let verification_code = "123456".to_string();

    seed_share_access_log(
        pool,
        "share_access_log_success",
        &owner_link_id,
        Some("viewer@example.com"),
        true,
        None,
        now - time::Duration::minutes(1),
    )
    .await;
    seed_share_access_log(
        pool,
        "share_access_log_failure",
        &owner_link_id,
        Some("blocked@example.com"),
        false,
        Some("Invalid code"),
        now - time::Duration::minutes(2),
    )
    .await;

    seed_share_email_verification(
        pool,
        "share_verification_primary",
        &email_link_id,
        &allowed_email,
        &verification_code,
        0,
        5,
        now + time::Duration::minutes(15),
        now - time::Duration::minutes(2),
        None,
    )
    .await;
    ShareRouterFixture {
        owner_user_id,
        admin_user_id,
        member_user_id,
        read_only_user_id,
        outsider_user_id,
        item_id,
        owner_link_id,
        email_link_id,
        email_link_token,
        member_link_id,
        read_only_link_id,
        one_time_link_id,
        one_time_token,
        revoked_token,
        allowed_email,
        verification_code,
    }
}

/// `token` is the plaintext the tests hand to the public API routes; only its digest is
/// stored, exactly as `share.create` writes it.
#[allow(clippy::too_many_arguments)]
async fn seed_share_link(
    pool: &PgPool,
    id: &str,
    item_id: &str,
    created_by_id: &str,
    token: &str,
    access_mode: &str,
    status: &str,
    is_one_time_use: bool,
    access_count: i32,
    max_access_count: Option<i32>,
    expires_at: time::OffsetDateTime,
) {
    query(
			"INSERT INTO share_link (id, item_id, created_by_id, token_hash, status, access_mode, is_one_time_use, encrypted_item_data, encryption_iv, access_count, max_access_count, expires_at, ended_at, allowed_email) SELECT $1, $2, $3, $4, $5::share_link_status, $6::share_link_access_mode, $7, CASE WHEN active THEN $8 END, CASE WHEN active THEN $9 END, $10, $11, $12, CASE WHEN NOT active THEN now() END, CASE WHEN $6 = 'email-restricted' THEN 'allowed@example.com' END FROM (SELECT $5 = 'active' AS active) AS link",
		)
		.bind(id)
		.bind(item_id)
		.bind(created_by_id)
		.bind(hash_token(token))
		.bind(status)
		.bind(access_mode)
		.bind(is_one_time_use)
		.bind(FIXTURE_ENCRYPTED_ITEM_DATA)
		.bind(FIXTURE_ENCRYPTION_IV)
		.bind(access_count)
		.bind(max_access_count)
		.bind(expires_at)
		.execute(pool)
		.await
		.expect("share link should seed");
}

async fn seed_share_access_log(
    pool: &PgPool,
    id: &str,
    share_link_id: &str,
    accessed_by_email: Option<&str>,
    success: bool,
    failure_reason: Option<&str>,
    accessed_at: time::OffsetDateTime,
) {
    query(
			"INSERT INTO share_access_log (id, share_link_id, accessed_by_email, ip_address, user_agent, success, failure_reason, accessed_at) VALUES ($1, $2, $3, NULL, NULL, $4, $5, $6)",
		)
		.bind(id)
		.bind(share_link_id)
		.bind(accessed_by_email)
		.bind(success)
		.bind(failure_reason)
		.bind(accessed_at)
		.execute(pool)
		.await
		.expect("share access log should seed");
}

#[allow(clippy::too_many_arguments)]
async fn seed_share_email_verification(
    pool: &PgPool,
    id: &str,
    share_link_id: &str,
    email: &str,
    code: &str,
    attempts: i32,
    max_attempts: i32,
    expires_at: time::OffsetDateTime,
    created_at: time::OffsetDateTime,
    used_at: Option<time::OffsetDateTime>,
) {
    query(
			"INSERT INTO verification_code (id, purpose, share_link_id, email, code_hash, attempts, max_attempts, expires_at, created_at, used_at) VALUES ($1, 'share_email', $2, $3, $4, $5, $6, $7, $8, $9)",
		)
		.bind(id)
		.bind(share_link_id)
		.bind(email)
		.bind(hash_token(code))
		.bind(attempts)
		.bind(max_attempts)
		.bind(expires_at)
		.bind(created_at)
		.bind(used_at)
		.execute(pool)
		.await
		.expect("share email verification should seed");
}

#[tokio::test]
async fn create_share_via_api_is_daily_rate_limited() {
    with_api_test_app_state(
        "share_create_daily_rate_limit",
        |state| with_test_config(state, &[("SHARE_LINK_DAILY_LIMIT", "2")]),
        |app| async move {
            let fixture = build_share_router_fixture(&app.pool).await;
            let session = app.issue_session(&fixture.owner_user_id).await;

            let params = json!({
                "tokenHash": hash_token(FIXTURE_RAW_SHARE_TOKEN),
                "accessMode": "anyone",
                "isOneTimeUse": false,
                "expiresIn": "1day",
                "allowedEmail": null,
                "encryptedItemData": FIXTURE_ENCRYPTED_ITEM_DATA,
                "encryptionIv": FIXTURE_ENCRYPTION_IV
            });

            for index in 0..2 {
                let mut params = params.clone();
                params["tokenHash"] = json!(hash_token(&format!("link {index}")));
                let mut headers = authenticated_json_headers(&session.token);
                headers.insert(
                    "idempotency-key",
                    HeaderValue::from_str(&format!("share-rate-{index}"))
                        .expect("test Operation ID should be a header"),
                );
                let response = app
                    .api_json(
                        Method::POST,
                        &format!("/api/v1/items/{}/share-links", fixture.item_id),
                        Some(params),
                        headers,
                    )
                    .await;
                response.assert_contract_status();
                assert_eq!(response.body["result"]["status"], "applied");
            }

            let blocked = app
                .api_json(
                    Method::POST,
                    &format!("/api/v1/items/{}/share-links", fixture.item_id),
                    Some(params.clone()),
                    share_operation_headers(&session.token, "share-rate-blocked"),
                )
                .await;
            blocked.assert_contract_status();
            assert_handler_error(
                &blocked.body,
                "RATE_LIMITED",
                "Daily share link limit reached",
            );
            // The day begins with the first link.
            let again_in = blocked.headers["retry-after"].to_str().unwrap();
            let again_in: u32 = again_in.parse().unwrap();
            assert!((86_000..=86_400).contains(&again_in), "{again_in}");
        },
    )
    .await;
}

#[tokio::test]
async fn at_most_a_hundred_links_of_an_item_are_listed_and_the_open_ones_first() {
    with_api_test_app("share_list_bound", |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;
        // Newer links of somebody else, all of them ended.
        query("INSERT INTO share_link (id, item_id, created_by_id, token_hash, status, expires_at, created_at, ended_at) SELECT 'ended_' || n, $1, $2, 'ended_' || n, 'revoked', now(), now() + interval '1 minute', now() FROM generate_series(1, 120) n")
            .bind(&fixture.item_id)
            .bind(&fixture.owner_user_id)
            .execute(&app.pool)
            .await
            .unwrap();
        for (user, listed, open) in [
            (&fixture.owner_user_id, 100, 5),
            (&fixture.member_user_id, 1, 1),
        ] {
            let session = app.issue_session(user).await;
            let path = format!("/api/v1/items/{}/share-links", fixture.item_id);
            let headers = authenticated_json_headers(&session.token);
            let answer = app.api_json(Method::GET, &path, None, headers).await;
            let links = answer.body["links"].as_array().unwrap();
            assert_eq!(links.len(), listed);
            let first = links.iter().take_while(|link| link["status"] == "active");
            assert_eq!(first.count(), open);
        }
    })
    .await;
}

#[tokio::test]
async fn a_link_that_is_asked_for_several_times_counts_once() {
    with_api_test_app("share_quota_once", |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;
        let session = app.issue_session(&fixture.owner_user_id).await;
        let ask = || {
            let body = json!({
                "tokenHash": hash_token("asked-for-several-times"),
                "accessMode": "anyone", "isOneTimeUse": false, "expiresIn": "1day",
                "allowedEmail": null, "encryptedItemData": FIXTURE_ENCRYPTED_ITEM_DATA,
                "encryptionIv": FIXTURE_ENCRYPTION_IV
            });
            let path = format!("/api/v1/items/{}/share-links", fixture.item_id);
            let headers = share_operation_headers(&session.token, "share-quota-once");
            let app = &app;
            async move { app.api_json(Method::POST, &path, Some(body), headers).await }
        };
        let mut answers = futures_util::future::join_all((0..6).map(|_| ask())).await;
        answers.push(ask().await);
        for answer in &answers {
            assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
            assert_eq!(answer.body, answers[0].body);
        }
        let counted: i32 =
            query_scalar("SELECT count FROM rate_limit_state WHERE scope = 'share_create_daily'")
                .fetch_one(&app.pool)
                .await
                .unwrap();
        assert_eq!(counted, 1);
    })
    .await;
}

#[tokio::test]
async fn refusals_of_a_link_are_one_entry_with_their_number() {
    with_api_test_app("share_refusals", |app| async move {
        let fixture = build_share_router_fixture(&app.pool).await;
        let link: String = query_scalar("SELECT id FROM share_link LIMIT 1")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        query("DELETE FROM share_access_log")
            .execute(&app.pool)
            .await
            .unwrap();
        let refuse = |reason| log_share_refusal(&app.pool, &link, None, reason);
        for logged in futures_util::future::join_all((0..20).map(|_| refuse("Link expired"))).await
        {
            logged.unwrap();
        }
        refuse("Verification lockout").await.unwrap();
        for _ in 0..2 {
            log_share_access(&app.pool, &link, None, None)
                .await
                .unwrap();
        }
        let entries: Vec<(bool, i32)> =
            sqlx::query_as("SELECT success, tries FROM share_access_log ORDER BY success, tries")
                .fetch_all(&app.pool)
                .await
                .unwrap();
        assert_eq!(entries, [(false, 1), (false, 20), (true, 1), (true, 1)]);
        // After an hour it is a new one.
        query("UPDATE share_access_log SET accessed_at = accessed_at - interval '2 hours'")
            .execute(&app.pool)
            .await
            .unwrap();
        refuse("Link expired").await.unwrap();
        let count: i64 = query_scalar("SELECT COUNT(*) FROM share_access_log WHERE NOT success")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(count, 3);
        drop(fixture);
    })
    .await;
}
