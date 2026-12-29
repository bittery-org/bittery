use crate::shared::validate_token;
use axum::{
    body::Body,
    http::{
        header::{AUTHORIZATION, CONTENT_TYPE},
        HeaderMap, HeaderValue, Method, Request, StatusCode,
    },
};
use bittery_crypto_core::srp6a::SrpClient;
use serde_json::json;
use sqlx::{query, query_as, query_scalar, AssertSqlSafe, PgPool};
use std::future::Future;

use super::account_deletion::account_deletion_credential_proof_for_test;
use super::{
    deterministic_fake_hint, header_value, normalize_email, parse_bearer_token,
    validate_hex_string, validate_login_attempt_id, validate_resource_id,
};
use crate::db::events::hash_token;
use crate::domains::auth::email::emailed_code_capture;
use crate::test_support::{
    accept_log_entries, assert_problem, assign_user_to_team, authenticated_json_headers,
    current_kdf_params, overtaken_by, own_vault_key, pause_account_deletion, public_key,
    remember_sign_in, seed_team, seed_user, seed_vault, seed_vault_key, vault_key_for_member,
    wait_for_advisory_waiters, with_api_test_app, with_api_test_app_state, with_test_config,
    AccountDeletionPoint, ApiTestApp, LiveTab, TEST_SERVER_NAME,
};
use time::{Duration, OffsetDateTime};

fn account_deletion_headers(token: &str, request_id: &str) -> HeaderMap {
    let mut headers = authenticated_json_headers(token);
    headers.insert("idempotency-key", request_id.parse().unwrap());
    headers
}

#[derive(Clone)]
pub(super) struct AuthCryptoFixture {
    pub(super) auth_password: String,
    pub(super) srp_salt: String,
    pub(super) srp_verifier: String,
    pub(super) secret_key_hint: String,
    pub(super) public_key: String,
    pub(super) encrypted_private_key: String,
    pub(super) encrypted_master_key: String,
    pub(super) recovery_key_hint: String,
    pub(super) recovery_key_proof: String,
}

pub(super) struct AuthAccountFixture {
    pub(super) user_id: String,
    email: String,
    vault_id: String,
}

pub(super) struct AuthInvitationFixture {
    team_vault_id: String,
    pub(super) invitation_token: String,
    pub(super) invited_email: String,
}

pub(super) struct LoginEphemeralFixture {
    pub(super) public_key: String,
    secret: String,
}

#[tokio::test]
async fn the_first_person_signs_up_signs_in_and_refreshes() {
    with_api_test_app(
        "the_first_person_signs_up_signs_in_and_refreshes",
        |app| async move {
            let email = "MixedCase.Auth@example.com";
            let normalized_email = normalize_email(email);
            let crypto = build_auth_crypto_fixture("public-signup", "signup-password-123");

            let registration = app
                .api_json(Method::GET, "/api/v1/auth/registration-status", None, unauthenticated_json_headers())
                .await;
            registration.assert_contract_status();
            assert_eq!(registration.body["allowPublicSignup"], json!(true));

            let unknown_email = app
                .api_json(Method::POST, "/api/v1/auth/email-checks", Some(json!({ "email": email })), unauthenticated_json_headers())
                .await;
            unknown_email.assert_contract_status();
            assert_eq!(unknown_email.body["exists"], json!(true));
            assert_eq!(
                unknown_email.body["secretKeyHint"],
                json!(deterministic_fake_hint(
                    &app.state.config.auth.jwt_secret,
                    &normalized_email
                )),
            );

            let signup = app
                .api_json(Method::POST, "/api/v1/auth/signups", Some(signup_params(&crypto, email)), unauthenticated_json_headers())
                .await;
            signup.assert_contract_status();
            assert_eq!(signup.status, StatusCode::CREATED);
            assert_eq!(signup.body, json!({ "success": true }));
            let user_id: String = query_scalar("SELECT id FROM \"user\"").fetch_one(&app.pool).await.unwrap();
            let token = app.issue_session(&user_id).await.token;

            let me = app
                .api_json(Method::GET, "/api/v1/users/me", None, authenticated_json_headers(&token))
                .await;
            me.assert_contract_status();
            assert_eq!(me.body["email"], json!(normalized_email));
            assert_eq!(me.body["hasRecoveryKey"], json!(true));
            assert_eq!(me.body["teamType"], "organization");
            assert_eq!(me.body["teamName"], "Bittery Instance");
            assert_eq!(me.body["role"], "owner");

            let existing_email = app
                .api_json(Method::POST, "/api/v1/auth/email-checks", Some(json!({ "email": normalized_email })), unauthenticated_json_headers())
                .await;
            existing_email.assert_contract_status();
            assert_eq!(
                existing_email.body["secretKeyHint"],
                json!(crypto.secret_key_hint),
            );

            let malformed_start = app
                .api_json(Method::POST, "/api/v1/auth/login-attempts", Some(json!({ "email": normalized_email, "clientPublicKey": "not-hex", "serverName": TEST_SERVER_NAME })), unauthenticated_json_headers())
                .await;
            malformed_start.assert_contract_status();
            assert_problem(
                &malformed_start.body,
                "BAD_REQUEST",
                "Invalid client public key",
            );

            let ephemeral = build_login_ephemeral_fixture();
            let start_login = app
					.api_json(Method::POST, "/api/v1/auth/login-attempts", Some(json!({ "email": normalized_email, "clientPublicKey": ephemeral.public_key, "serverName": TEST_SERVER_NAME })), unauthenticated_json_headers())
					.await;
            start_login.assert_contract_status();
            let start_ok = &start_login.body;
            let start_salt = start_ok["salt"].as_str().expect("salt should be returned");
            let server_public_key = start_ok["serverPublicKey"]
                .as_str()
                .expect("server public key should be returned");
            let client_proof = derive_login_proof(
                &ephemeral,
                start_salt,
                server_public_key,
                &crypto.auth_password);
            let attempt_id = start_ok["attemptId"]
                .as_str()
                .expect("login attempt ID should be returned");

            let finish_login = app
                .api_json(Method::POST, &format!("/api/v1/auth/login-attempts/{attempt_id}/finish"), Some(json!({

                        "clientPublicKey": ephemeral.public_key,
                        "clientProof": client_proof,
                    })), unauthenticated_json_headers())
                .await;
            finish_login.assert_contract_status();
            assert_eq!(finish_login.body["user"]["email"], json!(normalized_email));
            let login_token = finish_login.body["token"]
                .as_str()
                .expect("login token should exist")
                .to_string();

            let refreshed = app
                .api_json(Method::POST, "/api/v1/sessions/current/refresh", None, authenticated_json_headers(&login_token))
                .await;
            refreshed.assert_contract_status();
            let refreshed_token = refreshed.body["token"]
                .as_str()
                .expect("refresh token should exist")
                .to_string();
            assert_ne!(refreshed_token, login_token);
        },
    )
    .await;
}

/// The first person needs no mail provider, only the Server.
#[tokio::test]
async fn the_first_signup_works_on_a_server_without_mail() {
    with_api_test_app_state(
        "first_signup_without_mail",
        |state| {
            with_test_config(
                state,
                &[
                    ("BITTERY_ENABLE_DEV_AUTH_STUBS", "false"),
                    ("NODE_ENV", "production"),
                    ("DATABASE_MAX_CONNECTIONS", "5"),
                ],
            )
        },
        |app| async move {
            let crypto = build_auth_crypto_fixture("first-admin", "bootstrap-password");
            let signup = post_signup(&app, signup_params(&crypto, "admin@example.com")).await;

            signup.assert_contract_status();
            assert_eq!(signup.status, StatusCode::CREATED, "{}", signup.body);
        },
    )
    .await;
}

#[tokio::test]
async fn the_first_vault_has_the_name_that_the_person_reads_and_the_sign_of_a_person() {
    with_api_test_app("first_vault_name", |app| async move {
        let crypto = build_auth_crypto_fixture("first-vault", "bootstrap-password");
        let mut params = signup_params(&crypto, "lena@example.com");
        for refused in ["", " ", &"n".repeat(201)] {
            params["vaultName"] = json!(refused);
            let answer = post_signup(&app, params.clone()).await;
            assert_eq!(answer.status, StatusCode::BAD_REQUEST);
        }
        params["vaultName"] = json!("Privat");
        post_signup(&app, params).await.assert_contract_status();
        let faces: Vec<String> = query_scalar("SELECT name || ' ' || icon FROM vault")
            .fetch_all(&app.pool)
            .await
            .expect("vaults should load");
        assert_eq!(faces, ["Privat person"]);
    })
    .await;
}

#[tokio::test]
async fn a_second_signup_without_an_invitation_is_refused() {
    with_api_test_app("second_signup_refused", |app| async move {
        let first = build_auth_crypto_fixture("first-person", "first-password");
        let admin = post_signup(&app, signup_params(&first, "admin@example.com")).await;
        assert_eq!(admin.status, StatusCode::CREATED, "{}", admin.body);

        let registration = app
            .api_json(
                Method::GET,
                "/api/v1/auth/registration-status",
                None,
                unauthenticated_json_headers(),
            )
            .await;
        assert_eq!(registration.body["allowPublicSignup"], json!(false));

        let second = build_auth_crypto_fixture("second-person", "second-password");
        let refused = post_signup(&app, signup_params(&second, "second@example.com")).await;

        refused.assert_contract_status();
        assert_problem(&refused.body, "FORBIDDEN", SIGNUP_CLOSED);
        assert_eq!(registered_users(&app.pool).await, 1);
    })
    .await;
}

/// Both requests find an empty Server and wait for the write order. Only the first one to get it
/// may become the administrator.
#[tokio::test]
async fn two_first_signups_at_the_same_time_give_one_administrator() {
    with_api_test_app("two_first_signups", |app| async move {
        let one = build_auth_crypto_fixture("first-one", "first-password");
        let two = build_auth_crypto_fixture("first-two", "second-password");
        let ahead = crate::db::events::begin_sync_event_transaction(&app.pool)
            .await
            .expect("the write order should be free");
        let release = async {
            wait_for_advisory_waiters(&app.pool, 2).await;
            ahead.commit().await.expect("the write order should end");
        };

        let (one, two, ()) = tokio::join!(
            post_signup(&app, signup_params(&one, "one@example.com")),
            post_signup(&app, signup_params(&two, "two@example.com")),
            release,
        );

        let (created, refused) = if one.status == StatusCode::CREATED {
            (one, two)
        } else {
            (two, one)
        };
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
        assert_problem(&refused.body, "FORBIDDEN", SIGNUP_CLOSED);
        assert_eq!(registered_users(&app.pool).await, 1);
        let teams: i64 = query_scalar("SELECT COUNT(*) FROM team")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(teams, 1);
    })
    .await;
}

/// Others wrap Vault keys for it, so it is checked before anybody gets it.
#[tokio::test]
async fn a_signup_needs_a_public_key_and_a_vault_key_in_their_forms() {
    with_api_test_app("signup_key_forms", |app| async move {
        let crypto = build_auth_crypto_fixture("forms", "password");
        let valid = signup_params(&crypto, "forms@example.com");
        let zeros = format!("BPK1-{}==", "A".repeat(1622));
        assert_eq!(zeros.len(), crypto.public_key.len());
        for (field, value) in [
            ("publicKey", ""),
            ("publicKey", "-----BEGIN PUBLIC KEY-----"),
            ("publicKey", &crypto.public_key[..1628]),
            ("publicKey", &format!("{}\n", crypto.public_key)),
            ("publicKey", &zeros),
            ("encryptedVaultKey", "wrapped"),
            ("encryptedVaultKey", &vault_key_for_member("forms")),
        ] {
            let mut body = valid.clone();
            body[field] = json!(value);
            let refused = post_signup(&app, body).await;
            refused.assert_contract_status();
            assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{field} {value}");
        }
        assert_eq!(registered_users(&app.pool).await, 0);
        let created = post_signup(&app, valid).await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    })
    .await;
}

const SIGNUP_CLOSED: &str = "Public registration is disabled. Ask an admin for an invite link.";

async fn post_signup(
    app: &ApiTestApp,
    body: serde_json::Value,
) -> crate::test_support::ApiTestResponse {
    app.api_json(
        Method::POST,
        "/api/v1/auth/signups",
        Some(body),
        unauthenticated_json_headers(),
    )
    .await
}

async fn registered_users(pool: &PgPool) -> i64 {
    query_scalar("SELECT COUNT(*) FROM \"user\"")
        .fetch_one(pool)
        .await
        .expect("users should count")
}

#[tokio::test]
async fn auth_invited_signup_handles_missing_and_valid_invitations() {
    with_api_test_app(
        "auth_invited_signup_handles_missing_and_valid_invitations",
        |app| async move {
            let fixture = build_auth_invitation_fixture(&app.pool, "signup").await;
            let missing_crypto =
                build_auth_crypto_fixture("invitation-missing", "invite-missing-pass");

            let (user_id, vault_id) = signup_ids();
            let missing = app
                .api_json(
                    Method::POST,
                    "/api/v1/auth/signups",
                    Some(json!({
                        "invitationToken": build_valid_token("missing_invite"),
"userId": user_id,
        "vaultId": vault_id,
        "vaultName": "Personal",
"serverName": TEST_SERVER_NAME,
                        "email": fixture.invited_email,
                        "name": "Invited User",
                        "secretKeyHint": missing_crypto.secret_key_hint,
                        "srpSalt": missing_crypto.srp_salt,
                        "srpVerifier": missing_crypto.srp_verifier,
                        "publicKey": missing_crypto.public_key,
                        "encryptedPrivateKey": missing_crypto.encrypted_private_key,
                        "encryptedMasterKey": missing_crypto.encrypted_master_key,
                        "recoveryKeyHint": missing_crypto.recovery_key_hint,
                        "recoveryKeyProof": missing_crypto.recovery_key_proof,
                        "encryptedVaultKey": own_vault_key(&vault_id, &user_id, 1),
                        "kdfParams": current_kdf_params(),
                    })),
                    unauthenticated_json_headers(),
                )
                .await;
            missing.assert_contract_status();
            assert_problem(
                &missing.body,
                "NOT_FOUND",
                "Invitation not found or already used",
            );

            let crypto = build_auth_crypto_fixture("invitation-success", "invite-success-pass");

            let (user_id, vault_id) = signup_ids();
            let signup = app
                .api_json(
                    Method::POST,
                    "/api/v1/auth/signups",
                    Some(json!({
                        "invitationToken": fixture.invitation_token,
"userId": user_id,
        "vaultId": vault_id,
        "vaultName": "Personal",
"serverName": TEST_SERVER_NAME,
                        "email": fixture.invited_email,
                        "name": "Invited User",
                        "secretKeyHint": crypto.secret_key_hint,
                        "srpSalt": crypto.srp_salt,
                        "srpVerifier": crypto.srp_verifier,
                        "publicKey": crypto.public_key,
                        "encryptedPrivateKey": crypto.encrypted_private_key,
                        "encryptedMasterKey": crypto.encrypted_master_key,
                        "recoveryKeyHint": crypto.recovery_key_hint,
                        "recoveryKeyProof": crypto.recovery_key_proof,
                        "encryptedVaultKey": own_vault_key(&vault_id, &user_id, 1),
                        "kdfParams": current_kdf_params(),
                    })),
                    unauthenticated_json_headers(),
                )
                .await;
            signup.assert_contract_status();
            let vaults: i64 = query_scalar("SELECT count(*) FROM vault_key key JOIN \"user\" u ON u.id = key.user_id WHERE u.email = $1")
                .bind(&fixture.invited_email)
                .fetch_one(&app.pool)
                .await
                .unwrap();
            assert_eq!(vaults, 1, "only the own Vault");
            let waiting: Vec<String> = query_scalar("SELECT vault_id FROM vault_access_waiting")
                .fetch_all(&app.pool)
                .await
                .unwrap();
            assert_eq!(waiting, [fixture.team_vault_id]);
        },
    )
    .await;
}

#[tokio::test]
async fn an_invited_signup_checks_the_invitation_when_its_turn_comes() {
    with_api_test_app("auth_invited_signup_order", |app| async move {
        let fixture = build_auth_invitation_fixture(&app.pool, "order").await;
        let crypto = build_auth_crypto_fixture("invitation-order", "invite-order-pass");
        let (user_id, vault_id) = signup_ids();
        let signup = app.api_json(
            Method::POST,
            "/api/v1/auth/signups",
            Some(json!({
                    "invitationToken": fixture.invitation_token,
            "userId": user_id,
            "vaultId": vault_id,
            "vaultName": "Personal",
            "serverName": TEST_SERVER_NAME,
                    "email": fixture.invited_email,
                    "name": "Invited User",
                    "secretKeyHint": crypto.secret_key_hint,
                    "srpSalt": crypto.srp_salt,
                    "srpVerifier": crypto.srp_verifier,
                    "publicKey": crypto.public_key,
                    "encryptedPrivateKey": crypto.encrypted_private_key,
                    "encryptedMasterKey": crypto.encrypted_master_key,
                    "recoveryKeyHint": crypto.recovery_key_hint,
                    "recoveryKeyProof": crypto.recovery_key_proof,
                    "encryptedVaultKey": own_vault_key(&vault_id, &user_id, 1),
                    "kdfParams": current_kdf_params(),
                })),
            unauthenticated_json_headers(),
        );

        let answer =
            crate::test_support::overtaken_by(&app.pool, "DELETE FROM team_invitation", signup)
                .await;

        assert_eq!(answer.status, StatusCode::NOT_FOUND, "{}", answer.body);
    })
    .await;
}

#[tokio::test]
async fn auth_recovery_flow_verifies_codes_returns_data_and_resets_password() {
    with_api_test_app(
        "auth_recovery_flow_verifies_codes_returns_data_and_resets_password",
        |app| async move {
            let fixture = build_seeded_auth_account_fixture(&app.pool, "recovery").await;
            let existing_session = app.issue_session(&fixture.user_id).await;

            let request_recovery = app
                .api_json(
                    Method::POST,
                    "/api/v1/auth/recovery-verifications",
                    Some(json!({ "email": fixture.email })),
                    unauthenticated_json_headers(),
                )
                .await;
            request_recovery.assert_contract_status();
            assert_eq!(request_recovery.body, json!({ "success": true, "codeRequired": true }));

            let code = latest_recovery_code(&app.pool, &fixture.email).await;

            let wrong_code = app
                .api_json(
                    Method::POST,
                    "/api/v1/auth/recovery-verifications/verify",
                    Some(json!({ "email": fixture.email, "code": "000000" })),
                    unauthenticated_json_headers(),
                )
                .await;
            wrong_code.assert_contract_status();
            assert_eq!(wrong_code.body["success"], json!(false));

            let verified = app
                .api_json(
                    Method::POST,
                    "/api/v1/auth/recovery-verifications/verify",
                    Some(json!({ "email": fixture.email, "code": code })),
                    unauthenticated_json_headers(),
                )
                .await;
            verified.assert_contract_status();
            assert_eq!(verified.body["success"], json!(true));
            let recovery_token = verified.body["recoveryToken"]
                .as_str()
                .expect("recovery token should exist")
                .to_string();

            let replayed_code = app
                .api_json(
                    Method::POST,
                    "/api/v1/auth/recovery-verifications/verify",
                    Some(json!({ "email": fixture.email, "code": code })),
                    unauthenticated_json_headers(),
                )
                .await;
            replayed_code.assert_contract_status();
            assert_eq!(replayed_code.body["success"], json!(false));
            assert!(replayed_code.body["recoveryToken"].is_null());

            let invalid_recovery = app
                .api_json(
                    Method::POST,
                    "/api/v1/auth/recovery-sessions/data",
                    Some(json!({ "recoveryToken": "invalid-token" })),
                    unauthenticated_json_headers(),
                )
                .await;
            invalid_recovery.assert_contract_status();
            assert_problem(
                &invalid_recovery.body,
                "UNAUTHORIZED",
                "Invalid recovery session",
            );

            // Its key is wrapped for the public key, so a new master password does not touch it.
            seed_vault(&app.pool, "shared", "Shared", "personal", &fixture.user_id, None).await;
            let shared = vault_key_for_member("shared");
            seed_vault_key(&app.pool, "shared-key", "shared", &fixture.user_id, &shared, "member").await;
            let recovery_data = app
                .api_json(
                    Method::POST,
                    "/api/v1/auth/recovery-sessions/data",
                    Some(json!({ "recoveryToken": recovery_token.clone() })),
                    unauthenticated_json_headers(),
                )
                .await;
            recovery_data.assert_contract_status();
            assert_eq!(recovery_data.body["userId"], json!(fixture.user_id));
            let sent = recovery_data.body["vaultKeys"].as_array().unwrap();
            let sent: Vec<_> = sent.iter().map(|key| &key["vaultId"]).collect();
            assert_eq!(sent, [&json!(fixture.vault_id)]);

            let next_crypto = build_auth_crypto_fixture("recovery-reset", "reset-password-123");
            let rejected_reset = app
                .api_json(
                    Method::POST,
                    "/api/v1/auth/recovery-sessions/reset-password",
                    Some(json!({
                        "recoveryToken": verified.body["recoveryToken"],
                        "srpSalt": next_crypto.srp_salt,
                        "srpVerifier": next_crypto.srp_verifier,
                        "encryptedPrivateKey": next_crypto.encrypted_private_key,
                        "encryptedMasterKey": next_crypto.encrypted_master_key,
                        "recoveryKeyHint": next_crypto.recovery_key_hint,
                        "recoveryKeyProof": next_crypto.recovery_key_proof,
                        "currentRecoveryKeyProof": recovery_key_proof("recovery"),
                        "secretKeyHint": next_crypto.secret_key_hint,
                        "encryptedVaultKeys": [{
                            "vaultId": fixture.vault_id,
                            "encryptedVaultKey": "k".repeat(crate::domains::vaults::key::ENCRYPTED_VAULT_KEY_MAX_BYTES + 1),
                            "vaultKeyVersion": 1
                        }],
                        "kdfParams": current_kdf_params(),
                    })),
                    unauthenticated_json_headers(),
                )
                .await;
            assert_problem(
                &rejected_reset.body,
                "BAD_REQUEST",
                "Invalid encrypted vault key",
            );
            // The key was replaced since the recovery data was read. The same recovery can go on.
            let outdated_reset = app
                .api_json(
                    Method::POST,
                    "/api/v1/auth/recovery-sessions/reset-password",
                    Some(json!({
                        "recoveryToken": verified.body["recoveryToken"],
                        "srpSalt": next_crypto.srp_salt,
                        "srpVerifier": next_crypto.srp_verifier,
                        "encryptedPrivateKey": next_crypto.encrypted_private_key,
                        "encryptedMasterKey": next_crypto.encrypted_master_key,
                        "recoveryKeyHint": next_crypto.recovery_key_hint,
                        "recoveryKeyProof": next_crypto.recovery_key_proof,
                        "currentRecoveryKeyProof": recovery_key_proof("recovery"),
                        "secretKeyHint": next_crypto.secret_key_hint,
                        "encryptedVaultKeys": [{
                            "vaultId": fixture.vault_id,
                            "encryptedVaultKey": own_vault_key(&fixture.vault_id, &fixture.user_id, 2),
                            "vaultKeyVersion": 2
                        }],
                        "kdfParams": current_kdf_params(),
                    })),
                    unauthenticated_json_headers(),
                )
                .await;
            outdated_reset.assert_contract_status();
            assert_eq!(outdated_reset.status, StatusCode::CONFLICT);
            assert_eq!(outdated_reset.body["code"], "VAULT_KEY_SUPERSEDED");
            let reset = app
                .api_json(
                    Method::POST,
                    "/api/v1/auth/recovery-sessions/reset-password",
                    Some(json!({
                        "recoveryToken": verified.body["recoveryToken"],
                        "srpSalt": next_crypto.srp_salt,
                        "srpVerifier": next_crypto.srp_verifier,
                        "encryptedPrivateKey": next_crypto.encrypted_private_key,
                        "encryptedMasterKey": next_crypto.encrypted_master_key,
                        "recoveryKeyHint": next_crypto.recovery_key_hint,
                        "recoveryKeyProof": next_crypto.recovery_key_proof,
                        "currentRecoveryKeyProof": recovery_key_proof("recovery"),
                        "secretKeyHint": next_crypto.secret_key_hint,
                        "encryptedVaultKeys": [{
                            "vaultId": fixture.vault_id,
                            "encryptedVaultKey": own_vault_key(&fixture.vault_id, &fixture.user_id, 1), "vaultKeyVersion": 1
                        }],
                        "kdfParams": current_kdf_params(),
                    })),
                    unauthenticated_json_headers(),
                )
                .await;
            reset.assert_contract_status();
            assert_eq!(reset.body, json!({ "success": true }));

            let reused_recovery = app
                .api_json(
                    Method::POST,
                    "/api/v1/auth/recovery-sessions/data",
                    Some(json!({ "recoveryToken": recovery_token })),
                    unauthenticated_json_headers(),
                )
                .await;
            assert_problem(
                &reused_recovery.body,
                "UNAUTHORIZED",
                "Invalid recovery session",
            );

            let session_count = query_scalar::<_, i64>(
                "SELECT COUNT(*)::bigint FROM session WHERE user_id = $1",
            )
            .bind(&fixture.user_id)
            .fetch_one(&app.pool)
            .await
            .expect("session count should load");
            assert_eq!(session_count, 0);
            assert!(app
                .state
                .sessions
                .verify_token(&existing_session.token)
                .await
                .expect("session lookup should succeed")
                .is_none());
        },
    )
    .await;
}

#[tokio::test]
async fn auth_account_mutations_update_credentials_and_revoke_sessions() {
    with_api_test_app(
        "auth_account_mutations_update_credentials_and_revoke_sessions",
        |app| async move {
            let fixture = build_seeded_auth_account_fixture(&app.pool, "mutations").await;
            let update_session = app.issue_session(&fixture.user_id).await;
            let update_crypto = build_auth_crypto_fixture("update-email", "update-email-pass");

            let code = email_change_code(&app, &fixture.user_id, "updated-auth@example.com").await;
            let update_email = app
                .api_json_proved(
                    Method::POST,
                    "/api/v1/users/me/email-changes",
                    Some(json!({
                        "newEmail": "updated-auth@example.com",
                        "code": code,
                        "srpSalt": update_crypto.srp_salt,
                        "srpVerifier": update_crypto.srp_verifier,
                        "encryptedPrivateKey": update_crypto.encrypted_private_key,
                        "encryptedVaultKeys": [{
                            "vaultId": fixture.vault_id,
                            "encryptedVaultKey": own_vault_key(&fixture.vault_id, &fixture.user_id, 1), "vaultKeyVersion": 1
                        }],
                        "kdfParams": current_kdf_params(),
                    })),
                    authenticated_json_headers(&update_session.token),
                )
                .await;
            update_email.assert_contract_status();
            assert_eq!(update_email.body["success"], json!(true));
            assert!(app
                .state
                .sessions
                .verify_token(&update_session.token)
                .await
                .expect("session lookup should succeed")
                .is_none());

            let updated_email =
                query_scalar::<_, String>("SELECT email FROM \"user\" WHERE id = $1")
                    .bind(&fixture.user_id)
                    .fetch_one(&app.pool)
                    .await
                    .expect("updated email should load");
            assert_eq!(updated_email, "updated-auth@example.com");

            let change_session = app.issue_session(&fixture.user_id).await;
            let change_crypto =
                build_auth_crypto_fixture("change-password", "change-password-pass");
            let oversized_key =
                "k".repeat(crate::domains::vaults::key::ENCRYPTED_VAULT_KEY_MAX_BYTES + 1);
            let rejected_password_rotation = app
                .api_json_proved(
                    Method::POST,
                    "/api/v1/users/me/password-changes",
                    Some(json!({
                        "srpSalt": change_crypto.srp_salt,
                        "srpVerifier": change_crypto.srp_verifier,
                        "encryptedPrivateKey": change_crypto.encrypted_private_key,
                        "encryptedVaultKeys": [{ "vaultId": fixture.vault_id, "encryptedVaultKey": oversized_key, "vaultKeyVersion": 1 }],
                        "kdfParams": current_kdf_params(),
                    })),
                    authenticated_json_headers(&change_session.token),
                )
                .await;
            assert_problem(
                &rejected_password_rotation.body,
                "BAD_REQUEST",
                "Invalid encrypted vault key",
            );
            let change_password = app
                .api_json_proved(
                    Method::POST,
                    "/api/v1/users/me/password-changes",
                    Some(json!({
                        "srpSalt": change_crypto.srp_salt,
                        "srpVerifier": change_crypto.srp_verifier,
                        "encryptedPrivateKey": change_crypto.encrypted_private_key,
                        "encryptedVaultKeys": [{
                            "vaultId": fixture.vault_id,
                            "encryptedVaultKey": own_vault_key(&fixture.vault_id, &fixture.user_id, 1), "vaultKeyVersion": 1
                        }],
                        "kdfParams": current_kdf_params(),
                    })),
                    authenticated_json_headers(&change_session.token),
                )
                .await;
            change_password.assert_contract_status();
            assert_eq!(change_password.body["success"], json!(true));
            assert!(app
                .state
                .sessions
                .verify_token(&change_session.token)
                .await
                .expect("session lookup should succeed")
                .is_none());

            let current_session = app.issue_session(&fixture.user_id).await;
            let other_session = app.issue_session(&fixture.user_id).await;
            let regenerate_crypto =
                build_auth_crypto_fixture("regen-secret-key", "regen-secret-pass");
            let rejected_secret_rotation = app
                .api_json_proved(
                    Method::POST,
                    "/api/v1/users/me/secret-key-rotations",
                    Some(json!({
                        "secretKeyHint": regenerate_crypto.secret_key_hint,
                        "srpSalt": regenerate_crypto.srp_salt,
                        "srpVerifier": regenerate_crypto.srp_verifier,
                        "encryptedPrivateKey": regenerate_crypto.encrypted_private_key,
                        "encryptedVaultKeys": [{ "vaultId": fixture.vault_id, "encryptedVaultKey": oversized_key, "vaultKeyVersion": 1 }],
                        "kdfParams": current_kdf_params(),
                    })),
                    authenticated_json_headers(&current_session.token),
                )
                .await;
            assert_problem(
                &rejected_secret_rotation.body,
                "BAD_REQUEST",
                "Invalid encrypted vault key",
            );
            let regenerate = app
                .api_json_proved(
                    Method::POST,
                    "/api/v1/users/me/secret-key-rotations",
                    Some(json!({
                        "secretKeyHint": regenerate_crypto.secret_key_hint,
                        "srpSalt": regenerate_crypto.srp_salt,
                        "srpVerifier": regenerate_crypto.srp_verifier,
                        "encryptedPrivateKey": regenerate_crypto.encrypted_private_key,
                        "encryptedVaultKeys": [{
                            "vaultId": fixture.vault_id,
                            "encryptedVaultKey": own_vault_key(&fixture.vault_id, &fixture.user_id, 1), "vaultKeyVersion": 1
                        }],
                        "kdfParams": current_kdf_params(),
                    })),
                    authenticated_json_headers(&current_session.token),
                )
                .await;
            regenerate.assert_contract_status();
            assert_eq!(regenerate.body["success"], json!(true));
            assert!(app
                .state
                .sessions
                .verify_token(&current_session.token)
                .await
                .expect("session lookup should succeed")
                .is_some());
            assert!(app
                .state
                .sessions
                .verify_token(&other_session.token)
                .await
                .expect("session lookup should succeed")
                .is_none());

            let recovery_session = app.issue_session(&fixture.user_id).await;
            let store_recovery = app
                .api_json_proved(
                    Method::PUT,
                    "/api/v1/users/me/recovery-key",
                    Some(json!({
                        "encryptedMasterKey": "stored-master-key",
                        "recoveryKeyHint": "stored-hint",
                        "recoveryKeyProof": "ab".repeat(32)
                    })),
                    authenticated_json_headers(&recovery_session.token),
                )
                .await;
            store_recovery.assert_contract_status();
            assert_eq!(store_recovery.body["success"], json!(true));

            let stored_hint = query_scalar::<_, Option<String>>(
                "SELECT recovery_key_hint FROM \"user\" WHERE id = $1",
            )
            .bind(&fixture.user_id)
            .fetch_one(&app.pool)
            .await
            .expect("recovery hint should load");
            assert_eq!(stored_hint.as_deref(), Some("stored-hint"));
        },
    )
    .await;
}

/// Whoever has only the token of a Session cannot take the Account over with it.
#[tokio::test]
async fn a_session_alone_changes_no_credentials() {
    with_api_test_app("credential_change_proof", |app| async move {
        let fixture = build_seeded_auth_account_fixture(&app.pool, "proof").await;
        seed_user(&app.pool, "other", "Other", "other@example.com").await;
        let next = build_auth_crypto_fixture("proof-next", "next-pass");
        let credentials = |extra: serde_json::Value| {
            let mut body = json!({
                "srpSalt": next.srp_salt,
                "srpVerifier": next.srp_verifier,
                "encryptedPrivateKey": next.encrypted_private_key,
                "encryptedVaultKeys": [{ "vaultId": fixture.vault_id, "encryptedVaultKey": own_vault_key(&fixture.vault_id, &fixture.user_id, 1), "vaultKeyVersion": 1 }],
                "kdfParams": current_kdf_params(),
            });
            body.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            body
        };
        let user = || async {
            sqlx::query_as::<_, (String, String, Option<String>, Option<String>)>(
                "SELECT email, srp_verifier, secret_key_hint, encrypted_master_key FROM \"user\" WHERE id = $1",
            )
            .bind(&fixture.user_id)
            .fetch_one(&app.pool)
            .await
            .unwrap()
        };
        let email_code = email_change_code(&app, &fixture.user_id, "proof-new@example.com").await;
        for (method, change, body) in [
            (
                Method::PUT,
                "recovery-key",
                json!({ "encryptedMasterKey": "sealed", "recoveryKeyHint": "R1-ABCDEF", "recoveryKeyProof": "ab".repeat(32) }),
            ),
            (Method::POST, "password-changes", credentials(json!({}))),
            (
                Method::POST,
                "email-changes",
                credentials(json!({ "newEmail": "proof-new@example.com", "code": email_code })),
            ),
            (
                Method::POST,
                "secret-key-rotations",
                credentials(json!({ "secretKeyHint": next.secret_key_hint })),
            ),
        ] {
            let path = format!("/api/v1/users/me/{change}");
            let session = app.issue_session(&fixture.user_id).await;
            let send = |proof: Option<serde_json::Value>| {
                let mut body = body.clone();
                if let Some(proof) = proof {
                    body["proof"] = proof;
                }
                let headers = authenticated_json_headers(&session.token);
                app.api_json(method.clone(), &path, Some(body), headers)
            };
            let before = user().await;

            let without = send(None).await;
            assert_eq!(without.status, StatusCode::UNPROCESSABLE_ENTITY, "{change}");
            let mut wrong = app.proof(&fixture.user_id).await;
            wrong["clientProof"] = json!(WRONG_PROOF);
            for refused in [wrong, app.proof("other").await] {
                let refused = send(Some(refused)).await;
                refused.assert_contract_status();
                assert_eq!(refused.status, StatusCode::UNAUTHORIZED, "{change}");
            }
            assert_eq!(user().await, before, "{change}");

            let proof = app.proof(&fixture.user_id).await;
            let accepted = send(Some(proof.clone())).await;
            assert_eq!(accepted.status, StatusCode::OK, "{change}: {}", accepted.body);
            let after = user().await;
            assert_ne!(after, before, "{change}");
            // A proof counts once, also while the password stays the same.
            assert_eq!(send(Some(proof)).await.status, StatusCode::UNAUTHORIZED, "{change}");
        }
    })
    .await;
}

#[tokio::test]
async fn a_change_that_cannot_be_logged_did_not_happen() {
    with_api_test_app("credential_change_unlogged", |app| async move {
        let fixture = build_seeded_auth_account_fixture(&app.pool, "unlogged").await;
        let next = build_auth_crypto_fixture("unlogged-next", "next-pass");
        let session = app.issue_session(&fixture.user_id).await;
        let other = app.issue_session(&fixture.user_id).await;
        let stored = || async {
            sqlx::query_as::<_, (String, Option<String>, i64)>(
                "SELECT srp_verifier, encrypted_master_key, (SELECT count(*) FROM session WHERE user_id = u.id) FROM \"user\" u WHERE id = $1",
            )
            .bind(&fixture.user_id)
            .fetch_one(&app.pool)
            .await
            .unwrap()
        };
        let before = stored().await;
        let credentials = json!({
            "srpSalt": next.srp_salt,
            "srpVerifier": next.srp_verifier,
            "encryptedPrivateKey": next.encrypted_private_key,
            "encryptedVaultKeys": [{ "vaultId": fixture.vault_id, "encryptedVaultKey": own_vault_key(&fixture.vault_id, &fixture.user_id, 1), "vaultKeyVersion": 1 }],
            "kdfParams": current_kdf_params(),
        });
        let recovery_key = json!({ "encryptedMasterKey": "sealed", "recoveryKeyHint": "R1-ABCDEF", "recoveryKeyProof": "ab".repeat(32) });
        let device = format!("sessions/{}", other.session_id);
        let changes = [
            (Method::DELETE, device.as_str(), None),
            (Method::PUT, "users/me/recovery-key", Some(recovery_key)),
            (Method::POST, "users/me/password-changes", Some(credentials)),
        ];
        for (accepted, status) in [
            (false, StatusCode::INTERNAL_SERVER_ERROR),
            (true, StatusCode::OK),
        ] {
            accept_log_entries(&app, "audit_log", accepted).await;
            for (method, path, body) in changes.clone() {
                let headers = authenticated_json_headers(&session.token);
                let path = format!("/api/v1/{path}");
                let answer = app.api_json_proved(method, &path, body, headers).await;
                assert_eq!(answer.status, status, "{path}: {}", answer.body);
                assert_eq!(stored().await == before, !accepted, "{path}");
            }
        }
    })
    .await;
}

#[tokio::test]
async fn a_session_alone_does_not_delete_the_account() {
    with_api_test_app("account_deletion_proof", |app| async move {
        let fixture = build_seeded_auth_account_fixture(&app.pool, "proof-delete").await;
        seed_user(&app.pool, "other", "Other", "other@example.com").await;
        let session = app.issue_session(&fixture.user_id).await;
        let delete = |request_id: &'static str, email: &str, proof: Option<serde_json::Value>| {
            let mut body = json!({ "confirmEmail": email });
            if let Some(proof) = proof {
                body["proof"] = proof;
            }
            let headers = account_deletion_headers(&session.token, request_id);
            app.api_json(Method::DELETE, "/api/v1/users/me", Some(body), headers)
        };
        const MISMATCH: &str = "018f05c4-7b6a-4a89-9237-2e612fa96e01";
        const DELETION: &str = "018f05c4-7b6a-4a89-9237-2e612fa96e02";

        for proof in [None, Some(app.proof("other").await)] {
            let refused = delete(DELETION, &fixture.email, proof).await;
            refused.assert_contract_status();
            assert_eq!(refused.status, StatusCode::UNAUTHORIZED, "{}", refused.body);
        }

        let proof = Some(app.proof(&fixture.user_id).await);
        let mismatch = delete(MISMATCH, "other@example.com", proof.clone()).await;
        assert_eq!(
            mismatch.status,
            StatusCode::BAD_REQUEST,
            "{}",
            mismatch.body
        );
        let used = delete(DELETION, &fixture.email, proof).await;
        assert_eq!(used.status, StatusCode::UNAUTHORIZED, "{}", used.body);
        // An answer that was given already does not ask for another proof.
        let repeated = delete(MISMATCH, "other@example.com", None).await;
        assert_eq!(repeated.status, StatusCode::BAD_REQUEST);
        assert_eq!(repeated.body, mismatch.body);
        assert_eq!(repeated.headers["idempotency-replayed"], "true");

        let proof = Some(app.proof(&fixture.user_id).await);
        for (proof, replayed) in [(proof, false), (None, true)] {
            let deleted = delete(DELETION, &fixture.email, proof).await;
            assert_eq!(deleted.status, StatusCode::OK, "{}", deleted.body);
            assert_eq!(
                deleted.headers.contains_key("idempotency-replayed"),
                replayed
            );
        }
        let left: i64 = query_scalar("SELECT COUNT(*) FROM \"user\" WHERE id = $1")
            .bind(&fixture.user_id)
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(left, 0);
    })
    .await;
}

#[tokio::test]
async fn auth_session_management_and_account_deletion_flow() {
    with_api_test_app(
        "auth_session_management_and_account_deletion_flow",
        |app| async move {
            let fixture = build_seeded_auth_account_fixture(&app.pool, "sessions").await;
            let current_session = app.issue_session(&fixture.user_id).await;
            let other_session = app.issue_session(&fixture.user_id).await;

            let devices = app
                .api_json(
                    Method::GET,
                    "/api/v1/sessions",
                    None,
                    authenticated_json_headers(&current_session.token),
                )
                .await;
            devices.assert_contract_status();
            assert_eq!(
                devices
                    .body
                    .get("items")
                    .and_then(|value| value.as_array())
                    .expect("devices should be an array")
                    .len(),
                2,
            );

            let invalid_rename = app
                .api_json(
                    Method::PATCH,
                    &format!("/api/v1/sessions/{}", other_session.session_id),
                    Some(json!({  "deviceName": "   " })),
                    authenticated_json_headers(&current_session.token),
                )
                .await;
            invalid_rename.assert_contract_status();
            assert_problem(
                &invalid_rename.body,
                "BAD_REQUEST",
                "Device name must be between 1 and 100 characters",
            );

            let rename = app
                .api_json(
                    Method::PATCH,
                    &format!("/api/v1/sessions/{}", other_session.session_id),
                    Some(json!({  "deviceName": "Work Laptop" })),
                    authenticated_json_headers(&current_session.token),
                )
                .await;
            rename.assert_contract_status();
            assert_eq!(rename.body["success"], json!(true));

            let current_revoke = app
                .api_json(
                    Method::DELETE,
                    &format!("/api/v1/sessions/{}", current_session.session_id),
                    None,
                    authenticated_json_headers(&current_session.token),
                )
                .await;
            current_revoke.assert_contract_status();
            assert_problem(
                &current_revoke.body,
                "BAD_REQUEST",
                "Cannot revoke current session. Use logout instead.",
            );

            let revoke = app
                .api_json(
                    Method::DELETE,
                    &format!("/api/v1/sessions/{}", other_session.session_id),
                    None,
                    authenticated_json_headers(&current_session.token),
                )
                .await;
            revoke.assert_contract_status();
            assert_eq!(revoke.body["success"], json!(true));
            assert!(app
                .state
                .sessions
                .verify_token(&other_session.token)
                .await
                .expect("session lookup should succeed")
                .is_none());

            let delete_session = app.issue_session(&fixture.user_id).await;
            let rotated_session = app.issue_session(&fixture.user_id).await;
            let wrong_confirm = app
                .api_json_proved(
                    Method::DELETE,
                    "/api/v1/users/me",
                    Some(json!({ "confirmEmail": "wrong@example.com" })),
                    {
                        let mut headers = authenticated_json_headers(&delete_session.token);
                        headers.insert(
                            "idempotency-key",
                            "018f05c4-7b6a-4a89-9237-2e612fa96c11".parse().unwrap(),
                        );
                        headers
                    },
                )
                .await;
            wrong_confirm.assert_contract_status();
            assert_eq!(wrong_confirm.status, StatusCode::BAD_REQUEST);
            assert_eq!(
                wrong_confirm.body["code"],
                json!("ACCOUNT_DELETION_CONFIRMATION_MISMATCH")
            );

            query("UPDATE \"user\" SET email = $1 WHERE id = $2")
                .bind("wrong@example.com")
                .bind(&fixture.user_id)
                .execute(&app.pool)
                .await
                .expect("email state change should succeed");
            let wrong_confirm_replay = app
                .api_json_proved(
                    Method::DELETE,
                    "/api/v1/users/me",
                    Some(json!({ "confirmEmail": "wrong@example.com" })),
                    {
                        let mut headers = authenticated_json_headers(&delete_session.token);
                        headers.insert(
                            "idempotency-key",
                            "018f05c4-7b6a-4a89-9237-2e612fa96c11".parse().unwrap(),
                        );
                        headers
                    },
                )
                .await;
            wrong_confirm_replay.assert_contract_status();
            assert_eq!(wrong_confirm_replay.status, StatusCode::BAD_REQUEST);
            assert_eq!(wrong_confirm_replay.body, wrong_confirm.body);
            assert_eq!(wrong_confirm_replay.headers["idempotency-replayed"], "true");
            query("UPDATE \"user\" SET email = $1 WHERE id = $2")
                .bind(&fixture.email)
                .bind(&fixture.user_id)
                .execute(&app.pool)
                .await
                .expect("email fixture restoration should succeed");

            let delete_account = app
                .api_json_proved(
                    Method::DELETE,
                    "/api/v1/users/me",
                    Some(json!({ "confirmEmail": fixture.email })),
                    {
                        let mut headers = authenticated_json_headers(&delete_session.token);
                        headers.insert(
                            "idempotency-key",
                            "018f05c4-7b6a-4a89-9237-2e612fa96c12".parse().unwrap(),
                        );
                        headers
                    },
                )
                .await;
            delete_account.assert_contract_status();
            assert_eq!(
                delete_account.body,
                json!({
                    "requestId": "018f05c4-7b6a-4a89-9237-2e612fa96c12",
                    "outcome": "deleted"
                })
            );

            let delete_replay = app
                .api_json_proved(
                    Method::DELETE,
                    "/api/v1/users/me",
                    Some(json!({ "confirmEmail": fixture.email })),
                    {
                        let mut headers = authenticated_json_headers(&delete_session.token);
                        headers.insert(
                            "idempotency-key",
                            "018f05c4-7b6a-4a89-9237-2e612fa96c12".parse().unwrap(),
                        );
                        headers
                    },
                )
                .await;
            delete_replay.assert_contract_status();
            assert_eq!(delete_replay.status, StatusCode::OK);
            assert_eq!(delete_replay.body, delete_account.body);
            assert_eq!(delete_replay.headers["idempotency-replayed"], "true");

            let rotated_proof = app
                .api_json_proved(
                    Method::DELETE,
                    "/api/v1/users/me",
                    Some(json!({ "confirmEmail": fixture.email })),
                    account_deletion_headers(
                        &rotated_session.token,
                        "018f05c4-7b6a-4a89-9237-2e612fa96c12",
                    ),
                )
                .await;
            rotated_proof.assert_contract_status();
            assert_eq!(rotated_proof.status, StatusCode::UNAUTHORIZED);
            assert_eq!(rotated_proof.body["code"], json!("UNAUTHORIZED"));

            let changed_fingerprint = app
                .api_json_proved(
                    Method::DELETE,
                    "/api/v1/users/me",
                    Some(json!({ "confirmEmail": "other@example.com" })),
                    {
                        let mut headers = authenticated_json_headers(&delete_session.token);
                        headers.insert(
                            "idempotency-key",
                            "018f05c4-7b6a-4a89-9237-2e612fa96c12".parse().unwrap(),
                        );
                        headers
                    },
                )
                .await;
            changed_fingerprint.assert_contract_status();
            assert_eq!(changed_fingerprint.status, StatusCode::UNAUTHORIZED);
            assert_eq!(changed_fingerprint.body["code"], json!("UNAUTHORIZED"));

            let different_id_after_deletion = app
                .api_json_proved(
                    Method::DELETE,
                    "/api/v1/users/me",
                    Some(json!({ "confirmEmail": fixture.email })),
                    {
                        let mut headers = authenticated_json_headers(&delete_session.token);
                        headers.insert(
                            "idempotency-key",
                            "018f05c4-7b6a-4a89-9237-2e612fa96c13".parse().unwrap(),
                        );
                        headers
                    },
                )
                .await;
            different_id_after_deletion.assert_contract_status();
            assert_eq!(different_id_after_deletion.status, StatusCode::UNAUTHORIZED);
            assert_eq!(
                different_id_after_deletion.body["code"],
                json!("UNAUTHORIZED")
            );

            let remaining_users =
                query_scalar::<_, i64>("SELECT COUNT(*)::bigint FROM \"user\" WHERE id = $1")
                    .bind(&fixture.user_id)
                    .fetch_one(&app.pool)
                    .await
                    .expect("remaining user count should load");
            assert_eq!(remaining_users, 0);
        },
    )
    .await;
}

async fn seed_account_deletion_attachment(
    pool: &PgPool,
    attachment: &str,
    item: &str,
    vault: &str,
    user: &str,
) {
    query("INSERT INTO item_attachment (id, item_id, vault_id, blob_vault_id, storage_key, encrypted_name, encrypted_content_type, encryption_iv, encrypted_content_type_iv, file_size, uploaded_by, encrypted_attachment_key, attachment_key_iv, attachment_key_algorithm) VALUES ($1, $2, $3, $3, 'fixture-storage', 'encrypted-name', 'encrypted-type', 'name-iv', 'type-iv', 3, $4, 'wrapped-key', 'key-iv', 'AES-GCM-AAD-V1')")
        .bind(attachment).bind(item).bind(vault).bind(user).execute(pool).await.unwrap();
}

#[tokio::test]
async fn account_deletion_removes_populated_personal_ownership_and_replays() {
    with_api_test_app("account_deletion_populated_personal", |app| async move {
        let user = "usr_delete_populated";
        let email = "delete-populated@example.com";
        seed_user(&app.pool, user, "Delete populated", email).await;
        seed_team(
            &app.pool,
            "team_delete_personal",
            "Personal",
            user,
            "personal",
        )
        .await;
        assign_user_to_team(&app.pool, user, "team_delete_personal", "owner").await;
        seed_vault(
            &app.pool,
            "vault_delete_personal",
            "Personal Vault",
            "personal",
            user,
            None,
        )
        .await;
        seed_vault_key(
            &app.pool,
            "vk_delete_personal",
            "vault_delete_personal",
            user,
            "encrypted-key",
            "owner",
        )
        .await;
        crate::test_support::seed_item(
            &app.pool,
            "item_delete_personal",
            "vault_delete_personal",
            "login",
            "encrypted-item",
            "item-iv",
            user,
        )
        .await;
        seed_account_deletion_attachment(
            &app.pool,
            "att_delete_personal",
            "item_delete_personal",
            "vault_delete_personal",
            user,
        )
        .await;
        seed_user(
            &app.pool,
            "usr_delete_unrelated",
            "Unrelated",
            "unrelated@example.com",
        )
        .await;
        seed_vault(
            &app.pool,
            "vault_delete_unrelated",
            "Unrelated Vault",
            "personal",
            "usr_delete_unrelated",
            None,
        )
        .await;
        seed_vault_key(
            &app.pool,
            "vk_delete_unrelated",
            "vault_delete_unrelated",
            "usr_delete_unrelated",
            "unrelated-key",
            "owner",
        )
        .await;
        crate::test_support::seed_item(
            &app.pool,
            "item_delete_unrelated",
            "vault_delete_unrelated",
            "login",
            "unrelated-ciphertext",
            "unrelated-iv",
            "usr_delete_unrelated",
        )
        .await;
        let unrelated_session = app.issue_session("usr_delete_unrelated").await;
        let session = app.issue_session(user).await;
        let request = "018f05c4-7b6a-4a89-9237-2e612fa96d01";
        let response = app
            .api_json_proved(
                Method::DELETE,
                "/api/v1/users/me",
                Some(json!({"confirmEmail":email})),
                account_deletion_headers(&session.token, request),
            )
            .await;
        assert_eq!(
            response.status,
            StatusCode::OK,
            "populated personal Account deletion failed: {}",
            response.body
        );
        assert_eq!(
            response.body,
            json!({"requestId":request,"outcome":"deleted"})
        );
        for (table, expected) in [
            ("user", 1),
            ("team", 0),
            ("vault", 1),
            ("vault_key", 1),
            ("item", 1),
            ("item_attachment", 0),
            ("session", 1),
        ] {
            let count = query_scalar::<_, i64>(AssertSqlSafe(format!(
                "SELECT COUNT(*)::bigint FROM \"{table}\""
            )))
            .fetch_one(&app.pool)
            .await
            .unwrap();
            assert_eq!(
                count, expected,
                "unexpected Account ownership count in {table}"
            );
        }
        let files: Vec<String> = query_scalar("SELECT object_key FROM stored_object_cleanup")
            .fetch_all(&app.pool)
            .await
            .unwrap();
        assert_eq!(
            files.len(),
            1,
            "the Attachment's file is still to be deleted"
        );
        let unrelated = app
            .api_json(
                Method::GET,
                "/api/v1/users/me",
                None,
                authenticated_json_headers(&unrelated_session.token),
            )
            .await;
        assert_eq!(unrelated.status, StatusCode::OK);
        assert_eq!(
            query_scalar::<_, String>(
                "SELECT encrypted_data FROM item WHERE id = 'item_delete_unrelated'"
            )
            .fetch_one(&app.pool)
            .await
            .unwrap(),
            "unrelated-ciphertext"
        );
        let replay = app
            .api_json_proved(
                Method::DELETE,
                "/api/v1/users/me",
                Some(json!({"confirmEmail":email})),
                account_deletion_headers(&session.token, request),
            )
            .await;
        assert_eq!(replay.status, StatusCode::OK);
        assert_eq!(replay.body, response.body);
        assert_eq!(replay.headers["idempotency-replayed"], "true");
    })
    .await;
}

async fn delete_account(app: &ApiTestApp, user_id: &str, request_id: &'static str) -> StatusCode {
    let session = app.issue_session(user_id).await;
    let response = app
        .api_json_proved(
            Method::DELETE,
            "/api/v1/users/me",
            Some(json!({ "confirmEmail": format!("{user_id}@example.com") })),
            account_deletion_headers(&session.token, request_id),
        )
        .await;
    response.assert_contract_status();
    response.status
}

/// Bob created the shared Vault, Alice owns the Team and Carol is a member of both.
async fn seed_shared_vault_created_by_bob(pool: &PgPool) {
    for user in ["alice", "bob", "carol"] {
        seed_user(pool, user, user, &format!("{user}@example.com")).await;
    }
    seed_team(pool, "team", "Team", "alice", "organization").await;
    assign_user_to_team(pool, "alice", "team", "owner").await;
    assign_user_to_team(pool, "bob", "team", "member").await;
    assign_user_to_team(pool, "carol", "team", "member").await;
    seed_vault(pool, "shared", "Shared", "team", "bob", Some("team")).await;
    seed_vault(pool, "private", "Private", "personal", "bob", None).await;
    for (vault, user, role) in [
        ("shared", "bob", "owner"),
        ("shared", "carol", "read-only"),
        ("shared", "alice", "admin"),
        ("private", "bob", "owner"),
    ] {
        seed_vault_key(
            pool,
            &format!("{vault}-{user}"),
            vault,
            user,
            "wrapped",
            role,
        )
        .await;
    }
    for (item, vault, author) in [
        ("item-bob", "shared", "bob"),
        ("item-carol", "shared", "carol"),
        ("item-private", "private", "bob"),
    ] {
        crate::test_support::seed_item(pool, item, vault, "login", "ciphertext", "iv", author)
            .await;
    }
}

async fn item_ids(pool: &PgPool) -> Vec<String> {
    query_scalar("SELECT id FROM item ORDER BY id")
        .fetch_all(pool)
        .await
        .unwrap()
}

/// A Member need not leave the Team first. The others keep the shared Vault, which needs a new key.
#[tokio::test]
async fn deleting_a_members_account_hands_the_shared_vault_over() {
    with_api_test_app("account_deletion_team_member", |app| async move {
        seed_shared_vault_created_by_bob(&app.pool).await;

        let status = delete_account(&app, "bob", "018f05c4-7b6a-4a89-9237-2e612fa96d11").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(item_ids(&app.pool).await, ["item-bob", "item-carol"]);
        let vaults: Vec<(String, bool, String)> = sqlx::query_as("SELECT v.id, v.key_rotation_due, string_agg(vk.user_id || ':' || vk.role, ' ' ORDER BY vk.user_id) FROM vault v JOIN vault_key vk ON vk.vault_id = v.id GROUP BY v.id")
            .fetch_all(&app.pool)
            .await
            .unwrap();
        assert_eq!(
            vaults,
            [("shared".to_owned(), true, "alice:owner carol:read-only".to_owned())]
        );
        let told: i64 = query_scalar("SELECT COUNT(*) FROM sync_event WHERE vault_id = 'shared' AND event_type = 'vault_member_removed'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(told, 1);
    })
    .await;
}

/// The Team would disappear with its owner, and others or shared Vaults still need it.
#[tokio::test]
async fn a_team_owner_cannot_delete_the_account_while_the_team_is_in_use() {
    with_api_test_app("account_deletion_team_owner", |app| async move {
        seed_shared_vault_created_by_bob(&app.pool).await;

        let with_members =
            delete_account(&app, "alice", "018f05c4-7b6a-4a89-9237-2e612fa96d14").await;
        query("DELETE FROM \"user\" WHERE id IN ('bob', 'carol')")
            .execute(&app.pool)
            .await
            .unwrap();
        let with_vault =
            delete_account(&app, "alice", "018f05c4-7b6a-4a89-9237-2e612fa96d15").await;
        query("DELETE FROM vault WHERE id = 'shared'")
            .execute(&app.pool)
            .await
            .unwrap();
        let alone = delete_account(&app, "alice", "018f05c4-7b6a-4a89-9237-2e612fa96d16").await;

        assert_eq!(with_members, StatusCode::CONFLICT);
        assert_eq!(with_vault, StatusCode::CONFLICT);
        assert_eq!(alone, StatusCode::OK);
    })
    .await;
}

/// Somebody joins the Team or shares a Vault while the deletion waits for its turn.
#[tokio::test]
async fn an_account_deletion_decides_at_its_turn() {
    with_api_test_app("account_deletion_order", |app| async move {
        for user in ["alice", "bob"] {
            seed_user(&app.pool, user, user, &format!("{user}@example.com")).await;
        }
        seed_team(&app.pool, "team", "Team", "alice", "organization").await;
        assign_user_to_team(&app.pool, "alice", "team", "owner").await;

        let status = crate::test_support::overtaken_by(
            &app.pool,
            "UPDATE \"user\" SET team_id = 'team' WHERE id = 'bob'",
            delete_account(&app, "alice", "018f05c4-7b6a-4a89-9237-2e612fa96d17"),
        )
        .await;

        assert_eq!(status, StatusCode::CONFLICT);
    })
    .await;
}

/// Without a Session nobody may hold up the writes of everybody else.
#[tokio::test]
async fn an_account_deletion_without_a_session_does_not_wait_for_its_turn() {
    with_api_test_app("account_deletion_unauthenticated", |app| async move {
        let ahead = crate::db::events::begin_sync_event_transaction(&app.pool)
            .await
            .unwrap();
        let request = app.api_json(
            Method::DELETE,
            "/api/v1/users/me",
            Some(json!({ "confirmEmail": "nobody@example.com" })),
            account_deletion_headers("unknown", "018f05c4-7b6a-4a89-9237-2e612fa96d18"),
        );

        let answer = tokio::time::timeout(std::time::Duration::from_secs(5), request)
            .await
            .expect("the refusal should not wait");

        assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
        drop(ahead);
    })
    .await;
}

/// The ID still names the author of what the deleted User left in shared Vaults.
#[tokio::test]
async fn nobody_can_sign_up_with_the_id_of_a_deleted_user() {
    with_api_test_app("signup_deleted_user_id", |app| async move {
        seed_user(
            &app.pool,
            "former_user_id_1",
            "Former",
            "former_user_id_1@example.com",
        )
        .await;
        delete_account(
            &app,
            "former_user_id_1",
            "018f05c4-7b6a-4a89-9237-2e612fa96d19",
        )
        .await;
        // Nobody is left, so the first signup comes before the invited one.
        for invited in [false, true] {
            let crypto = build_auth_crypto_fixture("former-id", "former-id-pass");
            let mut body = signup_params(&crypto, "first@example.com");
            if invited {
                let fixture = build_auth_invitation_fixture(&app.pool, "former").await;
                body["email"] = json!(fixture.invited_email);
                body["invitationToken"] = json!(fixture.invitation_token);
            }
            body["userId"] = json!("former_user_id_1");

            let refused = post_signup(&app, body.clone()).await;

            assert_problem(&refused.body, "BAD_REQUEST", "Unable to create account");
            body["userId"] = json!(format!("fresh_user_id_{invited}"));
            let accepted = post_signup(&app, body).await;
            assert_eq!(accepted.status, StatusCode::CREATED, "{}", accepted.body);
        }
    })
    .await;
}

#[tokio::test]
async fn a_shared_vault_survives_its_creators_account() {
    with_api_test_app("account_deletion_departed_creator", |app| async move {
        seed_shared_vault_created_by_bob(&app.pool).await;
        // Bob has left the Team: his wrapper is gone and he has a Team of his own.
        query("DELETE FROM vault_key WHERE vault_id = 'shared' AND user_id = 'bob'")
            .execute(&app.pool)
            .await
            .unwrap();
        seed_team(
            &app.pool, "bobs-team", "Bob", "bob", "personal",
        )
        .await;
        assign_user_to_team(&app.pool, "bob", "bobs-team", "owner").await;
        query("INSERT INTO sync_event (id, event_type, entity_id, entity_type, vault_id, user_id) VALUES ('event', 'item_updated', 'item-bob', 'item', 'shared', 'bob')")
            .execute(&app.pool)
            .await
            .unwrap();

        let status = delete_account(&app, "bob", "018f05c4-7b6a-4a89-9237-2e612fa96d12").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(item_ids(&app.pool).await, ["item-bob", "item-carol"]);
        let author: String =
            query_scalar("SELECT encrypted_by_user_id FROM item WHERE id = 'item-bob'")
                .fetch_one(&app.pool)
                .await
                .unwrap();
        assert_eq!(author, "bob", "the encryption context keeps its author");
        let events: i64 = query_scalar("SELECT COUNT(*) FROM sync_event WHERE user_id = 'bob'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(events, 1, "the others still have to receive his last change");
        let carol = app.issue_session("carol").await;
        let page = app
            .api_json(
                Method::GET,
                "/api/v1/sync/bootstrap?phase=items",
                None,
                authenticated_json_headers(&carol.token),
            )
            .await;
        assert_eq!(page.body["items"].as_array().unwrap().len(), 2);
    })
    .await;
}

/// The creator is history. A Vault that became someone else's private one is theirs.
#[tokio::test]
async fn deleting_an_account_keeps_a_private_vault_that_now_belongs_to_someone_else() {
    with_api_test_app("account_deletion_converted_vault", |app| async move {
        for user in ["alice", "bob"] {
            seed_user(&app.pool, user, user, &format!("{user}@example.com")).await;
        }
        seed_vault(&app.pool, "converted", "Vault", "personal", "bob", None).await;
        seed_vault_key(&app.pool, "key", "converted", "alice", "wrapped", "owner").await;

        let status = delete_account(&app, "bob", "018f05c4-7b6a-4a89-9237-2e612fa96d13").await;

        assert_eq!(status, StatusCode::OK);
        let vaults: i64 = query_scalar("SELECT COUNT(*) FROM vault")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(vaults, 1);
    })
    .await;
}

#[tokio::test]
async fn whoever_manages_the_server_stays_as_long_as_others_have_an_account() {
    with_api_test_app("account_deletion_last_manager", |app| async move {
        for user in ["owner", "former"] {
            let id = format!("usr_{user}");
            seed_user(&app.pool, &id, user, &format!("{user}@example.com")).await;
        }
        seed_team(&app.pool, "team", "Team", "usr_owner", "organization").await;
        assign_user_to_team(&app.pool, "usr_owner", "team", "owner").await;
        let delete = async |user: &str| {
            let session = app.issue_session(&format!("usr_{user}")).await;
            let body = Some(json!({ "confirmEmail": format!("{user}@example.com") }));
            let headers =
                account_deletion_headers(&session.token, &uuid::Uuid::new_v4().to_string());
            let answer = app
                .api_json_proved(Method::DELETE, "/api/v1/users/me", body, headers)
                .await;
            (answer.status, answer.body["code"].clone())
        };
        let blocked = (StatusCode::CONFLICT, json!("ACCOUNT_DELETION_BLOCKED"));
        assert_eq!(delete("owner").await, blocked);
        assert_eq!(delete("former").await.0, StatusCode::OK);
        assert_eq!(delete("owner").await.0, StatusCode::OK);
    })
    .await;
}

#[tokio::test]
async fn account_deletion_block_is_retained_across_team_state_changes() {
    with_api_test_app("account_deletion_retained_team_block", |app| async move {
        seed_user(
            &app.pool,
            "usr_delete_owner",
            "Delete Owner",
            "owner@example.com",
        )
        .await;
        seed_user(
            &app.pool,
            "usr_delete_member",
            "Delete Member",
            "member@example.com",
        )
        .await;
        seed_team(
            &app.pool,
            "team_delete_block",
            "Blocked Team",
            "usr_delete_owner",
            "organization",
        )
        .await;
        assign_user_to_team(&app.pool, "usr_delete_owner", "team_delete_block", "owner").await;
        assign_user_to_team(
            &app.pool,
            "usr_delete_member",
            "team_delete_block",
            "member",
        )
        .await;
        let owner_session = app.issue_session("usr_delete_owner").await;
        let member_session = app.issue_session("usr_delete_member").await;
        let request_id = "018f05c4-7b6a-4a89-9237-2e612fa96c31";
        let body = Some(json!({ "confirmEmail": "owner@example.com" }));

        let blocked = app
            .api_json_proved(
                Method::DELETE,
                "/api/v1/users/me",
                body.clone(),
                account_deletion_headers(&owner_session.token, request_id),
            )
            .await;
        blocked.assert_contract_status();
        assert_eq!(blocked.status, StatusCode::CONFLICT);
        assert_eq!(blocked.body["code"], json!("ACCOUNT_DELETION_BLOCKED"));

        let foreign_proof = app
            .api_json_proved(
                Method::DELETE,
                "/api/v1/users/me",
                body.clone(),
                account_deletion_headers(&member_session.token, request_id),
            )
            .await;
        foreign_proof.assert_contract_status();
        assert_eq!(foreign_proof.status, StatusCode::UNAUTHORIZED);
        assert_eq!(foreign_proof.body["code"], json!("UNAUTHORIZED"));

        query("UPDATE team SET owner_id = $1 WHERE id = $2")
            .bind("usr_delete_member")
            .bind("team_delete_block")
            .execute(&app.pool)
            .await
            .expect("team ownership transfer should succeed");
        let replay = app
            .api_json_proved(
                Method::DELETE,
                "/api/v1/users/me",
                body.clone(),
                account_deletion_headers(&owner_session.token, request_id),
            )
            .await;
        replay.assert_contract_status();
        assert_eq!(replay.status, StatusCode::CONFLICT);
        assert_eq!(replay.body, blocked.body);
        assert_eq!(replay.headers["idempotency-replayed"], "true");

        query("UPDATE \"user\" SET team_id = NULL WHERE id = 'usr_delete_owner'")
            .execute(&app.pool)
            .await
            .expect("the former owner should leave the Team");
        let corrected = app
            .api_json_proved(
                Method::DELETE,
                "/api/v1/users/me",
                body,
                account_deletion_headers(
                    &owner_session.token,
                    "018f05c4-7b6a-4a89-9237-2e612fa96c32",
                ),
            )
            .await;
        corrected.assert_contract_status();
        assert_eq!(corrected.status, StatusCode::OK);
        assert_eq!(corrected.body["outcome"], json!("deleted"));
    })
    .await;
}

#[tokio::test]
async fn account_deletion_outcome_and_cascade_roll_back_together() {
    with_api_test_app("account_deletion_atomic_rollback", |app| async move {
        seed_user(
            &app.pool,
            "usr_delete_rollback",
            "Delete Rollback",
            "rollback@example.com",
        )
        .await;
        seed_vault(&app.pool, "vault_delete_rollback", "Rollback Vault", "personal", "usr_delete_rollback", None).await;
        crate::test_support::seed_item(&app.pool, "item_delete_rollback", "vault_delete_rollback", "login", "rollback-ciphertext", "rollback-iv", "usr_delete_rollback").await;
        seed_account_deletion_attachment(&app.pool, "att_delete_rollback", "item_delete_rollback", "vault_delete_rollback", "usr_delete_rollback").await;
        let session = app.issue_session("usr_delete_rollback").await;
        query(
            r#"CREATE FUNCTION reject_ticket48_user_delete() RETURNS trigger
               LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'forced deletion rollback'; END $$"#,
        )
        .execute(&app.pool)
        .await
        .expect("failure function should install");
        query(
            r#"CREATE TRIGGER reject_ticket48_user_delete
               BEFORE DELETE ON "user" FOR EACH ROW
               WHEN (OLD.id = 'usr_delete_rollback')
               EXECUTE FUNCTION reject_ticket48_user_delete()"#,
        )
        .execute(&app.pool)
        .await
        .expect("failure trigger should install");

        let request_id = "018f05c4-7b6a-4a89-9237-2e612fa96c41";
        let response = app
            .api_json_proved(
                Method::DELETE,
                "/api/v1/users/me",
                Some(json!({ "confirmEmail": "rollback@example.com" })),
                account_deletion_headers(&session.token, request_id),
            )
            .await;
        response.assert_contract_status();
        assert_eq!(response.status, StatusCode::INTERNAL_SERVER_ERROR);

        let retained = query_scalar::<_, i64>(
            "SELECT COUNT(*)::bigint FROM account_deletion_outcome WHERE request_id = $1::uuid",
        )
        .bind(request_id)
        .fetch_one(&app.pool)
        .await
        .expect("outcome count should load");
        let users = query_scalar::<_, i64>(
            "SELECT COUNT(*)::bigint FROM \"user\" WHERE id = 'usr_delete_rollback'",
        )
        .fetch_one(&app.pool)
        .await
        .expect("user count should load");
        let audits = query_scalar::<_, i64>(
            "SELECT COUNT(*)::bigint FROM audit_log WHERE user_id = 'usr_delete_rollback' AND action = 'account_deleted'",
        )
        .fetch_one(&app.pool)
        .await
        .expect("audit count should load");
        assert_eq!((retained, users, audits), (0, 1, 0));
        let owned_vaults = query_scalar::<_, i64>("SELECT COUNT(*)::bigint FROM vault WHERE id = 'vault_delete_rollback'").fetch_one(&app.pool).await.unwrap();
        let owned_item = query_scalar::<_, String>("SELECT encrypted_data FROM item WHERE id = 'item_delete_rollback'").fetch_one(&app.pool).await.unwrap();
        assert_eq!(owned_vaults, 1);
        assert_eq!(owned_item, "rollback-ciphertext");
        let owned_attachments = query_scalar::<_, i64>("SELECT COUNT(*)::bigint FROM item_attachment WHERE id = 'att_delete_rollback'").fetch_one(&app.pool).await.unwrap();
        assert_eq!(owned_attachments, 1);
    })
    .await;
}

#[tokio::test]
async fn concurrent_exact_account_deletion_rereads_retained_outcome_after_lock() {
    with_api_test_app("account_deletion_concurrent_exact", |app| async move {
        seed_user(
            &app.pool,
            "usr_delete_concurrent",
            "Delete Concurrent",
            "concurrent@example.com",
        )
        .await;
        let session = app.issue_session("usr_delete_concurrent").await;
        let request_id = "018f05c4-7b6a-4a89-9237-2e612fa96c51";
        let control = pause_account_deletion(AccountDeletionPoint::BeforeCommit, request_id);

        // The network delivers one request twice.
        let first_body = json!({ "confirmEmail": "concurrent@example.com", "proof": app.proof("usr_delete_concurrent").await });
        let second_body = first_body.clone();
        let first_app = app.clone();
        let first_token = session.token.clone();
        let first = tokio::spawn(async move {
            first_app
                .api_json(
                    Method::DELETE,
                    "/api/v1/users/me",
                    Some(first_body),
                    account_deletion_headers(&first_token, request_id),
                )
                .await
        });
        control.wait_until_entered().await;

        let second_app = app.clone();
        let second_token = session.token.clone();
        let mut second = tokio::spawn(async move {
            second_app
                .api_json(
                    Method::DELETE,
                    "/api/v1/users/me",
                    Some(second_body),
                    account_deletion_headers(&second_token, request_id),
                )
                .await
        });
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(50), &mut second)
                .await
                .is_err(),
            "the duplicate must wait for the request-id transaction lock"
        );

        control.release();
        let first = first.await.expect("first request should join");
        let second = second.await.expect("second request should join");
        first.assert_contract_status();
        second.assert_contract_status();
        assert_eq!(first.status, StatusCode::OK);
        assert_eq!(second.status, StatusCode::OK);
        assert_eq!(first.body, second.body);
        assert!(first.headers.get("idempotency-replayed").is_none());
        assert_eq!(second.headers["idempotency-replayed"], "true");
    })
    .await;
}

#[tokio::test]
async fn concurrent_conflicting_body_rereads_retained_outcome_after_request_lock() {
    with_api_test_app(
        "account_deletion_concurrent_conflicting_body",
        |app| async move {
            seed_user(
                &app.pool,
                "usr_delete_conflicting",
                "Delete Conflicting",
                "conflicting@example.com",
            )
            .await;
            let session = app.issue_session("usr_delete_conflicting").await;
            let request_id = "018f05c4-7b6a-4a89-9237-2e612fa96c52";
            let control = pause_account_deletion(AccountDeletionPoint::BeforeCommit, request_id);

            // Both proofs are ready before the first request is.
            let first_body = json!({ "confirmEmail": "conflicting@example.com", "proof": app.proof("usr_delete_conflicting").await });
            let second_body = json!({ "confirmEmail": "changed@example.com", "proof": app.proof("usr_delete_conflicting").await });
            let first_app = app.clone();
            let first_token = session.token.clone();
            let first = tokio::spawn(async move {
                first_app
                    .api_json(
                        Method::DELETE,
                        "/api/v1/users/me",
                        Some(first_body),
                        account_deletion_headers(&first_token, request_id),
                    )
                    .await
            });
            control.wait_until_entered().await;

            let second_app = app.clone();
            let second_token = session.token.clone();
            let mut second = tokio::spawn(async move {
                second_app
                    .api_json(
                        Method::DELETE,
                        "/api/v1/users/me",
                        Some(second_body),
                        account_deletion_headers(&second_token, request_id),
                    )
                    .await
            });
            assert!(
                tokio::time::timeout(std::time::Duration::from_millis(50), &mut second)
                    .await
                    .is_err(),
                "conflicting bytes must wait for the request-id transaction lock"
            );

            control.release();
            let first = first.await.expect("first request should join");
            let second = second.await.expect("second request should join");
            assert_eq!(first.status, StatusCode::OK);
            assert_eq!(second.status, StatusCode::UNAUTHORIZED);
            assert_eq!(second.body["code"], json!("UNAUTHORIZED"));
        },
    )
    .await;
}

#[tokio::test]
async fn concurrent_different_uuid_waits_for_its_turn_and_retains_no_loser() {
    with_api_test_app(
        "account_deletion_concurrent_different_uuid",
        |app| async move {
            seed_user(
                &app.pool,
                "usr_delete_different_uuid",
                "Delete Different UUID",
                "different-uuid@example.com",
            )
            .await;
            let session = app.issue_session("usr_delete_different_uuid").await;
            let winner_id = "018f05c4-7b6a-4a89-9237-2e612fa96c53";
            let loser_id = "018f05c4-7b6a-4a89-9237-2e612fa96c54";
            let control = pause_account_deletion(AccountDeletionPoint::BeforeCommit, winner_id);

            // Both proofs are ready before the first request is.
            let first_body = json!({ "confirmEmail": "different-uuid@example.com", "proof": app.proof("usr_delete_different_uuid").await });
            let second_body = json!({ "confirmEmail": "different-uuid@example.com", "proof": app.proof("usr_delete_different_uuid").await });
            let first_app = app.clone();
            let first_token = session.token.clone();
            let first = tokio::spawn(async move {
                first_app
                    .api_json(
                        Method::DELETE,
                        "/api/v1/users/me",
                        Some(first_body),
                        account_deletion_headers(&first_token, winner_id),
                    )
                    .await
            });
            control.wait_until_entered().await;

            let second_app = app.clone();
            let second_token = session.token.clone();
            let mut second = tokio::spawn(async move {
                second_app
                    .api_json(
                        Method::DELETE,
                        "/api/v1/users/me",
                        Some(second_body),
                        account_deletion_headers(&second_token, loser_id),
                    )
                    .await
            });
            assert!(
                tokio::time::timeout(std::time::Duration::from_millis(50), &mut second)
                    .await
                    .is_err(),
                "a different UUID must wait for its turn in the Sync order"
            );

            control.release();
            let first = first.await.expect("first request should join");
            let second = second.await.expect("second request should join");
            assert_eq!(first.status, StatusCode::OK);
            assert_eq!(second.status, StatusCode::UNAUTHORIZED);
            let retained_loser = query_scalar::<_, i64>(
                "SELECT COUNT(*)::bigint FROM account_deletion_outcome WHERE request_id = $1::uuid",
            )
            .bind(loser_id)
            .fetch_one(&app.pool)
            .await
            .expect("loser outcome count should load");
            assert_eq!(retained_loser, 0);
        },
    )
    .await;
}

#[tokio::test]
async fn account_deletion_snapshot_excludes_a_concurrent_team_join() {
    with_api_test_app("account_deletion_team_join_snapshot", |app| async move {
        seed_user(
            &app.pool,
            "usr_delete_snapshot_owner",
            "Snapshot Owner",
            "snapshot-owner@example.com",
        )
        .await;
        seed_team(
            &app.pool,
            "team_delete_snapshot",
            "Snapshot Team",
            "usr_delete_snapshot_owner",
            "organization",
        )
        .await;
        assign_user_to_team(
            &app.pool,
            "usr_delete_snapshot_owner",
            "team_delete_snapshot",
            "owner",
        )
        .await;
        let invitation_token = "0123456789abcdefghijklmnopqrstuv";
        seed_team_invitation(
            &app.pool,
            "invite_delete_snapshot",
            "team_delete_snapshot",
            "snapshot-joiner@example.com",
            "member",
            "usr_delete_snapshot_owner",
            invitation_token,
        )
        .await;
        let owner_session = app.issue_session("usr_delete_snapshot_owner").await;
        let request_id = "018f05c4-7b6a-4a89-9237-2e612fa96c61";
        let control = pause_account_deletion(AccountDeletionPoint::Decided, request_id);

        let deletion_app = app.clone();
        let deletion_token = owner_session.token.clone();
        let deletion = tokio::spawn(async move {
            deletion_app
                .api_json_proved(
                    Method::DELETE,
                    "/api/v1/users/me",
                    Some(json!({ "confirmEmail": "snapshot-owner@example.com" })),
                    account_deletion_headers(&deletion_token, request_id),
                )
                .await
        });
        control.wait_until_entered().await;

        let crypto = build_auth_crypto_fixture("snapshot-joiner", "joiner-password");
        let mut signup = signup_params(&crypto, "snapshot-joiner@example.com");
        signup["invitationToken"] = json!(invitation_token);
        let join_app = app.clone();
        let mut join = tokio::spawn(async move { post_signup(&join_app, signup).await });
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(50), &mut join)
                .await
                .is_err(),
            "Team membership authority must wait for the deletion snapshot"
        );

        control.release();
        let deletion = deletion.await.expect("deletion request should join");
        let join = join.await.expect("join request should join");
        deletion.assert_contract_status();
        join.assert_contract_status();
        assert_eq!(deletion.status, StatusCode::OK);
        assert!(!join.status.is_success());
        assert_eq!(registered_users(&app.pool).await, 0);
    })
    .await;
}

#[tokio::test]
async fn account_deletion_snapshot_serializes_a_concurrent_team_vault_delete() {
    with_api_test_app("account_deletion_team_vault_snapshot", |app| async move {
        seed_user(
            &app.pool,
            "usr_delete_vault_owner",
            "Delete Vault Owner",
            "vault-owner@example.com",
        )
        .await;
        seed_user(
            &app.pool,
            "usr_delete_vault_actor",
            "Delete Vault Actor",
            "vault-actor@example.com",
        )
        .await;
        seed_team(
            &app.pool,
            "team_delete_vault_snapshot",
            "Vault Snapshot Team",
            "usr_delete_vault_owner",
            "organization",
        )
        .await;
        assign_user_to_team(
            &app.pool,
            "usr_delete_vault_owner",
            "team_delete_vault_snapshot",
            "owner",
        )
        .await;
        seed_vault(
            &app.pool,
            "vault_delete_snapshot",
            "Snapshot Vault",
            "team",
            "usr_delete_vault_actor",
            Some("team_delete_vault_snapshot"),
        )
        .await;
        seed_vault_key(
            &app.pool,
            "vault_key_delete_snapshot",
            "vault_delete_snapshot",
            "usr_delete_vault_actor",
            "encrypted-vault-key",
            "owner",
        )
        .await;
        let owner_session = app.issue_session("usr_delete_vault_owner").await;
        let vault_actor_session = app.issue_session("usr_delete_vault_actor").await;
        let request_id = "018f05c4-7b6a-4a89-9237-2e612fa96c66";
        let control = pause_account_deletion(AccountDeletionPoint::Decided, request_id);

        let deletion_app = app.clone();
        let deletion_token = owner_session.token.clone();
        let deletion = tokio::spawn(async move {
            deletion_app
                .api_json_proved(
                    Method::DELETE,
                    "/api/v1/users/me",
                    Some(json!({ "confirmEmail": "vault-owner@example.com" })),
                    account_deletion_headers(&deletion_token, request_id),
                )
                .await
        });
        control.wait_until_entered().await;

        let vault_app = app.clone();
        let vault_token = vault_actor_session.token.clone();
        let mut vault_delete = tokio::spawn(async move {
            vault_app
                .api_json(
                    Method::POST,
                    "/api/v1/vaults/vault_delete_snapshot/deletions",
                    Some(json!({ "items": 0, "trashed": 0 })),
                    account_deletion_headers(&vault_token, "delete-the-vault"),
                )
                .await
        });
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(50), &mut vault_delete)
                .await
                .is_err(),
            "Team Vault mutation must wait for the deletion snapshot"
        );

        control.release();
        let deletion = deletion.await.expect("deletion request should join");
        let vault_delete = vault_delete.await.expect("Vault deletion should join");
        assert_eq!(deletion.status, StatusCode::CONFLICT);
        assert_eq!(deletion.body["code"], json!("ACCOUNT_DELETION_BLOCKED"));
        assert_eq!(vault_delete.body["result"]["status"], "applied");
        let remaining_vaults = query_scalar::<_, i64>(
            "SELECT COUNT(*)::bigint FROM vault WHERE id = 'vault_delete_snapshot'",
        )
        .fetch_one(&app.pool)
        .await
        .expect("Vault count should load");
        assert_eq!(remaining_vaults, 0);
    })
    .await;
}

#[tokio::test]
async fn a_reused_account_deletion_id_is_refused_for_another_session_or_body() {
    with_api_test_app("account_deletion_retained_mismatch", |app| async move {
        seed_user(
            &app.pool,
            "usr_delete_reuse",
            "Delete Reuse",
            "reuse@example.com",
        )
        .await;
        let original = app.issue_session("usr_delete_reuse").await;
        let foreign = app.issue_session("usr_delete_reuse").await;
        let request_id = "018f05c4-7b6a-4a89-9237-2e612fa96c65";

        let retained = app
            .api_json_proved(
                Method::DELETE,
                "/api/v1/users/me",
                Some(json!({ "confirmEmail": "wrong@example.com" })),
                account_deletion_headers(&original.token, request_id),
            )
            .await;
        assert_eq!(retained.status, StatusCode::BAD_REQUEST);

        let foreign_proof = app
            .api_json_proved(
                Method::DELETE,
                "/api/v1/users/me",
                Some(json!({ "confirmEmail": "wrong@example.com" })),
                account_deletion_headers(&foreign.token, request_id),
            )
            .await;
        assert_eq!(foreign_proof.status, StatusCode::UNAUTHORIZED);
        assert_eq!(foreign_proof.body["code"], json!("UNAUTHORIZED"));

        let changed_body = app
            .api_json_proved(
                Method::DELETE,
                "/api/v1/users/me",
                Some(json!({ "confirmEmail": "another@example.com" })),
                account_deletion_headers(&original.token, request_id),
            )
            .await;
        assert_eq!(changed_body.status, StatusCode::UNAUTHORIZED);
        assert_eq!(changed_body.body["code"], json!("UNAUTHORIZED"));
    })
    .await;
}

#[tokio::test]
async fn a_competing_deleted_proof_fails_the_deletion_closed() {
    with_api_test_app("account_deletion_proof_collision_observability", |app| async move {
        seed_user(
            &app.pool,
            "usr_delete_proof_collision",
            "Delete Proof Collision",
            "proof-collision@example.com",
        )
        .await;
        let session = app.issue_session("usr_delete_proof_collision").await;
        let request_id = "018f05c4-7b6a-4a89-9237-2e612fa96c63";
        let control = pause_account_deletion(AccountDeletionPoint::Decided, request_id);

        let request_app = app.clone();
        let token = session.token.clone();
        let request = tokio::spawn(async move {
            request_app
                .api_json_proved(
                    Method::DELETE,
                    "/api/v1/users/me",
                    Some(json!({ "confirmEmail": "proof-collision@example.com" })),
                    account_deletion_headers(&token, request_id),
                )
                .await
        });
        control.wait_until_entered().await;

        query(
            "INSERT INTO account_deletion_outcome (request_id, credential_proof, request_fingerprint, outcome) VALUES ($1::uuid, $2, $3, 'deleted')",
        )
        .bind("018f05c4-7b6a-4a89-9237-2e612fa96c64")
        .bind(account_deletion_credential_proof_for_test(&session.token).to_vec())
        .bind(vec![8_u8; 32])
        .execute(&app.pool)
        .await
        .expect("raw competing deleted proof should commit");
        control.release();

        let response = request.await.expect("request should join");
        assert_eq!(response.status, StatusCode::INTERNAL_SERVER_ERROR);
    })
    .await;
}

#[test]
fn header_helpers_trim_values_and_extract_bearer_tokens() {
    let request = Request::builder()
        .header(AUTHORIZATION, "  bearer session-token  ")
        .header("bittery-client-id", "  browser-1  ")
        .body(Body::empty())
        .expect("request should build");

    assert_eq!(
        header_value(&request, "bittery-client-id").as_deref(),
        Some("browser-1")
    );
    assert_eq!(
        parse_bearer_token(&request).as_deref(),
        Some("session-token"),
    );

    let non_bearer = Request::builder()
        .header(AUTHORIZATION, "Basic abc123")
        .body(Body::empty())
        .expect("request should build");
    assert_eq!(parse_bearer_token(&non_bearer), None);

    let invalid_header = Request::builder()
        .header(
            "bittery-client-id",
            HeaderValue::from_bytes(&[0xff]).expect("header value should build"),
        )
        .body(Body::empty())
        .expect("request should build");
    assert_eq!(header_value(&invalid_header, "bittery-client-id"), None);
}

#[test]
fn validation_helpers_reject_invalid_ids_hex_attempt_ids_and_tokens() {
    validate_resource_id("resource_123").expect("resource id should be valid");
    assert_eq!(
        validate_resource_id("short")
            .expect_err("short ids should fail")
            .message,
        "Invalid resource ID",
    );

    validate_hex_string("a0ff", "Invalid hex").expect("hex should be valid");
    assert_eq!(
        validate_hex_string("abc", "Invalid hex")
            .expect_err("odd-length hex should fail")
            .message,
        "Invalid hex",
    );

    let valid_attempt_id = format!("{}:attempt_token", "a".repeat(64));
    validate_login_attempt_id(&valid_attempt_id).expect("attempt id should be valid");
    assert_eq!(
        validate_login_attempt_id("not-an-attempt-id")
            .expect_err("invalid attempt ids should fail")
            .message,
        "Invalid login attempt ID",
    );

    validate_token("abcdEFGHijklMNOPqrstUVWXyz012345").expect("token should be valid");
    assert_eq!(
        validate_token("short-token")
            .expect_err("short tokens should fail")
            .message,
        "Invalid token",
    );
}

#[test]
fn every_auth_vault_key_input_rejects_oversized_values() {
    let oversized = "k".repeat(crate::domains::vaults::key::ENCRYPTED_VAULT_KEY_MAX_BYTES + 1);
    let entries = vec![super::EncryptedVaultKeyInput {
        vault_id: "vault_auth_limit".to_string(),
        encrypted_vault_key: oversized,
        vault_key_version: 1,
    }];
    assert!(super::validate_encrypted_vault_keys(&entries).is_err());
}

#[tokio::test]
async fn auth_vault_key_pages_are_bounded_continuous_and_principal_bound() {
    with_api_test_app("auth_vault_key_page_budget", |app| async move {
        let user_id = "user_auth_key_page";
        let other_user_id = "user_auth_key_other";
        seed_user(&app.pool, user_id, "Key Page", "key-page@example.com").await;
        seed_user(
            &app.pool,
            other_user_id,
            "Other",
            "other-key-page@example.com",
        )
        .await;
        let large_key = "k".repeat(crate::domains::vaults::key::ENCRYPTED_VAULT_KEY_MAX_BYTES);
        for statement in [
            "INSERT INTO vault (id, name, type, created_by_id, created_at) SELECT 'vault_auth_key_page_' || n, 'n', 'personal', $1, 'epoch' FROM generate_series(100, 549) n WHERE $2 <> ''",
            "INSERT INTO vault_key (id, vault_id, user_id, encrypted_vault_key, role) SELECT 'key_' || id, id, $1, $2, 'owner' FROM vault WHERE created_by_id = $1",
        ] {
            let seeded = query(statement).bind(user_id).bind(&large_key).execute(&app.pool);
            assert_eq!(seeded.await.unwrap().rows_affected(), 450);
        }
        let expected_ids = (100..550).map(|index| format!("vault_auth_key_page_{index}"));
        let session = app.issue_session(user_id).await;
        let other_session = app.issue_session(other_user_id).await;
        let mut cursor = None;
        let mut first_cursor = None;
        let mut seen_ids = Vec::new();
        for _ in 0..4 {
            let query = cursor.as_deref().map_or_else(
                || "limit=500".to_string(),
                |cursor| format!("limit=500&cursor={cursor}"),
            );
            let response = app
                .api_json(
                    Method::GET,
                    &format!("/api/v1/users/me/vault-keys?{query}"),
                    None,
                    authenticated_json_headers(&session.token),
                )
                .await;
            response.assert_contract_status();
            assert!(response.body_bytes <= crate::http::pagination::RESPONSE_PAGE_BYTES);
            seen_ids.extend(
                response.body["items"]
                    .as_array()
                    .expect("vault key page should contain items")
                    .iter()
                    .filter_map(|item| item["vaultId"].as_str().map(str::to_string)),
            );
            if response.body["hasMore"] == json!(false) {
                break;
            }
            let next = response.body["nextCursor"]
                .as_str()
                .expect("continued vault key page should have a cursor")
                .to_string();
            first_cursor.get_or_insert_with(|| next.clone());
            cursor = Some(next);
        }
        for vault_id in expected_ids {
            assert_eq!(seen_ids.iter().filter(|seen| **seen == vault_id).count(), 1);
        }
        let cursor = first_cursor.expect("large keys should require continuation");
        for (token, candidate) in [
            (&other_session.token, cursor.clone()),
            (&session.token, format!("{cursor}x")),
        ] {
            let rejected = app
                .api_json(
                    Method::GET,
                    &format!("/api/v1/users/me/vault-keys?limit=500&cursor={candidate}"),
                    None,
                    authenticated_json_headers(token),
                )
                .await;
            assert_eq!(rejected.status, axum::http::StatusCode::BAD_REQUEST);
            assert_eq!(rejected.body["code"], json!("INVALID_CURSOR"));
        }
    })
    .await;
}

#[test]
fn fake_hint_is_case_insensitive() {
    let lower = deterministic_fake_hint("test-jwt-secret", "case-test@example.com");
    let upper = deterministic_fake_hint("test-jwt-secret", "CASE-TEST@EXAMPLE.COM");

    assert_eq!(lower, upper);
    assert!(lower.starts_with("A3-"));
    assert_eq!(lower.len(), "A3-ABCDEF".len());
}

/// Answers the token of a recovery whose code was right.
async fn begin_recovery(app: &ApiTestApp, email: &str) -> String {
    let email = json!(email);
    let asked = app.api_json(
        Method::POST,
        "/api/v1/auth/recovery-verifications",
        Some(json!({ "email": email })),
        unauthenticated_json_headers(),
    );
    asked.await.assert_contract_status();
    let code = latest_recovery_code(&app.pool, email.as_str().unwrap()).await;
    let verified = app.api_json(
        Method::POST,
        "/api/v1/auth/recovery-verifications/verify",
        Some(json!({ "email": email, "code": code })),
        unauthenticated_json_headers(),
    );
    let verified = verified.await;
    verified.body["recoveryToken"].as_str().unwrap().to_owned()
}

async fn recover(
    app: &ApiTestApp,
    fixture: &AuthAccountFixture,
    token: &str,
    current: &str,
    next: &str,
) -> crate::test_support::ApiTestResponse {
    let crypto = build_auth_crypto_fixture(next, "recovered-password");
    app.api_json(
        Method::POST,
        "/api/v1/auth/recovery-sessions/reset-password",
        Some(json!({
            "recoveryToken": token,
            "srpSalt": crypto.srp_salt,
            "srpVerifier": crypto.srp_verifier,
            "encryptedPrivateKey": crypto.encrypted_private_key,
            "encryptedMasterKey": crypto.encrypted_master_key,
            "recoveryKeyHint": crypto.recovery_key_hint,
            "recoveryKeyProof": crypto.recovery_key_proof,
            "currentRecoveryKeyProof": recovery_key_proof(current),
            "secretKeyHint": crypto.secret_key_hint,
            "encryptedVaultKeys": [{
                "vaultId": fixture.vault_id, "encryptedVaultKey": own_vault_key(&fixture.vault_id, &fixture.user_id, 1), "vaultKeyVersion": 1
            }],
            "kdfParams": current_kdf_params(),
        })),
        unauthenticated_json_headers(),
    )
    .await
}

#[tokio::test]
async fn a_recovery_needs_the_current_recovery_key() {
    with_api_test_app(
        "a_recovery_needs_the_current_recovery_key",
        |app| async move {
            let fixture = build_seeded_auth_account_fixture(&app.pool, "proof").await;
            let verifier = || async {
                query_scalar::<_, String>("SELECT srp_verifier FROM \"user\" WHERE id = $1")
                    .bind(&fixture.user_id)
                    .fetch_one(&app.pool)
                    .await
                    .unwrap()
            };
            let before = verifier().await;

            // Five wrong ones end the recovery, also for the right one.
            let token = begin_recovery(&app, &fixture.email).await;
            for _ in 0..5 {
                let wrong = recover(&app, &fixture, &token, "another", "new").await;
                wrong.assert_contract_status();
                assert_problem(&wrong.body, "UNAUTHORIZED", "Invalid Recovery Key");
            }
            let late = recover(&app, &fixture, &token, "proof", "new").await;
            assert_problem(&late.body, "UNAUTHORIZED", "Invalid recovery session");
            assert_eq!(verifier().await, before);

            let token = begin_recovery(&app, &fixture.email).await;
            let right = recover(&app, &fixture, &token, "proof", "new").await;
            assert_eq!(right.status, StatusCode::OK);

            // From now on only the new one counts.
            let token = begin_recovery(&app, &fixture.email).await;
            let old = recover(&app, &fixture, &token, "proof", "newer").await;
            assert_problem(&old.body, "UNAUTHORIZED", "Invalid Recovery Key");
            let new = recover(&app, &fixture, &token, "new", "newer").await;
            assert_eq!(new.status, StatusCode::OK);
        },
    )
    .await;
}

/// What the page of a recovery sends where the code would be.
async fn enter(app: &ApiTestApp, email: &str, code: &str) -> crate::test_support::ApiTestResponse {
    let path = "/api/v1/auth/recovery-verifications/verify";
    let body = json!({ "email": email, "code": code });
    let headers = unauthenticated_json_headers();
    app.api_json(Method::POST, path, Some(body), headers).await
}

#[tokio::test]
async fn without_mail_the_recovery_key_alone_recovers_the_account() {
    let without_mail = |state| {
        let settings = [
            ("BITTERY_ENABLE_DEV_AUTH_STUBS", "false"),
            ("RATE_LIMIT_RECOVERY_VERIFY_MAX", "3"),
        ];
        with_test_config(state, &settings)
    };
    with_api_test_app_state("recovery_without_mail", without_mail, |app| async move {
        let fixture = build_seeded_auth_account_fixture(&app.pool, "kim").await;
        let locked = build_seeded_auth_account_fixture(&app.pool, "locked").await;
        seed_team(&app.pool, "home", "Home", &fixture.user_id, "organization").await;
        query("INSERT INTO account_lock (user_id, team_id, locked_by_name) VALUES ($1, 'home', 'Kim')")
            .bind(&locked.user_id)
            .execute(&app.pool)
            .await
            .unwrap();
        let right = recovery_key_proof("kim");

        // Somebody else's key, no key at all, and the right key of an Account that is locked or not there.
        let refused = [
            (&*fixture.email, recovery_key_proof("another")),
            (&*fixture.email, "123456".to_owned()),
            (&*locked.email, recovery_key_proof("locked")),
            ("nobody@example.com", right.clone()),
        ];
        for (email, proof) in refused {
            let answer = enter(&app, email, &proof).await;
            answer.assert_contract_status();
            assert_eq!(answer.body, json!({ "success": false }), "{email}");
        }
        // No try leaves anything behind that a Server with mail could take for a code later.
        let waiting: i64 = query_scalar("SELECT COUNT(*) FROM verification_code")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(waiting, 0);

        let begun = enter(&app, &fixture.email, &right).await;
        begun.assert_contract_status();
        let token = begun.body["recoveryToken"].as_str().unwrap();
        let reset = recover(&app, &fixture, token, "kim", "new").await;
        assert_eq!(reset.status, StatusCode::OK, "{}", reset.body);

        // The new kit counts, and the old one does not any more.
        let old = enter(&app, &fixture.email, &right).await;
        assert_eq!(old.body, json!({ "success": false }));
        let new = enter(&app, &fixture.email, &recovery_key_proof("new")).await;
        assert_eq!(new.body["success"], true);

        // Guessing ends as it does with codes, for every address.
        for email in [&*fixture.email, "someone@example.com"] {
            let mut seen = Vec::new();
            for _ in 0..4 {
                let wrong = enter(&app, email, &recovery_key_proof("another")).await;
                seen.push(wrong.status.as_u16());
            }
            assert_eq!(seen, [200, 200, 429, 429], "{email}");
        }
    })
    .await;
}

#[tokio::test]
async fn a_recovery_without_a_code_ends_when_the_server_starts_to_send_mail() {
    const WITHOUT_MAIL: &[(&str, &str)] = &[("BITTERY_ENABLE_DEV_AUTH_STUBS", "false")];
    with_api_test_app("recovery_mail_begins", |with_mail| async move {
        let fixture = build_seeded_auth_account_fixture(&with_mail.pool, "kim").await;
        let without_mail = with_mail.restarted_with(WITHOUT_MAIL);
        let proof = recovery_key_proof("kim");
        let begun = enter(&without_mail, &fixture.email, &proof).await;
        let token = begun.body["recoveryToken"].as_str().unwrap();

        let data = async |app: &ApiTestApp| {
            let path = "/api/v1/auth/recovery-sessions/data";
            let body = json!({ "recoveryToken": token });
            let headers = unauthenticated_json_headers();
            app.api_json(Method::POST, path, Some(body), headers).await
        };
        assert_eq!(data(&without_mail).await.status, StatusCode::OK);
        assert_eq!(data(&with_mail).await.status, StatusCode::UNAUTHORIZED);
        let reset = recover(&with_mail, &fixture, token, "kim", "new").await;
        assert_problem(&reset.body, "UNAUTHORIZED", "Invalid recovery session");
        let again = enter(&with_mail, &fixture.email, &proof).await;
        assert_eq!(again.status, StatusCode::BAD_REQUEST);

        // The other way round as well: each Server knows only the recoveries that began its way.
        let with_code = begin_recovery(&with_mail, &fixture.email).await;
        let path = "/api/v1/auth/recovery-sessions/data";
        let body = json!({ "recoveryToken": with_code });
        let headers = unauthenticated_json_headers();
        let refused = without_mail.api_json(Method::POST, path, Some(body), headers);
        assert_eq!(refused.await.status, StatusCode::UNAUTHORIZED);

        // A new Recovery Key ends what began with the one before.
        let count_only = async |label: &str| {
            query("UPDATE \"user\" SET recovery_key_proof_hash = $1 WHERE id = $2")
                .bind(hash_token(&recovery_key_proof(label)))
                .bind(&fixture.user_id)
                .execute(&with_mail.pool)
                .await
                .unwrap();
        };
        count_only("newer").await;
        assert_eq!(data(&without_mail).await.status, StatusCode::UNAUTHORIZED);
        count_only("kim").await;
        assert_eq!(data(&without_mail).await.status, StatusCode::OK);

        // The address belongs to somebody else by now.
        let other = build_seeded_auth_account_fixture(&with_mail.pool, "robin").await;
        for (user_id, email) in [
            (&fixture.user_id, "moved@example.com"),
            (&other.user_id, &*fixture.email),
        ] {
            query("UPDATE \"user\" SET email = $1 WHERE id = $2")
                .bind(email)
                .bind(user_id)
                .execute(&with_mail.pool)
                .await
                .unwrap();
        }
        assert_eq!(data(&without_mail).await.status, StatusCode::UNAUTHORIZED);
    })
    .await;
}

#[tokio::test]
async fn with_mail_the_recovery_key_never_takes_the_place_of_the_code() {
    with_api_test_app("recovery_key_is_no_code", |app| async move {
        let fixture = build_seeded_auth_account_fixture(&app.pool, "kim").await;
        let proof = recovery_key_proof("kim");
        // The answer is the same for an address without an Account.
        for email in [&*fixture.email, "nobody@example.com"] {
            let before = enter(&app, email, &proof).await;
            before.assert_contract_status();
            assert_problem(
                &before.body,
                "BAD_REQUEST",
                "This server asks for a code from an email",
            );
        }
        begin_recovery(&app, &fixture.email).await;
        let after = enter(&app, &fixture.email, &proof).await;
        assert_eq!(after.status, StatusCode::BAD_REQUEST);
    })
    .await;
}

/// With another sign for a letter, one address must not become a second Account beside the first.
#[tokio::test]
async fn an_address_in_another_spelling_is_taken_as_well() {
    with_api_test_app("email_spelling", |app| async move {
        let crypto = build_auth_crypto_fixture("spelling", "password");
        insert_login_user(&app.pool, "alice", "alice@example.com", &crypto).await;
        insert_login_user(&app.pool, "mallory", "mallory@example.com", &crypto).await;
        let session = app.issue_session("mallory").await;
        for spelling in ["\u{1d400}lice@example.com", "Alice@EXAMPLE.com", "\u{ff21}lice@example.com"] {
            let change = json!({
                "newEmail": spelling, "srpSalt": crypto.srp_salt, "srpVerifier": crypto.srp_verifier,
                "encryptedPrivateKey": "key", "encryptedVaultKeys": [], "kdfParams": current_kdf_params(),
            });
            let headers = authenticated_json_headers(&session.token);
            let path = "/api/v1/users/me/email-changes";
            let refused = app.api_json_proved(Method::POST, path, Some(change), headers).await;
            assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{spelling}");
        }
        let addresses: Vec<String> = query_scalar("SELECT email FROM \"user\" ORDER BY email")
            .fetch_all(&app.pool)
            .await
            .unwrap();
        assert_eq!(addresses, ["alice@example.com", "mallory@example.com"]);
    })
    .await;
}

#[test]
fn auth_email_normalization_uses_nfkc() {
    assert_eq!(
        normalize_email("  mu\u{0308}ller@EXAMPLE.com  "),
        "müller@example.com"
    );
}

/// A client takes much longer to get from a password to such a key. The Server never sees either.
fn auth_key_of(password: &str) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    Sha256::digest(password).into()
}

pub(super) fn build_auth_crypto_fixture(label: &str, auth_password: &str) -> AuthCryptoFixture {
    let client = SrpClient::default();
    let srp_salt = client.generate_salt();
    let private_key = client
        .private_key_of(&srp_salt, &auth_key_of(auth_password))
        .expect("private key should derive");
    let srp_verifier = client
        .derive_verifier(&private_key)
        .expect("verifier should derive");
    remember_sign_in(&srp_verifier, &private_key);

    AuthCryptoFixture {
        auth_password: auth_password.to_string(),
        srp_salt,
        srp_verifier,
        secret_key_hint: format!("SKH-{label}"),
        public_key: public_key(label),
        encrypted_private_key: format!("encrypted-private-key-{label}"),
        encrypted_master_key: format!("encrypted-master-key-{label}"),
        recovery_key_hint: format!("recovery-key-hint-{label}"),
        recovery_key_proof: recovery_key_proof(label),
    }
}

/// What a client derives from the Recovery Key of this fixture.
pub(super) fn recovery_key_proof(label: &str) -> String {
    hash_token(&format!("recovery-key-{label}"))
}

pub(super) fn build_login_ephemeral_fixture() -> LoginEphemeralFixture {
    let client = SrpClient::default();
    let ephemeral = client.generate_ephemeral();
    LoginEphemeralFixture {
        public_key: ephemeral.public.clone(),
        secret: ephemeral.secret.clone(),
    }
}

pub(super) fn derive_login_proof(
    ephemeral: &LoginEphemeralFixture,
    salt: &str,
    server_public_key: &str,
    auth_password: &str,
) -> String {
    let client = SrpClient::default();
    let private_key = client
        .private_key_of(salt, &auth_key_of(auth_password))
        .expect("private key should derive");
    let session = client
        .derive_session(
            &ephemeral.secret,
            server_public_key,
            salt,
            TEST_SERVER_NAME,
            &private_key,
        )
        .expect("login proof should derive");
    session.proof.clone()
}

pub(super) fn unauthenticated_json_headers() -> HeaderMap {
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

fn build_valid_token(label: &str) -> String {
    let mut token = label
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect::<String>();
    while token.len() < 32 {
        token.push('x');
    }
    token.truncate(32);
    token
}

pub(super) async fn latest_recovery_code(pool: &PgPool, email: &str) -> String {
    let verification_id = query_scalar::<_, String>(
        "SELECT id FROM verification_code WHERE purpose = 'recovery' AND email = $1 AND used_at IS NULL ORDER BY created_at DESC LIMIT 1",
    )
    .bind(normalize_email(email))
    .fetch_one(pool)
    .await
    .expect("recovery verification row should exist in this test database");

    emailed_code_capture::latest(&verification_id).expect("recovery code should have been emailed")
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
) {
    query(
			"INSERT INTO team_invitation (id, team_id, email, role, invited_by_id, token_hash, expires_at) VALUES ($1, $2, $3, $4::team_role, $5, $6, $7)",
		)
		.bind(invitation_id)
		.bind(team_id)
		.bind(normalize_email(email))
		.bind(role)
		.bind(invited_by_id)
		.bind(hash_token(token))
		.bind(OffsetDateTime::now_utc() + Duration::days(1))
		.execute(pool)
		.await
		.expect("team invitation should seed");
}

pub(super) async fn build_seeded_auth_account_fixture(
    pool: &PgPool,
    label: &str,
) -> AuthAccountFixture {
    let user_id = format!("auth_user_{label}");
    let email = format!("auth-{label}@example.com");
    let team_id = format!("auth_team_{label}");
    let vault_id = format!("auth_vault_{label}");

    seed_user(pool, &user_id, &format!("Auth {label}"), &email).await;
    seed_team(
        pool,
        &team_id,
        &format!("Auth Team {label}"),
        &user_id,
        "personal",
    )
    .await;
    assign_user_to_team(pool, &user_id, &team_id, "owner").await;
    seed_vault(
        pool,
        &vault_id,
        "Personal Vault",
        "personal",
        &user_id,
        None,
    )
    .await;
    seed_vault_key(
        pool,
        &format!("auth_vault_key_{label}"),
        &vault_id,
        &user_id,
        &own_vault_key(&vault_id, &user_id, 1),
        "owner",
    )
    .await;
    query(
			"UPDATE \"user\" SET secret_key_hint = $1, encrypted_master_key = $2, recovery_key_hint = $3, recovery_key_proof_hash = $5 WHERE id = $4",
		)
		.bind(format!("SEED-HINT-{label}"))
		.bind(format!("seed-master-key-{label}"))
		.bind(format!("seed-recovery-hint-{label}"))
		.bind(&user_id)
		.bind(hash_token(&recovery_key_proof(label)))
		.execute(pool)
		.await
		.expect("seeded account should update");

    AuthAccountFixture {
        user_id,
        email,
        vault_id,
    }
}

pub(super) async fn build_auth_invitation_fixture(
    pool: &PgPool,
    label: &str,
) -> AuthInvitationFixture {
    let inviter_user_id = format!("auth_inviter_{label}");
    let team_id = format!("auth_invite_team_{label}");
    let team_vault_id = format!("auth_invite_vault_{label}");
    let invitation_token = build_valid_token(&format!("invite_{label}"));
    let invited_email = format!("invited-{label}@example.com");

    seed_user(
        pool,
        &inviter_user_id,
        "Inviter User",
        &format!("inviter-{label}@example.com"),
    )
    .await;
    seed_team(
        pool,
        &team_id,
        "Invited Team",
        &inviter_user_id,
        "organization",
    )
    .await;
    assign_user_to_team(pool, &inviter_user_id, &team_id, "owner").await;
    seed_vault(
        pool,
        &team_vault_id,
        "Shared Team Vault",
        "team",
        &inviter_user_id,
        Some(&team_id),
    )
    .await;
    seed_vault_key(
        pool,
        &format!("auth_invite_vault_key_{label}"),
        &team_vault_id,
        &inviter_user_id,
        "inviter-vault-key",
        "owner",
    )
    .await;
    seed_team_invitation(
        pool,
        &format!("auth_invitation_{label}"),
        &team_id,
        &invited_email,
        "member",
        &inviter_user_id,
        &invitation_token,
    )
    .await;
    query("INSERT INTO team_invitation_vault (invitation_id, vault_id, role, requested_by_id) VALUES ($1, $2, 'member', $3)")
        .bind(format!("auth_invitation_{label}"))
        .bind(&team_vault_id)
        .bind(&inviter_user_id)
        .execute(pool)
        .await
        .expect("the invitation should ask for a vault");

    AuthInvitationFixture {
        team_vault_id,
        invitation_token,
        invited_email,
    }
}

// ---------------------------------------------------------------------------
// Rate limiting
// ---------------------------------------------------------------------------

const RATE_LIMITED_CODE: &str = "RATE_LIMITED";

/// These tests drive the per-IP limiter through `x-forwarded-for`, which the
/// server only honours when `TRUST_PROXY_MODE` says it sits behind a proxy — so
/// every rate-limit test opts in alongside its own tuning vars.
fn rate_limit_config<'a>(vars: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    let mut all = vec![("TRUST_PROXY_MODE", "forwarded")];
    all.extend_from_slice(vars);
    all
}

pub(super) async fn with_rate_limit_test_app<T, F, Fut>(
    test_name: &str,
    vars: &[(&str, &str)],
    test_fn: F,
) -> T
where
    F: FnOnce(ApiTestApp) -> Fut,
    Fut: Future<Output = T>,
{
    let overrides = rate_limit_config(vars);
    with_api_test_app_state(
        test_name,
        move |state| with_test_config(state, &overrides),
        test_fn,
    )
    .await
}

async fn with_configured_auth_test_app<T, F, Fut>(
    test_name: &str,
    vars: &[(&str, &str)],
    test_fn: F,
) -> T
where
    F: FnOnce(ApiTestApp) -> Fut,
    Fut: Future<Output = T>,
{
    with_api_test_app_state(
        test_name,
        move |state| with_test_config(state, vars),
        test_fn,
    )
    .await
}

pub(super) fn headers_with_ip(ip: &str) -> HeaderMap {
    let mut headers = unauthenticated_json_headers();
    headers.insert(
        "x-forwarded-for",
        HeaderValue::from_str(ip).expect("ip header should build"),
    );
    headers
}

#[tokio::test]
async fn verify_recovery_code_locks_out_after_repeated_failures() {
    with_rate_limit_test_app(
        "rate_limit_recovery_verify_lockout",
        &[
            ("RATE_LIMIT_RECOVERY_VERIFY_MAX", "3"),
            ("RATE_LIMIT_RECOVERY_LOCK_MINUTES", "15"),
        ],
        |app| async move {
            let fixture = build_seeded_auth_account_fixture(&app.pool, "rl_recovery").await;

            let request = app
                .api_json(Method::POST, "/api/v1/auth/recovery-verifications", Some(json!({ "email": fixture.email })), unauthenticated_json_headers())
                .await;
            request.assert_contract_status();
            let code = latest_recovery_code(&app.pool, &fixture.email).await;

            // Two wrong attempts stay below the threshold.
            for _ in 0..2 {
                let wrong = app
                    .api_json(Method::POST, "/api/v1/auth/recovery-verifications/verify", Some(json!({ "email": fixture.email, "code": "000000" })), unauthenticated_json_headers())
                    .await;
                assert_eq!(wrong.body["success"], json!(false));
            }

            // Third wrong attempt trips the lockout.
            let tripped = app
                .api_json(Method::POST, "/api/v1/auth/recovery-verifications/verify", Some(json!({ "email": fixture.email, "code": "000000" })), unauthenticated_json_headers())
                .await;
            assert_problem(
                &tripped.body,
                RATE_LIMITED_CODE,
                crate::shared::rate_limit::RATE_LIMITED_MESSAGE,
            );

            // The correct code must still fail while locked.
            let correct = app
                .api_json(Method::POST, "/api/v1/auth/recovery-verifications/verify", Some(json!({ "email": fixture.email, "code": code })), unauthenticated_json_headers())
                .await;
            assert_problem(
                &correct.body,
                RATE_LIMITED_CODE,
                crate::shared::rate_limit::RATE_LIMITED_MESSAGE,
            );

            // The pending code is invalidated.
            let invalidated = query_scalar::<_, i64>(
                "SELECT COUNT(*)::bigint FROM verification_code WHERE purpose = 'recovery' AND email = $1 AND used_at IS NOT NULL",
            )
            .bind(normalize_email(&fixture.email))
            .fetch_one(&app.pool)
            .await
            .expect("recovery verification count should load");
            assert!(invalidated >= 1);

            // locked_until is set in rate_limit_state for the recovery scope.
            let locked_until = query_scalar::<_, Option<OffsetDateTime>>(
                "SELECT locked_until FROM rate_limit_state WHERE scope = 'auth_recovery_verify'",
            )
            .fetch_one(&app.pool)
            .await
            .expect("lock row should load");
            assert!(locked_until.is_some_and(|until| until > OffsetDateTime::now_utc()));

        },
    )
    .await;
}

/// Finding 5c: same guarantee for `verification_code.code_hash`.
#[tokio::test]
async fn recovery_verification_code_is_stored_hashed_and_still_verifies() {
    with_api_test_app("recovery_verification_code_hashed", |app| async move {
        let fixture = build_seeded_auth_account_fixture(&app.pool, "codehash").await;

        let request = app
            .api_json(Method::POST, "/api/v1/auth/recovery-verifications", Some(json!({ "email": fixture.email })), unauthenticated_json_headers())
            .await;
        assert_eq!(request.body, json!({ "success": true, "codeRequired": true }));

        let code = latest_recovery_code(&app.pool, &fixture.email).await;
        let stored = query_scalar::<_, String>(
            "SELECT code_hash FROM verification_code WHERE purpose = 'recovery' AND email = $1 ORDER BY created_at DESC LIMIT 1",
        )
        .bind(normalize_email(&fixture.email))
        .fetch_one(&app.pool)
        .await
        .expect("recovery verification row should load");

        assert_ne!(stored, code, "the raw code must not be persisted");
        // There are only a million codes, so a digest that anybody can calculate hides none.
        assert_ne!(stored, hash_token(&code));

        let replayed = app
            .api_json(Method::POST, "/api/v1/auth/recovery-verifications/verify", Some(json!({ "email": fixture.email, "code": stored })), unauthenticated_json_headers())
            .await;
        assert_eq!(replayed.status, StatusCode::BAD_REQUEST);

        let verified = app
            .api_json(Method::POST, "/api/v1/auth/recovery-verifications/verify", Some(json!({ "email": fixture.email, "code": code })), unauthenticated_json_headers())
            .await;
        assert_eq!(verified.body["success"], json!(true));
    })
    .await;
}

/// What is stored for a code belongs to one address and one purpose.
#[tokio::test]
async fn the_stored_code_of_one_person_is_worth_nothing_for_another() {
    with_api_test_app("recovery_code_bound", |app| async move {
        let kim = build_seeded_auth_account_fixture(&app.pool, "kim").await;
        let robin = build_seeded_auth_account_fixture(&app.pool, "robin").await;
        for person in [&kim, &robin] {
            let body = json!({ "email": person.email });
            let path = "/api/v1/auth/recovery-verifications";
            let headers = unauthenticated_json_headers();
            app.api_json(Method::POST, path, Some(body), headers).await;
        }
        let code = latest_recovery_code(&app.pool, &kim.email).await;
        query("UPDATE verification_code SET code_hash = (SELECT code_hash FROM verification_code WHERE email = $1) WHERE email = $2")
            .bind(&kim.email)
            .bind(&robin.email)
            .execute(&app.pool)
            .await
            .unwrap();

        assert_eq!(enter(&app, &robin.email, &code).await.body["success"], json!(false));
        assert_eq!(enter(&app, &kim.email, &code).await.body["success"], json!(true));
    })
    .await;
}

/// Starts a sign-in and answers with this proof, or stops at what refuses it.
async fn try_sign_in(app: &ApiTestApp, email: &str, from: &str, proof: &str) -> StatusCode {
    let ephemeral = build_login_ephemeral_fixture();
    let start = json!({ "email": email, "clientPublicKey": ephemeral.public_key, "serverName": TEST_SERVER_NAME });
    let start = app.api_json(
        Method::POST,
        "/api/v1/auth/login-attempts",
        Some(start),
        headers_with_ip(from),
    );
    let start = start.await;
    if start.status != StatusCode::CREATED {
        return start.status;
    }
    let path = format!(
        "/api/v1/auth/login-attempts/{}/finish",
        start.body["attemptId"].as_str().unwrap()
    );
    let finish = json!({ "clientPublicKey": ephemeral.public_key, "clientProof": proof });
    let finish = app.api_json(Method::POST, &path, Some(finish), headers_with_ip(from));
    let finish = finish.await;
    finish.assert_contract_status();
    finish.status
}

async fn sign_in_with(
    app: &ApiTestApp,
    email: &str,
    from: &str,
    crypto: &AuthCryptoFixture,
) -> StatusCode {
    let ephemeral = build_login_ephemeral_fixture();
    let start = json!({ "email": email, "clientPublicKey": ephemeral.public_key, "serverName": TEST_SERVER_NAME });
    let start = app.api_json(
        Method::POST,
        "/api/v1/auth/login-attempts",
        Some(start),
        headers_with_ip(from),
    );
    let start = start.await;
    let server_key = start.body["serverPublicKey"].as_str().unwrap();
    let proof = derive_login_proof(
        &ephemeral,
        &crypto.srp_salt,
        server_key,
        &crypto.auth_password,
    );
    let path = format!(
        "/api/v1/auth/login-attempts/{}/finish",
        start.body["attemptId"].as_str().unwrap()
    );
    let finish = json!({ "clientPublicKey": ephemeral.public_key, "clientProof": proof });
    let finish = app.api_json(Method::POST, &path, Some(finish), headers_with_ip(from));
    finish.await.status
}

#[tokio::test]
async fn a_session_keeps_no_client_id_that_is_too_long() {
    with_api_test_app("client_id_length", |app| async move {
        let (fixture, crypto) = seed_sign_in(&app, "client_id_length").await;
        for (length, kept) in [(128, true), (129, false)] {
            let (attempt, proof) = prove_login(&app, &fixture.email, &crypto).await;
            let mut headers = unauthenticated_json_headers();
            for name in ["bittery-client-id", "bittery-client-tab"] {
                headers.insert(name, "x".repeat(length).parse().unwrap());
            }
            let path = format!("/api/v1/auth/login-attempts/{attempt}/finish");
            let signed_in = app.api_json(Method::POST, &path, Some(proof), headers).await;
            assert_eq!(signed_in.status, StatusCode::OK, "{}", signed_in.body);
            let session: (bool, bool) =
                query_as("SELECT client_id IS NOT NULL, client_tab IS NOT NULL FROM session ORDER BY created_at DESC LIMIT 1")
                    .fetch_one(&app.pool)
                    .await
                    .unwrap();
            assert_eq!(session, (kept, kept), "{length}");
        }
    })
    .await;
}

async fn seed_sign_in(app: &ApiTestApp, label: &str) -> (AuthAccountFixture, AuthCryptoFixture) {
    let fixture = build_seeded_auth_account_fixture(&app.pool, label).await;
    let crypto = build_auth_crypto_fixture(label, "right-password-123");
    query("UPDATE \"user\" SET srp_salt = $1, srp_verifier = $2 WHERE id = $3")
        .bind(&crypto.srp_salt)
        .bind(&crypto.srp_verifier)
        .bind(&fixture.user_id)
        .execute(&app.pool)
        .await
        .unwrap();
    (fixture, crypto)
}

const WRONG_PROOF: &str = "abababababababababababababababababababababababababababababababab";

#[tokio::test]
async fn refused_sign_ins_stop_only_whoever_made_them() {
    with_rate_limit_test_app(
        "rate_limit_sign_in",
        &[
            ("RATE_LIMIT_LOGIN_IP", "5"),
            ("RATE_LIMIT_LOGIN_EMAIL", "3"),
        ],
        |app| async move {
            let (person, crypto) = seed_sign_in(&app, "sign_in_limit").await;
            let (stranger, home) = ("203.0.113.10", "198.51.100.7");
            // Sign-ins that are only started, and right ones, count for nobody.
            for _ in 0..8 {
                let ephemeral = build_login_ephemeral_fixture();
                let start =
                    json!({ "email": person.email, "clientPublicKey": ephemeral.public_key, "serverName": TEST_SERVER_NAME });
                let path = "/api/v1/auth/login-attempts";
                let start = app.api_json(Method::POST, path, Some(start), headers_with_ip(home));
                assert_eq!(start.await.status, StatusCode::CREATED);
                let signed_in = sign_in_with(&app, &person.email, home, &crypto).await;
                assert_eq!(signed_in, StatusCode::OK);
            }

            // For an email without an Account it is the same.
            for email in [&*person.email, "nobody@example.com"] {
                let mut answers = Vec::new();
                for _ in 0..4 {
                    let from = if email == person.email {
                        stranger
                    } else {
                        "192.0.2.1"
                    };
                    answers.push(try_sign_in(&app, email, from, WRONG_PROOF).await);
                }
                let (refused, stopped) = (StatusCode::UNAUTHORIZED, StatusCode::TOO_MANY_REQUESTS);
                assert_eq!(answers, [refused, refused, refused, stopped], "{email}");
            }
            // The person is not stopped by what somebody else does.
            let signed_in = sign_in_with(&app, &person.email, home, &crypto).await;
            assert_eq!(signed_in, StatusCode::OK);

            // The caller has a number of their own over all emails.
            let mut answers = Vec::new();
            for index in 0..4 {
                let email = format!("somebody-{index}@example.com");
                answers.push(try_sign_in(&app, &email, stranger, WRONG_PROOF).await);
            }
            assert_eq!(answers[0], StatusCode::UNAUTHORIZED);
            assert_eq!(answers[3], StatusCode::TOO_MANY_REQUESTS);
        },
    )
    .await;
}

#[tokio::test]
async fn many_refused_sign_ins_at_once_are_no_more_than_one_after_the_other() {
    with_rate_limit_test_app(
        "rate_limit_sign_in_at_once",
        &[
            ("RATE_LIMIT_LOGIN_IP", "50"),
            ("RATE_LIMIT_LOGIN_EMAIL", "3"),
        ],
        |app| async move {
            let email = "at-once@example.com";
            let tries = (0..12).map(|_| try_sign_in(&app, email, "203.0.113.10", WRONG_PROOF));
            let answers = futures_util::future::join_all(tries).await;
            let looked_at = answers.iter().filter(|it| **it == StatusCode::UNAUTHORIZED);
            assert_eq!(looked_at.count(), 3, "{answers:?}");
        },
    )
    .await;
}

/// Strangers can use up the number for one email from everywhere. A device that is signed in goes on.
#[tokio::test]
async fn strangers_do_not_keep_a_signed_in_device_from_unlocking() {
    let limits = &[("RATE_LIMIT_LOGIN_EMAIL", "3")];
    with_rate_limit_test_app("rate_limit_signed_in_device", limits, |app| async move {
        let (person, crypto) = seed_sign_in(&app, "signed_in_device").await;
        seed_user(&app.pool, "other", "Other", "other@example.com").await;
        query("INSERT INTO rate_limit_state (scope, key, count, window_start_at) VALUES ('auth_login_email', $1, 100, now())")
            .bind(hash_token(&normalize_email(&person.email)))
            .execute(&app.pool)
            .await
            .unwrap();
        let unlock = async |from: &str, token: Option<&str>, is_right: bool| {
            let (attempt, mut proof) = prove_login(&app, &person.email, &crypto).await;
            if !is_right {
                proof["clientProof"] = json!(WRONG_PROOF);
            }
            let mut headers = headers_with_ip(from);
            if let Some(token) = token {
                headers.insert(AUTHORIZATION, format!("Bearer {token}").parse().unwrap());
            }
            let path = format!("/api/v1/auth/login-attempts/{attempt}/finish");
            let answer = app.api_json(Method::POST, &path, Some(proof), headers).await;
            answer.status
        };
        let own = app.issue_session(&person.user_id).await.token;
        let ended = app.issue_session(&person.user_id).await;
        app.state.sessions.delete_session(&ended.session_id).await.unwrap();
        let foreign = app.issue_session("other").await.token;

        let (home, elsewhere) = ("198.51.100.7", "203.0.113.10");
        for token in [None, Some(&*ended.token), Some(&*foreign)] {
            let stopped = unlock(home, token, true).await;
            assert_eq!(stopped, StatusCode::TOO_MANY_REQUESTS);
        }
        assert_eq!(unlock(home, Some(&own), true).await, StatusCode::OK);
        let kit = json!({ "encryptedMasterKey": "sealed", "recoveryKeyHint": "R1", "recoveryKeyProof": "ab".repeat(32) });
        let path = "/api/v1/users/me/recovery-key";
        let headers = authenticated_json_headers(&own);
        let changed = app.api_json_proved(Method::PUT, path, Some(kit), headers).await;
        assert_eq!(changed.status, StatusCode::OK, "{}", changed.body);

        // Whoever has the token still gets only so many tries from one address.
        let mut answers = Vec::new();
        for _ in 0..4 {
            answers.push(unlock(elsewhere, Some(&own), false).await);
        }
        let refused = StatusCode::UNAUTHORIZED;
        assert_eq!(answers, [refused, refused, refused, StatusCode::TOO_MANY_REQUESTS]);
    })
    .await;
}

/// Without `TRUST_PROXY_MODE` everybody can write what they like into `x-forwarded-for`.
#[tokio::test]
async fn a_forwarded_address_counts_only_behind_a_proxy() {
    with_configured_auth_test_app(
        "rate_limit_sign_in_forwarded",
        &[
            ("TRUST_PROXY_MODE", "none"),
            ("RATE_LIMIT_LOGIN_IP", "3"),
            ("RATE_LIMIT_LOGIN_EMAIL", "50"),
        ],
        |app| async move {
            let mut last = StatusCode::OK;
            for index in 0..4 {
                let from = format!("203.0.113.{index}");
                last = try_sign_in(&app, "forwarded@example.com", &from, WRONG_PROOF).await;
            }
            assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
        },
    )
    .await;
}

#[tokio::test]
async fn the_hint_of_a_secret_key_can_be_asked_for_only_so_often() {
    with_rate_limit_test_app(
        "rate_limit_email_check",
        &[("RATE_LIMIT_AUTH_IP", "3")],
        |app| async move {
            let ask = async |from: &str| {
                let body = json!({ "email": "somebody@example.com" });
                let path = "/api/v1/auth/email-checks";
                let answer = app.api_json(Method::POST, path, Some(body), headers_with_ip(from));
                let answer = answer.await;
                answer.assert_contract_status();
                answer
            };
            let first = ask("2001:db8:1:2::1").await.body["secretKeyHint"].clone();
            let hint = first.as_str().unwrap().strip_prefix("A3-").unwrap();
            assert_eq!(hint.len(), 6);
            assert!(hint
                .bytes()
                .all(|it| b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567".contains(&it)));
            // The same network, with another address each time.
            for host in 2..4 {
                let again = ask(&format!("2001:db8:1:2::{host}")).await;
                assert_eq!(again.body["secretKeyHint"], first);
            }
            let stopped = ask("2001:db8:1:2:ffff::9").await;
            assert_eq!(stopped.status, StatusCode::TOO_MANY_REQUESTS);
            assert_eq!(ask("2001:db8:1:3::1").await.status, StatusCode::OK);
        },
    )
    .await;
}

#[tokio::test]
async fn signup_is_rate_limited_per_ip_and_per_email() {
    with_rate_limit_test_app(
        "rate_limit_signup",
        &[
            ("RATE_LIMIT_SIGNUP_IP", "2"),
            ("RATE_LIMIT_SIGNUP_EMAIL", "2"),
        ],
        |app| async move {
            let crypto = build_auth_crypto_fixture("rl-signup", "signup-password-123");

            // Per-IP: same IP, varying emails.
            {
                for index in 0..2 {
                    let response = app
                        .api_json(
                            Method::POST,
                            "/api/v1/auth/signups",
                            Some(json!(signup_params(
                                &crypto,
                                &format!("rl-signup-ip-{index}@example.com")
                            ))),
                            headers_with_ip("192.0.2.10"),
                        )
                        .await;
                    // Refused or not, every signup counts.
                    assert!(response.body["code"] != json!(RATE_LIMITED_CODE));
                }
                let blocked = app
                    .api_json(
                        Method::POST,
                        "/api/v1/auth/signups",
                        Some(json!(signup_params(
                            &crypto,
                            "rl-signup-ip-blocked@example.com"
                        ))),
                        headers_with_ip("192.0.2.10"),
                    )
                    .await;
                assert_eq!(blocked.body["code"], json!(RATE_LIMITED_CODE));
            }

            // Per-email: same email, varying IPs.
            {
                let email = "rl-signup-email@example.com";
                for index in 0..2 {
                    let response = app
                        .api_json(
                            Method::POST,
                            "/api/v1/auth/signups",
                            Some(json!(signup_params(&crypto, email))),
                            headers_with_ip(&format!("192.0.2.{}", 100 + index)),
                        )
                        .await;
                    assert!(response.body["code"] != json!(RATE_LIMITED_CODE));
                }
                let blocked = app
                    .api_json(
                        Method::POST,
                        "/api/v1/auth/signups",
                        Some(json!(signup_params(&crypto, email))),
                        headers_with_ip("192.0.2.200"),
                    )
                    .await;
                assert_eq!(blocked.body["code"], json!(RATE_LIMITED_CODE));
            }
        },
    )
    .await;
}

#[tokio::test]
async fn request_recovery_verification_is_rate_limited() {
    with_rate_limit_test_app(
        "rate_limit_recovery_request",
        &[("RATE_LIMIT_RECOVERY_REQUEST", "2")],
        |app| async move {
            let fixture = build_seeded_auth_account_fixture(&app.pool, "rl_recovery_req").await;

            for _ in 0..2 {
                let response = app
                    .api_json(
                        Method::POST,
                        "/api/v1/auth/recovery-verifications",
                        Some(json!({ "email": fixture.email })),
                        headers_with_ip("192.0.2.55"),
                    )
                    .await;
                assert_eq!(response.body["codeRequired"], json!(true));
            }

            let blocked = app
                .api_json(
                    Method::POST,
                    "/api/v1/auth/recovery-verifications",
                    Some(json!({ "email": fixture.email })),
                    headers_with_ip("192.0.2.55"),
                )
                .await;
            assert_problem(
                &blocked.body,
                RATE_LIMITED_CODE,
                crate::shared::rate_limit::RATE_LIMITED_MESSAGE,
            );
        },
    )
    .await;
}

/// Rotating the client IP must not mint a fresh budget: the email dimension is
/// keyed on the email hash alone, so it still trips.
#[tokio::test]
async fn request_recovery_verification_limits_one_email_across_rotating_ips() {
    with_rate_limit_test_app(
        "rate_limit_recovery_req_ip_rotation",
        &[("RATE_LIMIT_RECOVERY_REQUEST", "2")],
        |app| async move {
            let fixture = build_seeded_auth_account_fixture(&app.pool, "rl_rec_ip_rot").await;

            for ip in ["198.51.100.1", "198.51.100.2"] {
                let response = app
                    .api_json(
                        Method::POST,
                        "/api/v1/auth/recovery-verifications",
                        Some(json!({ "email": fixture.email })),
                        headers_with_ip(ip),
                    )
                    .await;
                assert_eq!(response.body["codeRequired"], json!(true));
            }

            // A third, previously unseen IP still hits the per-email counter.
            let blocked = app
                .api_json(
                    Method::POST,
                    "/api/v1/auth/recovery-verifications",
                    Some(json!({ "email": fixture.email })),
                    headers_with_ip("198.51.100.3"),
                )
                .await;
            assert_problem(
                &blocked.body,
                RATE_LIMITED_CODE,
                crate::shared::rate_limit::RATE_LIMITED_MESSAGE,
            );
        },
    )
    .await;
}

/// Rotating the email must not mint a fresh budget either: the IP dimension is
/// keyed on the client IP alone, so a single source still trips.
#[tokio::test]
async fn request_recovery_verification_limits_one_ip_across_rotating_emails() {
    with_rate_limit_test_app(
        "rate_limit_recovery_req_email_rotation",
        &[("RATE_LIMIT_RECOVERY_REQUEST", "2")],
        |app| async move {
            let first = build_seeded_auth_account_fixture(&app.pool, "rl_rec_em_rot_a").await;
            let second = build_seeded_auth_account_fixture(&app.pool, "rl_rec_em_rot_b").await;
            let third = build_seeded_auth_account_fixture(&app.pool, "rl_rec_em_rot_c").await;

            for email in [&first.email, &second.email] {
                let response = app
                    .api_json(
                        Method::POST,
                        "/api/v1/auth/recovery-verifications",
                        Some(json!({ "email": email })),
                        headers_with_ip("203.0.113.9"),
                    )
                    .await;
                assert_eq!(response.body["codeRequired"], json!(true));
            }

            // A third, previously unseen email still hits the per-IP counter.
            let blocked = app
                .api_json(
                    Method::POST,
                    "/api/v1/auth/recovery-verifications",
                    Some(json!({ "email": third.email })),
                    headers_with_ip("203.0.113.9"),
                )
                .await;
            assert_problem(
                &blocked.body,
                RATE_LIMITED_CODE,
                crate::shared::rate_limit::RATE_LIMITED_MESSAGE,
            );
        },
    )
    .await;
}

/// A new User and their first Vault.
pub(super) fn signup_ids() -> (String, String) {
    let new = || uuid::Uuid::new_v4().to_string();
    (new(), new())
}

fn signup_params(crypto: &AuthCryptoFixture, email: &str) -> serde_json::Value {
    let (user_id, vault_id) = signup_ids();
    json!({
        "userId": user_id,
        "vaultId": vault_id,
        "vaultName": "Personal",
    "serverName": TEST_SERVER_NAME,
        "email": email,
        "name": "Rate Limit Signup",
        "secretKeyHint": crypto.secret_key_hint,
        "srpSalt": crypto.srp_salt,
        "srpVerifier": crypto.srp_verifier,
        "publicKey": crypto.public_key,
        "encryptedPrivateKey": crypto.encrypted_private_key,
        "encryptedMasterKey": crypto.encrypted_master_key,
        "recoveryKeyHint": crypto.recovery_key_hint,
        "recoveryKeyProof": crypto.recovery_key_proof,
        "encryptedVaultKey": own_vault_key(&vault_id, &user_id, 1),
        "kdfParams": current_kdf_params(),
    })
}

// ---------------------------------------------------------------------------
// KDF-agility helpers + tests
// ---------------------------------------------------------------------------

/// Insert a login-capable user directly, with a real (hex) SRP verifier/salt so
/// `startLogin` can build an ephemeral.
pub(super) async fn insert_login_user(
    pool: &PgPool,
    user_id: &str,
    email: &str,
    crypto: &AuthCryptoFixture,
) {
    query(
        "INSERT INTO \"user\" (id, name, email, email_verified, secret_key_hint, srp_salt, srp_verifier, public_key, encrypted_private_key) VALUES ($1, $2, $3, true, $4, $5, $6, $7, $8)",
    )
    .bind(user_id)
    .bind(user_id)
    .bind(normalize_email(email))
    .bind(&crypto.secret_key_hint)
    .bind(&crypto.srp_salt)
    .bind(&crypto.srp_verifier)
    .bind(&crypto.public_key)
    .bind(&crypto.encrypted_private_key)
    .execute(pool)
    .await
    .expect("login user should seed");
}

async fn start_login_ok(app: &ApiTestApp, email: &str) -> serde_json::Value {
    let ephemeral = build_login_ephemeral_fixture();
    let response = app
        .api_json(
            Method::POST,
            "/api/v1/auth/login-attempts",
            Some(json!({ "email": email, "clientPublicKey": ephemeral.public_key, "serverName": TEST_SERVER_NAME })),
            unauthenticated_json_headers(),
        )
        .await;
    response.assert_contract_status();
    response.body.clone()
}

#[tokio::test]
async fn start_login_known_and_unknown_emails_return_identical_kdf_profiles() {
    with_api_test_app("start_login_indistinguishable_kdf", |app| async move {
        let known = build_auth_crypto_fixture("kdf-known", "pw-known");
        insert_login_user(&app.pool, "kdf_user_known", "known-kdf@example.com", &known).await;

        let known_start = start_login_ok(&app, "known-kdf@example.com").await;
        let unknown_start = start_login_ok(&app, "unknown-kdf@example.com").await;
        assert_eq!(known_start["kdfParams"], unknown_start["kdfParams"]);
    })
    .await;
}

/// No key is in it. What there is has the same form and length for everybody.
#[tokio::test]
async fn a_login_starts_with_the_same_form_whether_there_is_an_account_or_not() {
    with_api_test_app("start_login_form", |app| async move {
        let crypto = build_auth_crypto_fixture("form", "password");
        insert_login_user(&app.pool, "user_form", "known@example.com", &crypto).await;
        let form = |answer: serde_json::Value| {
            let fields = answer.as_object().unwrap().clone().into_iter();
            let lengths = fields.map(|(name, value)| {
                let length = value.as_str().map_or(value.to_string().len(), str::len);
                (name, length)
            });
            lengths.collect::<std::collections::BTreeMap<_, _>>()
        };
        let known = form(start_login_ok(&app, "known@example.com").await);
        assert_eq!(known.len(), 4, "{known:?}");
        for unknown in ["nobody@example.com", "n@example.com"] {
            assert_eq!(form(start_login_ok(&app, unknown).await), known);
        }
    })
    .await;
}

#[tokio::test]
async fn what_is_no_email_address_gets_the_same_refusal_everywhere() {
    with_api_test_app("sign_in_no_address", |app| async move {
        let ephemeral = build_login_ephemeral_fixture();
        for no_address in ["", "alice", "@example.com", "alice@", "a b@example.com"] {
            for (path, body) in [
                ("login-attempts", json!({ "email": no_address, "clientPublicKey": ephemeral.public_key, "serverName": TEST_SERVER_NAME })),
                ("email-checks", json!({ "email": no_address })),
            ] {
                let path = format!("/api/v1/auth/{path}");
                let headers = unauthenticated_json_headers();
                let answer = app.api_json(Method::POST, &path, Some(body), headers).await;
                answer.assert_contract_status();
                assert_problem(&answer.body, "BAD_REQUEST", "Invalid email address");
            }
        }
        // Nobody can sign up with something that no sign-in takes.
        let crypto = build_auth_crypto_fixture("no-address", "password");
        let signup = post_signup(&app, signup_params(&crypto, "alice")).await;
        assert_problem(&signup.body, "BAD_REQUEST", "Invalid email address");
    })
    .await;
}

/// Two answers that were made up with one secret must not explain each other.
#[tokio::test]
async fn a_made_up_salt_says_nothing_about_a_made_up_hint() {
    with_api_test_app("made_up_answers", |app| async move {
        let salt = start_login_ok(&app, ":nobody@example.com").await["salt"].clone();
        let body = json!({ "email": "nobody@example.com" });
        let path = "/api/v1/auth/email-checks";
        let headers = unauthenticated_json_headers();
        let hint = app.api_json(Method::POST, path, Some(body), headers).await;
        let salt = hex::decode(salt.as_str().unwrap()).unwrap();
        let letters = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
        let of_the_salt = salt.iter().take(6);
        let of_the_salt = of_the_salt.map(|byte| char::from(letters[usize::from(byte % 32)]));
        let of_the_salt = format!("A3-{}", of_the_salt.collect::<String>());
        assert_ne!(hint.body["secretKeyHint"], json!(of_the_salt));
    })
    .await;
}

/// The Server calculates with it for everybody, so it takes as long as with a real one.
#[test]
fn the_made_up_verifier_is_as_long_as_a_real_one() {
    let real = build_auth_crypto_fixture("length", "password").srp_verifier;
    assert_eq!(super::login::FAKE_SRP_VERIFIER.len(), real.len());
}

/// A copy of the database must not be enough to sign in as somebody who is just doing it.
#[tokio::test]
async fn the_database_does_not_have_the_secret_of_a_sign_in() {
    with_api_test_app("sign_in_secret", |app| async move {
        start_login_ok(&app, "somebody@example.com").await;
        let row: serde_json::Value =
            query_scalar::<_, String>("SELECT row_to_json(login_attempt)::text FROM login_attempt")
                .fetch_one(&app.pool)
                .await
                .unwrap()
                .parse()
                .unwrap();
        let mut columns: Vec<_> = row.as_object().unwrap().keys().cloned().collect();
        columns.sort();
        assert_eq!(
            columns,
            [
                "client_public_key",
                "created_at",
                "expires_at",
                "id",
                "normalized_email_hash",
                "server_name",
                "user_id"
            ]
        );
    })
    .await;
}

#[tokio::test]
async fn start_login_unknown_email_returns_stable_default_kdf_params() {
    with_api_test_app("start_login_unknown_kdf", |app| async move {
        let first = start_login_ok(&app, "ghost-kdf@example.com").await;
        let second = start_login_ok(&app, "ghost-kdf@example.com").await;

        // Unknown emails receive the current client default (not the floor) so
        // enumeration probes look identical to accounts created today.
        assert_eq!(first["kdfParams"], current_kdf_params());

        // Enumeration defence: identical, deterministic response across calls.
        assert_eq!(first["kdfParams"], second["kdfParams"]);
        assert_eq!(first["salt"], second["salt"]);
    })
    .await;
}

// ---------------------------------------------------------------------------
// Login response team badge
// ---------------------------------------------------------------------------

const TEST_CDN_URL: &str = "https://cdn.example.invalid/assets";

async fn set_team_image_key(pool: &PgPool, team_id: &str, image_key: &str) {
    query("UPDATE team SET image_key = $1 WHERE id = $2")
        .bind(image_key)
        .bind(team_id)
        .execute(pool)
        .await
        .expect("team image key should update");
}

/// Runs the whole SRP ceremony and returns the finish-login body.
async fn finish_login_ok(
    app: &ApiTestApp,
    email: &str,
    crypto: &AuthCryptoFixture,
) -> serde_json::Value {
    let ephemeral = build_login_ephemeral_fixture();
    let start = app
        .api_json(
            Method::POST,
            "/api/v1/auth/login-attempts",
            Some(json!({ "email": email, "clientPublicKey": ephemeral.public_key, "serverName": TEST_SERVER_NAME })),
            unauthenticated_json_headers(),
        )
        .await;
    start.assert_contract_status();
    let client_proof = derive_login_proof(
        &ephemeral,
        start.body["salt"]
            .as_str()
            .expect("salt should be returned"),
        start.body["serverPublicKey"]
            .as_str()
            .expect("server public key should be returned"),
        &crypto.auth_password,
    );
    let attempt_id = start.body["attemptId"]
        .as_str()
        .expect("login attempt ID should be returned");

    let finish = app
        .api_json(
            Method::POST,
            &format!("/api/v1/auth/login-attempts/{attempt_id}/finish"),
            Some(json!({
                "clientPublicKey": ephemeral.public_key,
                "clientProof": client_proof,
            })),
            unauthenticated_json_headers(),
        )
        .await;
    finish.assert_contract_status();
    finish.body.clone()
}

/// The login response is the only source the client has for the team badge it writes into
/// account metadata: a local unlock reads that metadata back, so a field login omits stays
/// blank until something else refills it.
#[tokio::test]
async fn finish_login_returns_the_team_badge_a_solo_account_shows() {
    with_api_test_app_state(
        "finish_login_team_badge",
        |state| with_test_config(state, &[("BITTERY_STORAGE_CDN_URL", TEST_CDN_URL)]),
        |app| async move {
            let crypto = build_auth_crypto_fixture("login-badge", "login-badge-password");
            insert_login_user(
                &app.pool,
                "login_badge_user",
                "login-badge@example.com",
                &crypto,
            )
            .await;
            seed_team(
                &app.pool,
                "login_badge_team",
                "Solo Team",
                "login_badge_user",
                "personal",
            )
            .await;
            set_team_image_key(
                &app.pool,
                "login_badge_team",
                "teams/login_badge_team/avatar.png",
            )
            .await;
            assign_user_to_team(&app.pool, "login_badge_user", "login_badge_team", "owner").await;

            let body = finish_login_ok(&app, "login-badge@example.com", &crypto).await;

            assert_eq!(body["user"]["teamName"], json!("Solo Team"));
            assert_eq!(
                body["user"]["teamAvatarUrl"],
                json!(format!("{TEST_CDN_URL}/teams/login_badge_team/avatar.png"))
            );
        },
    )
    .await;
}

/// A user with no team row must not turn the badge into a fabricated one; the fields are
/// simply absent, which is what `skip_serializing_if` promises the contract.
#[tokio::test]
async fn finish_login_omits_the_team_badge_when_there_is_no_team() {
    with_api_test_app("finish_login_no_team_badge", |app| async move {
        let crypto = build_auth_crypto_fixture("login-teamless", "login-teamless-password");
        insert_login_user(
            &app.pool,
            "login_teamless_user",
            "login-teamless@example.com",
            &crypto,
        )
        .await;

        let body = finish_login_ok(&app, "login-teamless@example.com", &crypto).await;

        assert_eq!(body["user"]["email"], json!("login-teamless@example.com"));
        assert_eq!(body["user"]["teamName"], json!(null));
        assert_eq!(body["user"]["teamAvatarUrl"], json!(null));
    })
    .await;
}

#[tokio::test]
async fn signup_takes_only_the_exact_current_kdf_profile() {
    with_api_test_app("signup_kdf_round_trip", |app| async move {
        let crypto = build_auth_crypto_fixture("kdf-signup", "kdf-signup-pass");
        let signup = async |kdf_params: serde_json::Value| {
            let mut params = signup_params(&crypto, "kdf-signup@example.com");
            params["kdfParams"] = kdf_params;
            let headers = unauthenticated_json_headers();
            let path = "/api/v1/auth/signups";
            app.api_json(Method::POST, path, Some(params), headers)
                .await
        };
        let mut weak = current_kdf_params();
        weak["iterations"] = json!(1);
        let refused = signup(weak).await;
        assert_problem(&refused.body, "BAD_REQUEST", "Invalid KDF parameters");

        let taken = signup(current_kdf_params()).await;
        assert_eq!(taken.body["success"], json!(true));
    })
    .await;
}

/// Somebody was lured to another Server, which passes everything on to this one.
#[tokio::test]
async fn a_sign_in_that_was_meant_for_another_server_does_not_work_here() {
    with_api_test_app("sign_in_for_another_server", |app| async move {
        let crypto = build_auth_crypto_fixture("lured", "lured-password");
        insert_login_user(&app.pool, "lured", "lured@example.com", &crypto).await;
        let ephemeral = build_login_ephemeral_fixture();
        let start = async |server_name: &str| {
            let body = json!({
                "email": "lured@example.com", "clientPublicKey": ephemeral.public_key,
                "serverName": server_name,
            });
            let headers = unauthenticated_json_headers();
            let path = "/api/v1/auth/login-attempts";
            app.api_json(Method::POST, path, Some(body), headers).await
        };
        const LURE: &str = "origin:https://bittery.example.org";
        for name in [LURE, "key:00", "origin:", "", "https://bittery.test"] {
            let refused = start(name).await;
            assert_eq!(refused.status, StatusCode::FORBIDDEN, "{name}");
            assert_eq!(refused.body["code"], "SERVER_NAME_UNKNOWN");
        }

        // So the other Server has to name this one, but the proof that it gets still names itself.
        let attempt = start(TEST_SERVER_NAME).await.body;
        let salt = attempt["salt"].as_str().unwrap();
        let client = SrpClient::default();
        let private_key = client
            .private_key_of(salt, &auth_key_of(&crypto.auth_password))
            .unwrap();
        let public = attempt["serverPublicKey"].as_str().unwrap();
        let session = client.derive_session(&ephemeral.secret, public, salt, LURE, &private_key);
        let id = attempt["attemptId"].as_str().unwrap();
        let finished = app
            .api_json(
                Method::POST,
                &format!("/api/v1/auth/login-attempts/{id}/finish"),
                Some(json!({
                    "clientPublicKey": ephemeral.public_key,
                    "clientProof": session.unwrap().proof,
                })),
                unauthenticated_json_headers(),
            )
            .await;
        assert_eq!(finished.status, StatusCode::UNAUTHORIZED);
    })
    .await;
}

#[tokio::test]
async fn verifier_mutations_reject_every_noncurrent_kdf_profile() {
    with_api_test_app("verifier_mutation_kdf_policy", |app| async move {
        seed_user(
            &app.pool,
            "kdf_policy_user",
            "KDF Policy User",
            "kdf-policy@example.com",
        )
        .await;
        let session = app.issue_session("kdf_policy_user").await;
        let with = |field: &str, value: serde_json::Value| {
            let mut profile = current_kdf_params();
            profile[field] = value;
            profile
        };
        let invalid_profiles = [
            with("iterations", json!(5)),
            with("memoryKib", json!(65_536)),
            with("parallelism", json!(4)),
            with("algorithm", json!("pbkdf2-sha256")),
            with("schemaVersion", json!(1)),
        ];

        for profile in invalid_profiles {
            let mutations = [
                (
                    "/api/v1/users/me/email-changes",
                    json!({
                        "newEmail": "kdf-policy-new@example.com",
                        "srpSalt": "aa",
                        "srpVerifier": "bb",
                        "encryptedPrivateKey": "cipher",
                        "encryptedVaultKeys": [],
                        "kdfParams": profile.clone(),
                    }),
                ),
                (
                    "/api/v1/users/me/password-changes",
                    json!({
                        "srpSalt": "aa",
                        "srpVerifier": "bb",
                        "encryptedPrivateKey": "cipher",
                        "encryptedVaultKeys": [],
                        "kdfParams": profile.clone(),
                    }),
                ),
                (
                    "/api/v1/users/me/secret-key-rotations",
                    json!({
                        "secretKeyHint": "SK1-TEST",
                        "srpSalt": "aa",
                        "srpVerifier": "bb",
                        "encryptedPrivateKey": "cipher",
                        "encryptedVaultKeys": [],
                        "kdfParams": profile.clone(),
                    }),
                ),
            ];

            for (path, payload) in mutations {
                let response = app
                    .api_json_proved(
                        Method::POST,
                        path,
                        Some(payload),
                        authenticated_json_headers(&session.token),
                    )
                    .await;
                assert_problem(&response.body, "BAD_REQUEST", "Invalid KDF parameters");
            }
        }
    })
    .await;
}

/// Everything that replaces the master unlock key.
const NEW_MASTER_UNLOCK_KEY: [&str; 4] = [
    "email-changes",
    "password-changes",
    "secret-key-rotations",
    "recovery",
];

/// Asks for the code of a new address and reads it from the mail.
pub(super) async fn email_change_code(
    app: &ApiTestApp,
    user_id: &str,
    new_email: &str,
) -> Option<String> {
    let session = app.issue_session(user_id).await;
    let answer = app
        .api_json_proved(
            Method::POST,
            "/api/v1/users/me/email-change-codes",
            Some(json!({ "newEmail": new_email })),
            authenticated_json_headers(&session.token),
        )
        .await;
    answer.assert_contract_status();
    assert_eq!(answer.body, json!({ "codeRequired": true }));
    let verification_id: String = query_scalar(
        "SELECT id FROM verification_code WHERE user_id = $1 AND email = $2 AND used_at IS NULL",
    )
    .bind(user_id)
    .bind(new_email)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    emailed_code_capture::latest(&verification_id)
}

/// The path, body and headers of such a change, which covers the Account's own Vault.
pub(super) async fn credential_change(
    app: &ApiTestApp,
    fixture: &AuthAccountFixture,
    change: &str,
) -> (String, serde_json::Value, HeaderMap) {
    let next = build_auth_crypto_fixture("next", "next-pass");
    let mut body = json!({
        "srpSalt": next.srp_salt,
        "srpVerifier": next.srp_verifier,
        "encryptedPrivateKey": next.encrypted_private_key,
        "encryptedVaultKeys": [{ "vaultId": fixture.vault_id, "encryptedVaultKey": own_vault_key(&fixture.vault_id, &fixture.user_id, 1), "vaultKeyVersion": 1 }],
        "kdfParams": current_kdf_params(),
    });
    if change == "recovery" {
        body["recoveryToken"] = json!(begin_recovery(app, &fixture.email).await);
        let label = fixture.user_id.strip_prefix("auth_user_").unwrap();
        body["currentRecoveryKeyProof"] = json!(recovery_key_proof(label));
        body["recoveryKeyProof"] = json!(next.recovery_key_proof);
        body["encryptedMasterKey"] = json!(next.encrypted_master_key);
        body["recoveryKeyHint"] = json!(next.recovery_key_hint);
        body["secretKeyHint"] = json!(next.secret_key_hint);
        return (
            "/api/v1/auth/recovery-sessions/reset-password".to_owned(),
            body,
            unauthenticated_json_headers(),
        );
    }
    if change == "email-changes" {
        body["newEmail"] = json!("next@example.com");
        body["code"] = json!(email_change_code(app, &fixture.user_id, "next@example.com").await);
    }
    if change == "secret-key-rotations" {
        body["secretKeyHint"] = json!(next.secret_key_hint);
    }
    body["proof"] = app.proof(&fixture.user_id).await;
    let session = app.issue_session(&fixture.user_id).await;
    (
        format!("/api/v1/users/me/{change}"),
        body,
        authenticated_json_headers(&session.token),
    )
}

/// A plan holds its owner's own key under the master unlock key of that time. Finalizing it after
/// the change would lock the owner out of the Vault. Each plan is created while the change waits.
#[tokio::test]
async fn a_new_master_unlock_key_ends_the_open_rotation_plans() {
    const PLANS: &str = "INSERT INTO vault_key_rotation_plan (id, vault_id, initiator_user_id, expected_key_version, idle_expires_at, absolute_expires_at, completed_at) SELECT kind || vk.user_id, vk.vault_id, vk.user_id, 1, now() + interval '1 hour', now() + interval '1 day', CASE kind WHEN 'done-' THEN now() END FROM vault_key vk, (VALUES ('open-'), ('done-')) kinds(kind)";
    for change in NEW_MASTER_UNLOCK_KEY {
        with_api_test_app("credential_change_plans", |app| async move {
            let fixture = build_seeded_auth_account_fixture(&app.pool, "plans").await;
            seed_user(&app.pool, "other", "Other", "other@example.com").await;
            seed_vault_key(
                &app.pool,
                "other-key",
                &fixture.vault_id,
                "other",
                "k",
                "admin",
            )
            .await;
            let (path, body, headers) = credential_change(&app, &fixture, change).await;

            let answer = overtaken_by(
                &app.pool,
                PLANS,
                app.api_json(Method::POST, &path, Some(body), headers),
            )
            .await;

            assert_eq!(answer.status, StatusCode::OK, "{change}: {}", answer.body);
            let mut left: Vec<String> =
                query_scalar("SELECT id FROM vault_key_rotation_plan ORDER BY id")
                    .fetch_all(&app.pool)
                    .await
                    .unwrap();
            left.retain(|id| !id.ends_with("other"));
            assert_eq!(left, [format!("done-{}", fixture.user_id)], "{change}");
        })
        .await;
    }
}

/// Another device creates a Vault while the change waits. Its key would be lost with the old master
/// unlock key. The key of a Vault that somebody shared needs no new wrapping.
#[tokio::test]
async fn a_change_that_leaves_an_own_vault_key_behind_is_refused() {
    const CREATED: &str = r#"WITH created AS (INSERT INTO vault (id, name, type, created_by_id) SELECT 'created_vault', 'Created', 'personal', id FROM "user" WHERE id = 'auth_user_covered' RETURNING id, created_by_id) INSERT INTO vault_key (id, vault_id, user_id, encrypted_vault_key, role) SELECT 'created-key', id, created_by_id, '{"version":1}', 'owner' FROM created"#;
    const STATE: &str = r#"SELECT concat_ws(' ', email, srp_verifier, secret_key_hint, encrypted_master_key, encrypted_private_key, (SELECT string_agg(encrypted_vault_key, ' ' ORDER BY vault_id) FROM vault_key WHERE user_id = 'auth_user_covered' AND vault_id != 'created_vault'), (SELECT COUNT(*) FROM session)) FROM "user" WHERE id = 'auth_user_covered'"#;
    for change in NEW_MASTER_UNLOCK_KEY {
        with_api_test_app("credential_change_coverage", |app| async move {
            let fixture = build_seeded_auth_account_fixture(&app.pool, "covered").await;
            seed_user(&app.pool, "other", "Other", "other@example.com").await;
            seed_vault(&app.pool, "shared", "Shared", "personal", "other", None).await;
            seed_vault_key(&app.pool, "shared-key", "shared", &fixture.user_id, "c2hhcmVk", "member").await;
            let (path, mut body, headers) = credential_change(&app, &fixture, change).await;
            let state = || async {
                query_scalar::<_, String>(STATE).fetch_one(&app.pool).await.unwrap()
            };
            let before = state().await;

            let refused = overtaken_by(
                &app.pool,
                CREATED,
                app.api_json(Method::POST, &path, Some(body.clone()), headers.clone()),
            )
            .await;

            refused.assert_contract_status();
            assert_eq!(refused.status, StatusCode::CONFLICT, "{change}: {}", refused.body);
            assert_eq!(refused.body["code"], "VAULT_KEY_SUPERSEDED", "{change}");
            assert_eq!(state().await, before, "{change}");

            body["encryptedVaultKeys"].as_array_mut().unwrap().push(
                json!({ "vaultId": "created_vault", "encryptedVaultKey": own_vault_key("created_vault", &fixture.user_id, 1), "vaultKeyVersion": 1 }),
            );
            let complete = app.api_json_proved(Method::POST, &path, Some(body), headers).await;

            assert_eq!(complete.status, StatusCode::OK, "{change}: {}", complete.body);
            let keys: Vec<String> = query_scalar(
                "SELECT encrypted_vault_key FROM vault_key WHERE user_id = $1 ORDER BY vault_id",
            )
            .bind(&fixture.user_id)
            .fetch_all(&app.pool)
            .await
            .unwrap();
            let vaults = [&*fixture.vault_id, "created_vault"];
            let rewrapped = vaults.map(|vault| own_vault_key(vault, &fixture.user_id, 1));
            assert_eq!(keys[..2], rewrapped, "{change}");
            assert_eq!(keys[2..], ["c2hhcmVk"], "{change}");
        })
        .await;
    }
}

/// Both requests were let in with a Session that the change ahead of them ends.
#[tokio::test]
async fn requests_that_wait_behind_a_credential_change_are_refused() {
    let late_requests = [
        (
            "/api/v1/vaults/late_vault",
            json!({ "name": "Late", "vaultType": "personal", "encryptedVaultKey": own_vault_key("late_vault", "auth_user_waiting", 1), "icon": "lock" }),
        ),
        (
            "/api/v1/users/me/recovery-key",
            json!({ "encryptedMasterKey": "late", "recoveryKeyHint": "R1-LATE", "recoveryKeyProof": "ab".repeat(32) }),
        ),
    ];
    for change in NEW_MASTER_UNLOCK_KEY {
        for (late_path, late_body) in late_requests.clone() {
            with_api_test_app("credential_change_waiting", |app| async move {
                let fixture = build_seeded_auth_account_fixture(&app.pool, "waiting").await;
                let mut late_body = late_body;
                if late_path.ends_with("recovery-key") {
                    late_body["proof"] = app.proof(&fixture.user_id).await;
                }
                let (path, body, headers) = credential_change(&app, &fixture, change).await;
                let mut late_headers =
                    authenticated_json_headers(&app.issue_session(&fixture.user_id).await.token);
                late_headers.insert("idempotency-key", HeaderValue::from_static("create"));
                let barrier = crate::db::events::begin_sync_event_transaction(&app.pool)
                    .await
                    .unwrap();
                // The change queues before the other one is sent, and the lock goes to them in that order.
                let after = |waiting: i64| wait_for_advisory_waiters(&app.pool, waiting);

                let (changed, refused, ()) = tokio::join!(
                    app.api_json(Method::POST, &path, Some(body), headers),
                    async {
                        after(1).await;
                        app.api_json(Method::PUT, late_path, Some(late_body), late_headers)
                            .await
                    },
                    async {
                        after(2).await;
                        barrier.commit().await.unwrap();
                    },
                );

                assert_eq!(changed.status, StatusCode::OK, "{change}: {}", changed.body);
                refused.assert_contract_status();
                assert_eq!(refused.status, StatusCode::UNAUTHORIZED, "{change}: {}", refused.body);
                let left: (i64, i64) = sqlx::query_as(
                    "SELECT (SELECT COUNT(*) FROM vault WHERE id = 'late_vault'), (SELECT COUNT(*) FROM \"user\" WHERE encrypted_master_key = 'late')",
                )
                .fetch_one(&app.pool)
                .await
                .unwrap();
                assert_eq!(left, (0, 0), "{change} {late_path}");
            })
            .await;
        }
    }
}

/// Lets the Account sign in with `build_auth_crypto_fixture` credentials.
async fn store_login_credentials(pool: &PgPool, user_id: &str, crypto: &AuthCryptoFixture) {
    query("UPDATE \"user\" SET srp_salt = $1, srp_verifier = $2 WHERE id = $3")
        .bind(&crypto.srp_salt)
        .bind(&crypto.srp_verifier)
        .bind(user_id)
        .execute(pool)
        .await
        .unwrap();
}

/// The first half of a sign-in. Its answer finishes a sign-in, or proves the password elsewhere.
pub(super) async fn prove_login(
    app: &ApiTestApp,
    email: &str,
    crypto: &AuthCryptoFixture,
) -> (String, serde_json::Value) {
    prove_login_with(app, email, crypto, unauthenticated_json_headers()).await
}

async fn prove_login_with(
    app: &ApiTestApp,
    email: &str,
    crypto: &AuthCryptoFixture,
    headers: HeaderMap,
) -> (String, serde_json::Value) {
    let ephemeral = build_login_ephemeral_fixture();
    let started = app
        .api_json(
            Method::POST,
            "/api/v1/auth/login-attempts",
            Some(json!({ "email": email, "clientPublicKey": ephemeral.public_key, "serverName": TEST_SERVER_NAME })),
            headers,
        )
        .await;
    assert_eq!(started.status, StatusCode::CREATED, "{}", started.body);
    let proof = derive_login_proof(
        &ephemeral,
        started.body["salt"].as_str().unwrap(),
        started.body["serverPublicKey"].as_str().unwrap(),
        &crypto.auth_password,
    );
    (
        started.body["attemptId"].as_str().unwrap().to_owned(),
        json!({ "clientPublicKey": ephemeral.public_key, "clientProof": proof }),
    )
}

/// The change has replaced the credentials and has not committed yet, so the proof with the old ones
/// still counts when the sign-in checks it.
#[tokio::test]
async fn a_sign_in_that_overlaps_a_credential_change_gets_no_session() {
    for change in NEW_MASTER_UNLOCK_KEY {
        with_api_test_app("sign_in_overlaps_change", |app| async move {
            let fixture = build_seeded_auth_account_fixture(&app.pool, "overlap").await;
            let old = build_auth_crypto_fixture("overlap-old", "old-pass");
            store_login_credentials(&app.pool, &fixture.user_id, &old).await;
            for statement in [
                "CREATE FUNCTION test_hold_change() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock(hashtext('test-hold-change')); RETURN NEW; END $$",
                "CREATE TRIGGER test_hold_change BEFORE UPDATE ON vault_key FOR EACH ROW EXECUTE FUNCTION test_hold_change()",
            ] {
                query(statement).execute(&app.pool).await.unwrap();
            }
            let mut barrier = app.pool.begin().await.unwrap();
            query("SELECT pg_advisory_xact_lock(hashtext('test-hold-change'))")
                .execute(&mut *barrier)
                .await
                .unwrap();
            let (path, body, headers) = credential_change(&app, &fixture, change).await;
            let (attempt, proof) = prove_login(&app, &fixture.email, &old).await;
            let mut other_device = unauthenticated_json_headers();
            other_device.insert("bittery-client-id", HeaderValue::from_static("other-device"));
            let answered = std::cell::Cell::new(false);

            let (changed, signed_in, ()) = tokio::join!(
                app.api_json(Method::POST, &path, Some(body), headers),
                async {
                    wait_for_advisory_waiters(&app.pool, 1).await;
                    let answer = app
                        .api_json(
                            Method::POST,
                            &format!("/api/v1/auth/login-attempts/{attempt}/finish"),
                            Some(proof),
                            other_device,
                        )
                        .await;
                    answered.set(true);
                    answer
                },
                async {
                    // The change goes on once the sign-in has answered or waits for it.
                    let mut blocked = 0_i64;
                    for _ in 0..500 {
                        if answered.get() || blocked == 2 {
                            break;
                        }
                        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                        blocked = query_scalar("SELECT COUNT(*) FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock'")
                            .fetch_one(&app.pool)
                            .await
                            .unwrap();
                    }
                    barrier.commit().await.unwrap();
                },
            );

            assert_eq!(changed.status, StatusCode::OK, "{change}: {}", changed.body);
            let sessions: Vec<String> = query_scalar(
                "SELECT client_id FROM session WHERE client_id = 'other-device'",
            )
            .fetch_all(&app.pool)
            .await
            .unwrap();
            assert!(sessions.is_empty(), "{change}");
            signed_in.assert_contract_status();
            assert_eq!(signed_in.status, StatusCode::UNAUTHORIZED, "{change}: {}", signed_in.body);
        })
        .await;
    }
}

/// The other order: the sign-in has checked the credentials, and the change waits for its Session.
#[tokio::test]
async fn a_credential_change_ends_the_session_of_a_sign_in_ahead_of_it() {
    for change in NEW_MASTER_UNLOCK_KEY {
        with_api_test_app("sign_in_ahead_of_change", |app| async move {
            let fixture = build_seeded_auth_account_fixture(&app.pool, "ahead").await;
            let (path, body, headers) = credential_change(&app, &fixture, change).await;
            let mut sign_in = app.pool.begin().await.unwrap();
            query("SELECT 1 FROM \"user\" WHERE id = $1 FOR SHARE")
                .bind(&fixture.user_id)
                .execute(&mut *sign_in)
                .await
                .unwrap();

            let (changed, ()) = tokio::join!(
                app.api_json(Method::POST, &path, Some(body), headers),
                async {
                    let mut waits = false;
                    for _ in 0..500 {
                        waits = query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock')")
                            .fetch_one(&app.pool)
                            .await
                            .unwrap();
                        if waits {
                            break;
                        }
                        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                    }
                    assert!(waits, "{change} should wait for the sign-in");
                    query("INSERT INTO session (id, token_hash, user_id, expires_at, created_at, last_active_at) VALUES ('ahead', 'ahead', $1, now() + interval '1 day', now(), now())")
                        .bind(&fixture.user_id)
                        .execute(&mut *sign_in)
                        .await
                        .unwrap();
                    sign_in.commit().await.unwrap();
                },
            );

            assert_eq!(changed.status, StatusCode::OK, "{change}: {}", changed.body);
            let survives: bool =
                query_scalar("SELECT EXISTS(SELECT 1 FROM session WHERE id = 'ahead')")
                    .fetch_one(&app.pool)
                    .await
                    .unwrap();
            assert!(!survives, "{change}");
        })
        .await;
    }
}

#[tokio::test]
async fn whatever_ends_a_session_closes_its_live_connection_at_once() {
    let ends = ["account-deletion", "sign-in-of-the-same-tab"];
    for end in NEW_MASTER_UNLOCK_KEY.into_iter().chain(ends) {
        with_api_test_app("live_connection_ends", |app| async move {
            let fixture = build_seeded_auth_account_fixture(&app.pool, "live").await;
            let crypto = build_auth_crypto_fixture("live-old", "old-pass");
            store_login_credentials(&app.pool, &fixture.user_id, &crypto).await;
            let mut live = LiveTab::open(&app, &fixture.user_id, "1").await;
            let (method, path, body, headers) = match end {
                "account-deletion" => {
                    let mut headers = authenticated_json_headers(&live.token);
                    let request_id = "4a1f3c52-9d1e-4f0a-8a55-0d6f8f1f7f10";
                    headers.insert("idempotency-key", HeaderValue::from_static(request_id));
                    let proof = app.proof(&fixture.user_id).await;
                    let body = json!({ "confirmEmail": fixture.email, "proof": proof });
                    (Method::DELETE, "/api/v1/users/me".to_owned(), body, headers)
                }
                "sign-in-of-the-same-tab" => {
                    let (attempt, proof) = prove_login(&app, &fixture.email, &crypto).await;
                    let mut headers = unauthenticated_json_headers();
                    for (name, value) in [
                        ("bittery-client-id", "browser"),
                        ("bittery-client-platform", "web"),
                        ("bittery-client-tab", "1"),
                    ] {
                        headers.insert(name, HeaderValue::from_static(value));
                    }
                    let path = format!("/api/v1/auth/login-attempts/{attempt}/finish");
                    (Method::POST, path, proof, headers)
                }
                change => {
                    let (path, body, headers) = credential_change(&app, &fixture, change).await;
                    (Method::POST, path, body, headers)
                }
            };

            let answer = app.api_json(method, &path, Some(body), headers).await;

            assert_eq!(answer.status, StatusCode::OK, "{end}: {}", answer.body);
            live.is_closed_by_the_server().await;
        })
        .await;
    }
}

/// Renewing needs no password, so no tab may get past a change of the credentials with it. The renewal
/// comes while the change ends the Sessions, or right before that.
#[tokio::test]
async fn a_credential_change_ends_the_sessions_of_every_tab_also_while_they_renew() {
    const TABS: [&str; 2] = ["1", "2"];
    for (change, renewed_first) in NEW_MASTER_UNLOCK_KEY
        .into_iter()
        .flat_map(|change| [(change, false), (change, true)])
    {
        with_api_test_app("tabs_renew_during_change", |app| async move {
            let fixture = build_seeded_auth_account_fixture(&app.pool, "tabs").await;
            let crypto = build_auth_crypto_fixture("tabs-old", "old-pass");
            store_login_credentials(&app.pool, &fixture.user_id, &crypto).await;
            let mut tokens = Vec::new();
            for tab in TABS {
                let (attempt, proof) = prove_login(&app, &fixture.email, &crypto).await;
                let mut headers = unauthenticated_json_headers();
                for (name, value) in [
                    ("bittery-client-id", "browser"),
                    ("bittery-client-platform", "web"),
                    ("bittery-client-tab", tab),
                ] {
                    headers.insert(name, HeaderValue::from_static(value));
                }
                let path = format!("/api/v1/auth/login-attempts/{attempt}/finish");
                let signed_in = app.api_json(Method::POST, &path, Some(proof), headers).await;
                assert_eq!(signed_in.status, StatusCode::OK, "{}", signed_in.body);
                tokens.push(signed_in.body["token"].as_str().unwrap().to_owned());
            }
            let left = || async {
                query_scalar::<_, i64>("SELECT COUNT(*) FROM session WHERE client_id = 'browser'")
                    .fetch_one(&app.pool)
                    .await
                    .unwrap()
            };
            assert_eq!(left().await, 2);

            // Whoever comes first stops while it holds the Sessions.
            let hold = if renewed_first {
                "CREATE TRIGGER test_hold BEFORE UPDATE ON session FOR EACH ROW WHEN (OLD.token_hash IS DISTINCT FROM NEW.token_hash) EXECUTE FUNCTION test_hold()"
            } else {
                "CREATE TRIGGER test_hold BEFORE UPDATE ON vault_key FOR EACH ROW EXECUTE FUNCTION test_hold()"
            };
            for statement in [
                "CREATE FUNCTION test_hold() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock_shared(hashtext('test-hold')); RETURN NEW; END $$",
                hold,
            ] {
                query(statement).execute(&app.pool).await.unwrap();
            }
            let mut barrier = app.pool.begin().await.unwrap();
            query("SELECT pg_advisory_xact_lock(hashtext('test-hold'))")
                .execute(&mut *barrier)
                .await
                .unwrap();
            let (path, body, headers) = credential_change(&app, &fixture, change).await;
            let first = if renewed_first { 2 } else { 1 };
            let answered = std::cell::Cell::new(0_i64);
            let renew = |token: String| {
                let (app, answered) = (&app, &answered);
                async move {
                    if !renewed_first {
                        wait_for_advisory_waiters(&app.pool, first).await;
                    }
                    let answer = app
                        .api_json(
                            Method::POST,
                            "/api/v1/sessions/current/refresh",
                            None,
                            authenticated_json_headers(&token),
                        )
                        .await;
                    answered.set(answered.get() + 1);
                    answer
                }
            };

            let (changed, one, two, ()) = tokio::join!(
                async {
                    if renewed_first {
                        wait_for_advisory_waiters(&app.pool, first).await;
                    }
                    app.api_json(Method::POST, &path, Some(body), headers).await
                },
                renew(tokens[0].clone()),
                renew(tokens[1].clone()),
                async {
                    // A recovery ends the Sessions last, so nothing holds up the renewals ahead of that.
                    let mut overlapping = 0_i64;
                    for _ in 0..500 {
                        let blocked: i64 = query_scalar("SELECT COUNT(*) FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock'")
                            .fetch_one(&app.pool)
                            .await
                            .unwrap();
                        overlapping = blocked + answered.get();
                        if overlapping == 3 {
                            break;
                        }
                        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                    }
                    assert_eq!(overlapping, 3, "{change}: the change and both renewals overlap");
                    barrier.commit().await.unwrap();
                },
            );

            assert_eq!(changed.status, StatusCode::OK, "{change}: {}", changed.body);
            assert_eq!(left().await, 0, "{change}, renewed first: {renewed_first}");
            for renewed in [one, two] {
                renewed.assert_contract_status();
                if let Some(token) = renewed.body["token"].as_str() {
                    tokens.push(token.to_owned());
                }
            }
            for token in &tokens {
                let answer = app
                    .api_json(
                        Method::POST,
                        "/api/v1/sessions/current/refresh",
                        None,
                        authenticated_json_headers(token),
                    )
                    .await;
                assert_eq!(answer.status, StatusCode::UNAUTHORIZED, "{change}");
            }
        })
        .await;
    }
}

#[tokio::test]
async fn travel_mode_also_counts_for_a_new_device_and_ends_only_with_the_password() {
    with_api_test_app("travel_mode_overtaken_proof", |app| async move {
        let fixture = build_seeded_auth_account_fixture(&app.pool, "travel").await;
        let crypto = build_auth_crypto_fixture("travel", "old-pass");
        store_login_credentials(&app.pool, &fixture.user_id, &crypto).await;
        let session = app.issue_session(&fixture.user_id).await;
        let headers = authenticated_json_headers(&session.token);
        let enabled = app
            .api_json(
                Method::POST,
                "/api/v1/travel-mode/enable",
                Some(json!({ "stayingVaultIds": [] })),
                headers.clone(),
            )
            .await;
        assert_eq!(enabled.status, StatusCode::OK, "{}", enabled.body);
        let elsewhere = finish_login_ok(&app, &fixture.email, &crypto).await;
        assert!(!elsewhere.to_string().contains(&fixture.vault_id));
        let disable = |attempt: String, mut proof: serde_json::Value| {
            proof["attemptId"] = json!(attempt);
            app.api_json(
                Method::POST,
                "/api/v1/travel-mode/disable",
                Some(proof),
                headers.clone(),
            )
        };
        let is_enabled = || async {
            query_scalar::<_, bool>("SELECT EXISTS (SELECT 1 FROM user_travel_mode)")
                .fetch_one(&app.pool)
                .await
                .unwrap()
        };

        let (attempt, proof) = prove_login(&app, &fixture.email, &crypto).await;
        let refused = overtaken_by(
            &app.pool,
            "UPDATE \"user\" SET srp_verifier = 'replaced'",
            disable(attempt, proof),
        )
        .await;

        refused.assert_contract_status();
        assert_eq!(refused.status, StatusCode::UNAUTHORIZED, "{}", refused.body);
        assert!(is_enabled().await);

        store_login_credentials(&app.pool, &fixture.user_id, &crypto).await;
        let (attempt, proof) = prove_login(&app, &fixture.email, &crypto).await;
        let accepted = disable(attempt, proof).await;
        assert_eq!(accepted.status, StatusCode::OK, "{}", accepted.body);
        assert!(!is_enabled().await);
    })
    .await;
}

#[tokio::test]
async fn change_password_rolls_back_credentials_and_vault_keys_after_late_failure() {
    with_api_test_app("change_password_kdf_rollback", |app| async move {
        let original = build_auth_crypto_fixture("kdf-rollback-orig", "orig-pass");
        insert_login_user(
            &app.pool,
            "kdf_rollback_user",
            "kdf-rollback@example.com",
            &original
        )
        .await;
        seed_vault(
            &app.pool,
            "kdf_rollback_vault",
            "Rollback Vault",
            "personal",
            "kdf_rollback_user",
            None,
        )
        .await;
        seed_vault_key(
            &app.pool,
            "kdf_rollback_key",
            "kdf_rollback_vault",
            "kdf_rollback_user",
            "original-vault-key",
            "owner",
        )
        .await;
        query(
            "CREATE FUNCTION fail_kdf_vault_update() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'injected late failure'; END $$",
        )
        .execute(&app.pool)
        .await
        .expect("failure function should install");
        query(
            "CREATE TRIGGER fail_kdf_vault_update BEFORE UPDATE ON vault_key FOR EACH ROW EXECUTE FUNCTION fail_kdf_vault_update()",
        )
        .execute(&app.pool)
        .await
        .expect("failure trigger should install");

        let before = sqlx::query_as::<_, (String, String, String)>(
            "SELECT srp_salt, srp_verifier, encrypted_private_key FROM \"user\" WHERE id = $1",
        )
        .bind("kdf_rollback_user")
        .fetch_one(&app.pool)
        .await
        .expect("credentials should load");
        let session = app.issue_session("kdf_rollback_user").await;
        let next = build_auth_crypto_fixture("kdf-rollback-next", "next-pass");
        let response = app
            .api_json_proved(Method::POST, "/api/v1/users/me/password-changes", Some(json!({
                    "srpSalt": next.srp_salt,
                    "srpVerifier": next.srp_verifier,
                    "encryptedPrivateKey": next.encrypted_private_key,
                    "encryptedVaultKeys": [{
                        "vaultId": "kdf_rollback_vault",
                        "encryptedVaultKey": own_vault_key("kdf_rollback_vault", "kdf_rollback_user", 1), "vaultKeyVersion": 1,
                    }],
                    "kdfParams": current_kdf_params(),
                })), authenticated_json_headers(&session.token))
            .await;
        assert_problem(
            &response.body,
            "INTERNAL_ERROR",
            "The server could not complete the request.",
        );

        let after = sqlx::query_as::<_, (String, String, String)>(
            "SELECT srp_salt, srp_verifier, encrypted_private_key FROM \"user\" WHERE id = $1",
        )
        .bind("kdf_rollback_user")
        .fetch_one(&app.pool)
        .await
        .expect("credentials should reload");
        assert_eq!(after, before);
        let vault_key = query_scalar::<_, String>(
            "SELECT encrypted_vault_key FROM vault_key WHERE id = 'kdf_rollback_key'",
        )
        .fetch_one(&app.pool)
        .await
        .expect("vault key should reload");
        assert_eq!(vault_key, "original-vault-key");
    })
    .await;
}

/// The computer that somebody sits at has the same name for everybody, so a program there could pass a sign-in on.
#[tokio::test]
async fn a_server_elsewhere_takes_no_sign_in_for_this_computer() {
    with_api_test_app("sign_in_for_localhost", |app| async move {
        let (person, _) = seed_sign_in(&app, "sign_in_for_localhost").await;
        let ephemeral = bittery_crypto_core::SrpClient::default().generate_ephemeral();
        let start = json!({ "email": person.email, "clientPublicKey": ephemeral.public, "serverName": "origin:http://localhost:9999" });
        let path = "/api/v1/auth/login-attempts";
        let answer = app.api_json(Method::POST, path, Some(start), headers_with_ip("203.0.113.10")).await;
        assert_eq!(answer.status, StatusCode::FORBIDDEN);
        assert_eq!(answer.body["code"], "SERVER_NAME_UNKNOWN");
    })
    .await;
}

/// Everybody in an office may share one address, and so may everybody behind a proxy.
#[tokio::test]
async fn a_neighbour_does_not_keep_a_signed_in_device_from_unlocking() {
    let few = &[("RATE_LIMIT_LOGIN_IP", "2")];
    with_rate_limit_test_app("neighbour", few, |app| async move {
        let (person, crypto) = seed_sign_in(&app, "neighbour").await;
        let own = app.issue_session(&person.user_id).await.token;
        let home = "198.51.100.7";
        for index in 0..25 {
            let email = format!("nobody-{index}@example.com");
            try_sign_in(&app, &email, home, WRONG_PROOF).await;
        }
        let mut headers = headers_with_ip(home);
        headers.insert(AUTHORIZATION, format!("Bearer {own}").parse().unwrap());
        let (attempt, proof) =
            prove_login_with(&app, &person.email, &crypto, headers.clone()).await;
        let path = format!("/api/v1/auth/login-attempts/{attempt}/finish");
        let answer = app
            .api_json(Method::POST, &path, Some(proof), headers)
            .await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    })
    .await;
}
