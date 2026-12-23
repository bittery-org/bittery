use axum::{
    body::Body,
    http::{
        header::{AUTHORIZATION, CONTENT_TYPE},
        HeaderMap, HeaderValue, Method, Request, StatusCode,
    },
};
use bittery_crypto_core::srp6a::SrpClient;
use serde_json::json;
use sqlx::{query, query_scalar, AssertSqlSafe, PgPool};
use std::future::Future;

use super::account_deletion::account_deletion_credential_proof_for_test;
use super::{
    deterministic_fake_hint, header_value, normalize_email, normalize_signup_plan,
    parse_bearer_token, parse_pending_vault_keys, plan_member_limit, signup_team_name,
    validate_hex_string, validate_login_attempt_id, validate_resource_id, validate_token,
};
use crate::db::enums::{BillingPlan, TeamType};
use crate::domains::auth::email::emailed_code_capture;
use crate::test_support::{
    assign_user_to_team, authenticated_json_headers, install_account_deletion_after_decision_hook,
    install_account_deletion_before_commit_hook, overtaken_by, seed_team, seed_user, seed_vault,
    seed_vault_key, wait_for_advisory_waiters, with_api_test_app, with_api_test_app_state,
    with_raw_test_db, with_test_config, ApiTestApp,
};
use crate::{db::events::hash_token, domains::sessions::service::now_utc};
use time::{Duration, OffsetDateTime};

const TEST_SRP_ITERATIONS: u32 = 1_000;
/// The server policy floor. Client-submitted KDF params (signup + credential
/// mutations) must meet this, so test payloads submit it even though the SRP
/// verifier itself is derived cheaply at [`TEST_SRP_ITERATIONS`]. The two are
/// decoupled: `kdf_iterations` is metadata the server stores/echoes and does not
/// affect SRP verification.
const CURRENT_KDF_ITERATIONS: u32 = 600_000;

fn account_deletion_headers(token: &str, request_id: &'static str) -> HeaderMap {
    let mut headers = authenticated_json_headers(token);
    headers.insert("idempotency-key", request_id.parse().unwrap());
    headers
}

fn floor_kdf_params_json() -> serde_json::Value {
    kdf_params_json(CURRENT_KDF_ITERATIONS)
}

fn kdf_params_json(iterations: u32) -> serde_json::Value {
    json!({
        "schemaVersion": 1,
        "algorithm": "pbkdf2-sha256",
        "iterations": iterations,
    })
}

#[derive(Clone)]
struct AuthCryptoFixture {
    auth_password: String,
    srp_salt: String,
    srp_verifier: String,
    secret_key_hint: String,
    public_key: String,
    encrypted_private_key: String,
    encrypted_master_key: String,
    recovery_key_hint: String,
    encrypted_vault_key: String,
}

struct AuthAccountFixture {
    user_id: String,
    email: String,
    vault_id: String,
}

struct AuthInvitationFixture {
    team_vault_id: String,
    invitation_token: String,
    invited_email: String,
}

struct LoginEphemeralFixture {
    public_key: String,
    secret: String,
}

#[tokio::test]
async fn auth_public_signup_login_and_logout_flow() {
    with_default_cloud_auth_config(async {
        with_api_test_app(
            "auth_public_signup_login_and_logout_flow",
            |app| async move {
                let email = "MixedCase.Auth@example.com";
                let normalized_email = normalize_email(email);
                let crypto = build_auth_crypto_fixture("public-signup", "signup-password-123");

                let registration = app
                    .api_json(Method::GET, "/api/meta", None, unauthenticated_json_headers())
                    .await;
                registration.assert_contract_status();
                assert_eq!(registration.body["registration"]["mode"], json!("cloud"));
                assert_eq!(
                    registration.body["registration"]["allowPublicSignup"],
                    json!(true)
                );
                assert_eq!(
                    registration.body["registration"]["requiresEmailVerification"],
                    json!(true)
                );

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

                let request_verification = app
                    .api_json(Method::POST, "/api/v1/auth/signup-verifications", Some(json!({ "email": email, "invitationToken": null })), unauthenticated_json_headers())
                    .await;
                request_verification.assert_contract_status();
                assert_eq!(request_verification.body["success"], json!(true));

                let code = latest_signup_verification_code(&app.pool, email, None).await;

                let wrong_code = app
                    .api_json(Method::POST, "/api/v1/auth/signup-verifications/verify", Some(json!({ "email": email, "code": "000000", "invitationToken": null })), unauthenticated_json_headers())
                    .await;
                wrong_code.assert_contract_status();
                assert_eq!(wrong_code.body["success"], json!(false));
                assert_eq!(wrong_code.body["signupVerificationToken"], json!(null));

                let verify = app
                    .api_json(Method::POST, "/api/v1/auth/signup-verifications/verify", Some(json!({ "email": email, "code": code, "invitationToken": null })), unauthenticated_json_headers())
                    .await;
                verify.assert_contract_status();
                assert_eq!(verify.body["success"], json!(true));
                let signup_verification_token = verify.body["signupVerificationToken"]
                    .as_str()
                    .expect("signup verification token should be returned")
                    .to_string();

                let signup = app
                    .api_json(Method::POST, "/api/v1/auth/signups", Some(json!({
                            "email": email,
                            "signupVerificationToken": signup_verification_token,
                            "name": "Auth Public User",
                            "plan": "personal",
                            "organizationName": null,
                            "secretKeyHint": crypto.secret_key_hint,
                            "srpSalt": crypto.srp_salt,
                            "srpVerifier": crypto.srp_verifier,
                            "publicKey": crypto.public_key,
                            "encryptedPrivateKey": crypto.encrypted_private_key,
                            "encryptedMasterKey": crypto.encrypted_master_key,
                            "recoveryKeyHint": crypto.recovery_key_hint,
                            "encryptedVaultKey": crypto.encrypted_vault_key,
                            "kdfParams": floor_kdf_params_json(),
                        })), unauthenticated_json_headers())
                    .await;
                signup.assert_contract_status();
                assert_eq!(signup.body["success"], json!(true));
                assert_eq!(signup.body["user"]["email"], json!(normalized_email));
                assert_eq!(signup.body["user"]["teamType"], json!("personal"));
                let signup_token = signup.body["token"]
                    .as_str()
                    .expect("signup token should exist")
                    .to_string();

                let me = app
                    .api_json(Method::GET, "/api/v1/users/me", None, authenticated_json_headers(&signup_token))
                    .await;
                me.assert_contract_status();
                assert_eq!(me.body["email"], json!(normalized_email));
                assert_eq!(me.body["hasRecoveryKey"], json!(true));

                let existing_email = app
                    .api_json(Method::POST, "/api/v1/auth/email-checks", Some(json!({ "email": normalized_email })), unauthenticated_json_headers())
                    .await;
                existing_email.assert_contract_status();
                assert_eq!(
                    existing_email.body["secretKeyHint"],
                    json!(crypto.secret_key_hint),
                );

                let malformed_start = app
                    .api_json(Method::POST, "/api/v1/auth/login-attempts", Some(json!({ "email": normalized_email, "clientPublicKey": "not-hex" })), unauthenticated_json_headers())
                    .await;
                malformed_start.assert_contract_status();
                assert_handler_error(
                    &malformed_start.body,
                    "BAD_REQUEST",
                    "Invalid client public key",
                );

                let ephemeral = build_login_ephemeral_fixture();
                let start_login = app
					.api_json(Method::POST, "/api/v1/auth/login-attempts", Some(json!({ "email": normalized_email, "clientPublicKey": ephemeral.public_key })), unauthenticated_json_headers())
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
                    &crypto.auth_password,
                    TEST_SRP_ITERATIONS,
                );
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
    })
    .await;
}

#[tokio::test]
async fn auth_cloud_public_signup_can_be_disabled_for_beta() {
    with_default_cloud_auth_config(async {
        with_api_test_app_state(
            "auth_cloud_public_signup_disabled",
            |state| with_test_config(state, &[("BITTERY_CLOUD_PUBLIC_SIGNUP", "false")]),
            |app| async move {
                let registration = app
                    .api_json(
                        Method::GET,
                        "/api/meta",
                        None,
                        unauthenticated_json_headers(),
                    )
                    .await;
                registration.assert_contract_status();
                assert_eq!(registration.body["registration"]["mode"], json!("cloud"));
                assert_eq!(
                    registration.body["registration"]["allowPublicSignup"],
                    json!(false)
                );
                assert_eq!(
                    registration.body["registration"]["reason"],
                    json!("cloud_beta_invite_only")
                );

                let email = "beta-disabled@example.com";
                let crypto = build_auth_crypto_fixture("beta-disabled", "signup-password-123");
                let signup_verification_token =
                    issue_signup_verification_token(&app, email, None).await;
                let signup = app
                    .api_json(
                        Method::POST,
                        "/api/v1/auth/signups",
                        Some(json!({
                            "email": email,
                            "signupVerificationToken": signup_verification_token,
                            "name": "Beta Disabled User",
                            "plan": "free",
                            "organizationName": null,
                            "secretKeyHint": crypto.secret_key_hint,
                            "srpSalt": crypto.srp_salt,
                            "srpVerifier": crypto.srp_verifier,
                            "publicKey": crypto.public_key,
                            "encryptedPrivateKey": crypto.encrypted_private_key,
                            "encryptedMasterKey": crypto.encrypted_master_key,
                            "recoveryKeyHint": crypto.recovery_key_hint,
                            "encryptedVaultKey": crypto.encrypted_vault_key,
                                "kdfParams": floor_kdf_params_json(),
                        })),
                        unauthenticated_json_headers(),
                    )
                    .await;
                signup.assert_contract_status();
                assert_handler_error(
                &signup.body,
                "FORBIDDEN",
                "Hosted beta signup is invite-only. Join the waitlist or ask for an invite link.",
            );
            },
        )
        .await;
    })
    .await;
}

#[tokio::test]
async fn auth_cloud_invitation_signup_still_works_when_public_signup_disabled() {
    with_default_cloud_auth_config(async {
        with_api_test_app_state(
            "auth_invitation_signup_public_disabled",
            |state| with_test_config(state, &[("BITTERY_CLOUD_PUBLIC_SIGNUP", "false")]),
            |app| async move {
                let fixture = build_auth_invitation_fixture(&app.pool, "beta_disabled").await;
                let crypto = build_auth_crypto_fixture("beta-invite", "invite-success-pass");
                let signup_verification_token = issue_signup_verification_token(
                    &app,
                    &fixture.invited_email,
                    Some(&fixture.invitation_token),
                )
                .await;

                let signup = app
                    .api_json(
                        Method::POST,
                        "/api/v1/auth/signups",
                        Some(json!({
                            "invitationToken": fixture.invitation_token,
                            "email": fixture.invited_email,
                            "signupVerificationToken": signup_verification_token,
                            "name": "Invited Beta User",
                            "secretKeyHint": crypto.secret_key_hint,
                            "srpSalt": crypto.srp_salt,
                            "srpVerifier": crypto.srp_verifier,
                            "publicKey": crypto.public_key,
                            "encryptedPrivateKey": crypto.encrypted_private_key,
                            "encryptedMasterKey": crypto.encrypted_master_key,
                            "recoveryKeyHint": crypto.recovery_key_hint,
                            "encryptedVaultKey": crypto.encrypted_vault_key,
                                "kdfParams": floor_kdf_params_json(),
                        })),
                        unauthenticated_json_headers(),
                    )
                    .await;
                signup.assert_contract_status();
            },
        )
        .await;
    })
    .await;
}

#[tokio::test]
async fn auth_protected_handlers_require_authentication() {
    with_api_test_app("auth_protected_handlers_require_authentication", |app| async move {
			let protected_calls = vec![
				(Method::GET, "/api/v1/users/me", None),
				(Method::POST, "/api/v1/users/me/email-changes", Some(json!({ "newEmail": "new@example.com", "srpSalt": "aa", "srpVerifier": "bb", "encryptedPrivateKey": "cipher", "encryptedVaultKeys": [], "kdfParams": floor_kdf_params_json() }))),
				(Method::POST, "/api/v1/users/me/password-changes", Some(json!({ "srpSalt": "aa", "srpVerifier": "bb", "encryptedPrivateKey": "cipher", "encryptedVaultKeys": [], "kdfParams": floor_kdf_params_json() }))),
				(Method::POST, "/api/v1/users/me/secret-key-rotations", Some(json!({ "secretKeyHint": "SK1-TEST", "srpSalt": "aa", "srpVerifier": "bb", "encryptedPrivateKey": "cipher", "encryptedVaultKeys": [], "kdfParams": floor_kdf_params_json() }))),
				(Method::PUT, "/api/v1/users/me/recovery-key", Some(json!({ "encryptedMasterKey": "master", "recoveryKeyHint": "hint" }))),
				(Method::DELETE, "/api/v1/users/me", Some(json!({ "confirmEmail": "user@example.com" }))),
				(Method::GET, "/api/v1/sessions", None),
				(Method::DELETE, "/api/v1/sessions/session_target_01", None),
				(Method::PATCH, "/api/v1/sessions/session_target_01", Some(json!({ "deviceName": "Laptop" }))),
				(Method::POST, "/api/v1/sessions/current/refresh", None),
			];

			for (method, path, payload) in protected_calls {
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
async fn auth_self_hosted_registration_requires_bootstrap_invite() {
    with_api_test_app_state(
        "auth_self_hosted_registration_requires_bootstrap_invite",
        |state| with_test_config(state, &[("BITTERY_MODE", "self-hosted")]),
        |app| async move {
            seed_user(
                &app.pool,
                "bootstrap_user_seed",
                "Bootstrap User",
                "bootstrap@example.com",
            )
            .await;

            let registration = app
                .api_json(
                    Method::GET,
                    "/api/meta",
                    None,
                    unauthenticated_json_headers(),
                )
                .await;
            registration.assert_contract_status();
            assert_eq!(
                registration.body["registration"]["mode"],
                json!("self-hosted")
            );
            assert_eq!(
                registration.body["registration"]["allowPublicSignup"],
                json!(false)
            );
            assert_eq!(
                registration.body["registration"]["reason"],
                json!("invite_only_after_bootstrap")
            );
            assert_eq!(
                registration.body["registration"]["requiresEmailVerification"],
                json!(false)
            );

            let verification = app
                .api_json(
                    Method::POST,
                    "/api/v1/auth/signup-verifications",
                    Some(json!({ "email": "new-user@example.com", "invitationToken": null })),
                    unauthenticated_json_headers(),
                )
                .await;
            verification.assert_contract_status();
            assert_handler_error(
                &verification.body,
                "FORBIDDEN",
                "Public registration is disabled. Ask an admin for an invite link.",
            );
        },
    )
    .await;
}

#[tokio::test]
async fn auth_self_hosted_bootstrap_signup_skips_email_verification() {
    with_api_test_app_state(
        "auth_self_hosted_bootstrap_signup_skips_email_verification",
        |state| {
            with_test_config(
                state,
                &[
                    ("BITTERY_MODE", "self-hosted"),
                    ("BITTERY_ENABLE_DEV_AUTH_STUBS", "false"),
                    ("NODE_ENV", "production"),
                    ("DATABASE_MAX_CONNECTIONS", "5"),
                ],
            )
        },
        |app| async move {
            let email = "admin@example.com";
            let crypto = build_auth_crypto_fixture("self-hosted-admin", "bootstrap-password");

            let registration = app
                .api_json(
                    Method::GET,
                    "/api/meta",
                    None,
                    unauthenticated_json_headers(),
                )
                .await;
            registration.assert_contract_status();
            assert_eq!(
                registration.body["registration"]["requiresEmailVerification"],
                json!(false)
            );
            assert_eq!(
                registration.body["registration"]["allowPublicSignup"],
                json!(true)
            );

            let request_verification = app
                .api_json(
                    Method::POST,
                    "/api/v1/auth/signup-verifications",
                    Some(json!({ "email": email, "invitationToken": null })),
                    unauthenticated_json_headers(),
                )
                .await;
            request_verification.assert_contract_status();
            assert_eq!(request_verification.body["success"], json!(true));

            let signup = app
                .api_json(
                    Method::POST,
                    "/api/v1/auth/signups",
                    Some(json!({
                        "email": email,
                        "signupVerificationToken": "",
                        "name": "Self-Hosted Admin",
                        "plan": null,
                        "organizationName": null,
                        "secretKeyHint": crypto.secret_key_hint,
                        "srpSalt": crypto.srp_salt,
                        "srpVerifier": crypto.srp_verifier,
                        "publicKey": crypto.public_key,
                        "encryptedPrivateKey": crypto.encrypted_private_key,
                        "encryptedMasterKey": crypto.encrypted_master_key,
                        "recoveryKeyHint": crypto.recovery_key_hint,
                        "encryptedVaultKey": crypto.encrypted_vault_key,
                            "kdfParams": floor_kdf_params_json(),
                    })),
                    unauthenticated_json_headers(),
                )
                .await;
            signup.assert_contract_status();
            assert_eq!(signup.body["success"], json!(true));
            assert_eq!(signup.body["user"]["email"], json!(normalize_email(email)));
        },
    )
    .await;
}

#[tokio::test]
async fn auth_invited_signup_handles_missing_and_valid_invitations() {
    with_default_cloud_auth_config(async {
        with_api_test_app(
            "auth_invited_signup_handles_missing_and_valid_invitations",
            |app| async move {
                let fixture = build_auth_invitation_fixture(&app.pool, "signup").await;
                let missing_crypto =
                    build_auth_crypto_fixture("invitation-missing", "invite-missing-pass");

                let missing = app
                    .api_json(
                        Method::POST,
                        "/api/v1/auth/signups",
                        Some(json!({
                            "invitationToken": build_valid_token("missing_invite"),
                            "email": fixture.invited_email,
                            "signupVerificationToken": "invalid-token",
                            "name": "Invited User",
                            "secretKeyHint": missing_crypto.secret_key_hint,
                            "srpSalt": missing_crypto.srp_salt,
                            "srpVerifier": missing_crypto.srp_verifier,
                            "publicKey": missing_crypto.public_key,
                            "encryptedPrivateKey": missing_crypto.encrypted_private_key,
                            "encryptedMasterKey": missing_crypto.encrypted_master_key,
                            "recoveryKeyHint": missing_crypto.recovery_key_hint,
                            "encryptedVaultKey": missing_crypto.encrypted_vault_key,
                            "kdfParams": floor_kdf_params_json(),
                        })),
                        unauthenticated_json_headers(),
                    )
                    .await;
                missing.assert_contract_status();
                assert_handler_error(
                    &missing.body,
                    "NOT_FOUND",
                    "Invitation not found or already used",
                );

                let signup_verification_token = issue_signup_verification_token(
                    &app,
                    &fixture.invited_email,
                    Some(&fixture.invitation_token),
                )
                .await;
                let crypto = build_auth_crypto_fixture("invitation-success", "invite-success-pass");

                let signup = app
                    .api_json(
                        Method::POST,
                        "/api/v1/auth/signups",
                        Some(json!({
                            "invitationToken": fixture.invitation_token,
                            "email": fixture.invited_email,
                            "signupVerificationToken": signup_verification_token,
                            "name": "Invited User",
                            "secretKeyHint": crypto.secret_key_hint,
                            "srpSalt": crypto.srp_salt,
                            "srpVerifier": crypto.srp_verifier,
                            "publicKey": crypto.public_key,
                            "encryptedPrivateKey": crypto.encrypted_private_key,
                            "encryptedMasterKey": crypto.encrypted_master_key,
                            "recoveryKeyHint": crypto.recovery_key_hint,
                            "encryptedVaultKey": crypto.encrypted_vault_key,
                            "kdfParams": floor_kdf_params_json(),
                        })),
                        unauthenticated_json_headers(),
                    )
                    .await;
                signup.assert_contract_status();
                assert!(signup.body["vaultKeys"]["items"]
                    .as_array()
                    .expect("vault keys should be an array")
                    .iter()
                    .any(|entry| entry["vaultId"] == json!(fixture.team_vault_id)));
            },
        )
        .await;
    })
    .await;
}

#[tokio::test]
async fn an_invited_signup_checks_the_invitation_when_its_turn_comes() {
    with_default_cloud_auth_config(async {
        with_api_test_app("auth_invited_signup_order", |app| async move {
            let fixture = build_auth_invitation_fixture(&app.pool, "order").await;
            let signup_verification_token = issue_signup_verification_token(
                &app,
                &fixture.invited_email,
                Some(&fixture.invitation_token),
            )
            .await;
            let crypto = build_auth_crypto_fixture("invitation-order", "invite-order-pass");
            let signup = app.api_json(
                Method::POST,
                "/api/v1/auth/signups",
                Some(json!({
                    "invitationToken": fixture.invitation_token,
                    "email": fixture.invited_email,
                    "signupVerificationToken": signup_verification_token,
                    "name": "Invited User",
                    "secretKeyHint": crypto.secret_key_hint,
                    "srpSalt": crypto.srp_salt,
                    "srpVerifier": crypto.srp_verifier,
                    "publicKey": crypto.public_key,
                    "encryptedPrivateKey": crypto.encrypted_private_key,
                    "encryptedMasterKey": crypto.encrypted_master_key,
                    "recoveryKeyHint": crypto.recovery_key_hint,
                    "encryptedVaultKey": crypto.encrypted_vault_key,
                    "kdfParams": floor_kdf_params_json(),
                })),
                unauthenticated_json_headers(),
            );

            let answer = crate::test_support::overtaken_by(
                &app.pool,
                "UPDATE vault_key SET role = 'read-only'",
                signup,
            )
            .await;

            assert_eq!(answer.status, StatusCode::FORBIDDEN, "{}", answer.body);
        })
        .await;
    })
    .await;
}

#[tokio::test]
async fn an_invited_signup_leaves_out_a_vault_whose_key_was_replaced() {
    with_default_cloud_auth_config(async {
        with_api_test_app("auth_invited_signup_skips", |app| async move {
            let fixture = build_auth_invitation_fixture(&app.pool, "skips").await;
            let signup_verification_token = issue_signup_verification_token(
                &app,
                &fixture.invited_email,
                Some(&fixture.invitation_token),
            )
            .await;
            let crypto = build_auth_crypto_fixture("invitation-skips", "invite-skips-pass");
            let signup = app.api_json(
                Method::POST,
                "/api/v1/auth/signups",
                Some(json!({
                    "invitationToken": fixture.invitation_token,
                    "email": fixture.invited_email,
                    "signupVerificationToken": signup_verification_token,
                    "name": "Invited User",
                    "secretKeyHint": crypto.secret_key_hint,
                    "srpSalt": crypto.srp_salt,
                    "srpVerifier": crypto.srp_verifier,
                    "publicKey": crypto.public_key,
                    "encryptedPrivateKey": crypto.encrypted_private_key,
                    "encryptedMasterKey": crypto.encrypted_master_key,
                    "recoveryKeyHint": crypto.recovery_key_hint,
                    "encryptedVaultKey": crypto.encrypted_vault_key,
                    "kdfParams": floor_kdf_params_json(),
                })),
                unauthenticated_json_headers(),
            );

            let answer = crate::test_support::overtaken_by(
                &app.pool,
                "UPDATE vault SET key_version = key_version + 1",
                signup,
            )
            .await;

            assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
            assert!(!answer.body["vaultKeys"]["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|entry| entry["vaultId"] == json!(fixture.team_vault_id)));
            let skipped: Vec<String> = query_scalar("SELECT vault_id FROM vault_access_skipped")
                .fetch_all(&app.pool)
                .await
                .unwrap();
            assert_eq!(skipped, [fixture.team_vault_id]);
        })
        .await;
    })
    .await;
}

#[tokio::test]
async fn auth_recovery_flow_verifies_codes_returns_data_and_resets_password() {
    with_default_cloud_auth_config(async {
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
                assert_eq!(request_recovery.body["success"], json!(true));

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
                assert_handler_error(
                    &invalid_recovery.body,
                    "UNAUTHORIZED",
                    "Invalid recovery session",
                );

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
                assert!(recovery_data.body["vaultKeys"]
                    .as_array()
                    .expect("vault keys should be an array")
                    .iter()
                    .any(|entry| entry["vaultId"] == json!(fixture.vault_id)));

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
                            "secretKeyHint": next_crypto.secret_key_hint,
                            "encryptedVaultKeys": [{
                                "vaultId": fixture.vault_id,
                                "encryptedVaultKey": "k".repeat(crate::domains::vaults::key::ENCRYPTED_VAULT_KEY_MAX_BYTES + 1),
                                "vaultKeyVersion": 1
                            }],
                            "kdfParams": floor_kdf_params_json(),
                        })),
                        unauthenticated_json_headers(),
                    )
                    .await;
                assert_handler_error(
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
                            "secretKeyHint": next_crypto.secret_key_hint,
                            "encryptedVaultKeys": [{
                                "vaultId": fixture.vault_id,
                                "encryptedVaultKey": "outdated",
                                "vaultKeyVersion": 2
                            }],
                            "kdfParams": floor_kdf_params_json(),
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
                            "secretKeyHint": next_crypto.secret_key_hint,
                            "encryptedVaultKeys": [{
                                "vaultId": fixture.vault_id,
                                "encryptedVaultKey": "rotated-recovery-vault-key", "vaultKeyVersion": 1
                            }],
                            "kdfParams": floor_kdf_params_json(),
                        })),
                        unauthenticated_json_headers(),
                    )
                    .await;
                reset.assert_contract_status();
                assert_eq!(reset.body["userId"], json!(fixture.user_id));

                let reused_recovery = app
                    .api_json(
                        Method::POST,
                        "/api/v1/auth/recovery-sessions/data",
                        Some(json!({ "recoveryToken": recovery_token })),
                        unauthenticated_json_headers(),
                    )
                    .await;
                assert_handler_error(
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
                assert_eq!(session_count, 1);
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
    })
    .await;
}

#[tokio::test]
async fn auth_account_mutations_update_credentials_and_revoke_sessions() {
    with_api_test_app(
        "auth_account_mutations_update_credentials_and_revoke_sessions",
        |app| async move {
            let fixture = build_seeded_auth_account_fixture(&app.pool, "mutations").await;
            seed_user(
                &app.pool,
                "auth_conflict_user",
                "Conflict User",
                "conflict@example.com",
            )
            .await;

            let update_session = app.issue_session(&fixture.user_id).await;
            let update_crypto = build_auth_crypto_fixture("update-email", "update-email-pass");

            let conflict = app
                .api_json(
                    Method::POST,
                    "/api/v1/users/me/email-changes",
                    Some(json!({
                        "newEmail": "conflict@example.com",
                        "srpSalt": update_crypto.srp_salt,
                        "srpVerifier": update_crypto.srp_verifier,
                        "encryptedPrivateKey": update_crypto.encrypted_private_key,
                        "encryptedVaultKeys": [{
                            "vaultId": fixture.vault_id,
                            "encryptedVaultKey": "updated-vault-key", "vaultKeyVersion": 1
                        }],
                        "kdfParams": floor_kdf_params_json(),
                    })),
                    authenticated_json_headers(&update_session.token),
                )
                .await;
            conflict.assert_contract_status();
            assert_handler_error(&conflict.body, "BAD_REQUEST", "Email already in use");

            let update_email = app
                .api_json(
                    Method::POST,
                    "/api/v1/users/me/email-changes",
                    Some(json!({
                        "newEmail": "updated-auth@example.com",
                        "srpSalt": update_crypto.srp_salt,
                        "srpVerifier": update_crypto.srp_verifier,
                        "encryptedPrivateKey": update_crypto.encrypted_private_key,
                        "encryptedVaultKeys": [{
                            "vaultId": fixture.vault_id,
                            "encryptedVaultKey": "updated-vault-key", "vaultKeyVersion": 1
                        }],
                        "kdfParams": floor_kdf_params_json(),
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
                .api_json(
                    Method::POST,
                    "/api/v1/users/me/password-changes",
                    Some(json!({
                        "srpSalt": change_crypto.srp_salt,
                        "srpVerifier": change_crypto.srp_verifier,
                        "encryptedPrivateKey": change_crypto.encrypted_private_key,
                        "encryptedVaultKeys": [{ "vaultId": fixture.vault_id, "encryptedVaultKey": oversized_key, "vaultKeyVersion": 1 }],
                        "kdfParams": floor_kdf_params_json(),
                    })),
                    authenticated_json_headers(&change_session.token),
                )
                .await;
            assert_handler_error(
                &rejected_password_rotation.body,
                "BAD_REQUEST",
                "Invalid encrypted vault key",
            );
            let change_password = app
                .api_json(
                    Method::POST,
                    "/api/v1/users/me/password-changes",
                    Some(json!({
                        "srpSalt": change_crypto.srp_salt,
                        "srpVerifier": change_crypto.srp_verifier,
                        "encryptedPrivateKey": change_crypto.encrypted_private_key,
                        "encryptedVaultKeys": [{
                            "vaultId": fixture.vault_id,
                            "encryptedVaultKey": "password-rotated-vault-key", "vaultKeyVersion": 1
                        }],
                        "kdfParams": floor_kdf_params_json(),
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
                .api_json(
                    Method::POST,
                    "/api/v1/users/me/secret-key-rotations",
                    Some(json!({
                        "secretKeyHint": regenerate_crypto.secret_key_hint,
                        "srpSalt": regenerate_crypto.srp_salt,
                        "srpVerifier": regenerate_crypto.srp_verifier,
                        "encryptedPrivateKey": regenerate_crypto.encrypted_private_key,
                        "encryptedVaultKeys": [{ "vaultId": fixture.vault_id, "encryptedVaultKey": oversized_key, "vaultKeyVersion": 1 }],
                        "kdfParams": floor_kdf_params_json(),
                    })),
                    authenticated_json_headers(&current_session.token),
                )
                .await;
            assert_handler_error(
                &rejected_secret_rotation.body,
                "BAD_REQUEST",
                "Invalid encrypted vault key",
            );
            let regenerate = app
                .api_json(
                    Method::POST,
                    "/api/v1/users/me/secret-key-rotations",
                    Some(json!({
                        "secretKeyHint": regenerate_crypto.secret_key_hint,
                        "srpSalt": regenerate_crypto.srp_salt,
                        "srpVerifier": regenerate_crypto.srp_verifier,
                        "encryptedPrivateKey": regenerate_crypto.encrypted_private_key,
                        "encryptedVaultKeys": [{
                            "vaultId": fixture.vault_id,
                            "encryptedVaultKey": "secret-key-rotated-vault-key", "vaultKeyVersion": 1
                        }],
                        "kdfParams": floor_kdf_params_json(),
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
                .api_json(
                    Method::PUT,
                    "/api/v1/users/me/recovery-key",
                    Some(json!({
                        "encryptedMasterKey": "stored-master-key",
                        "recoveryKeyHint": "stored-hint"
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

#[tokio::test]
async fn a_credential_change_needs_a_recent_sign_in() {
    with_api_test_app("credential_change_recent_sign_in", |app| async move {
        let fixture = build_seeded_auth_account_fixture(&app.pool, "recent").await;
        let next = build_auth_crypto_fixture("recent-next", "next-pass");
        let credentials = |extra: serde_json::Value| {
            let mut body = json!({
                "srpSalt": next.srp_salt,
                "srpVerifier": next.srp_verifier,
                "encryptedPrivateKey": next.encrypted_private_key,
                "encryptedVaultKeys": [{ "vaultId": fixture.vault_id, "encryptedVaultKey": "rewrapped", "vaultKeyVersion": 1 }],
                "kdfParams": floor_kdf_params_json(),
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
        for (method, change, body) in [
            (
                Method::PUT,
                "recovery-key",
                json!({ "encryptedMasterKey": "sealed", "recoveryKeyHint": "R1-ABCDEF" }),
            ),
            (Method::POST, "password-changes", credentials(json!({}))),
            (
                Method::POST,
                "email-changes",
                credentials(json!({ "newEmail": "recent-new@example.com" })),
            ),
            (
                Method::POST,
                "secret-key-rotations",
                credentials(json!({ "secretKeyHint": next.secret_key_hint })),
            ),
        ] {
            let path = format!("/api/v1/users/me/{change}");
            let send = |token: String| {
                app.api_json(
                    method.clone(),
                    &path,
                    Some(body.clone()),
                    authenticated_json_headers(&token),
                )
            };
            let before = user().await;
            for signed_in in ["now() - interval '11 minutes'", "NULL"] {
                let session = app.issue_session(&fixture.user_id).await;
                query(sqlx::AssertSqlSafe(format!(
                    "UPDATE session SET password_proved_at = {signed_in} WHERE id = $1"
                )))
                .bind(&session.session_id)
                .execute(&app.pool)
                .await
                .unwrap();
                let renewed = app
                    .api_json(
                        Method::POST,
                        "/api/v1/sessions/current/refresh",
                        None,
                        authenticated_json_headers(&session.token),
                    )
                    .await;
                let renewed = renewed.body["token"].as_str().unwrap().to_owned();

                let refused = send(renewed).await;

                refused.assert_contract_status();
                assert_eq!(refused.status, StatusCode::FORBIDDEN, "{change}");
                assert_eq!(refused.body["code"], "RECENT_SIGN_IN_REQUIRED", "{change}");
                assert_eq!(user().await, before, "{change}");
            }

            let session = app.issue_session(&fixture.user_id).await;
            query("UPDATE session SET password_proved_at = now() - interval '9 minutes' WHERE id = $1")
                .bind(&session.session_id)
                .execute(&app.pool)
                .await
                .unwrap();
            let accepted = send(session.token).await;
            assert_eq!(accepted.status, StatusCode::OK, "{change}: {}", accepted.body);
            assert_ne!(user().await, before, "{change}");
        }
    })
    .await;
}

#[tokio::test]
async fn deleting_the_account_needs_a_recent_sign_in() {
    with_api_test_app("account_deletion_recent_sign_in", |app| async move {
        let fixture = build_seeded_auth_account_fixture(&app.pool, "recent-delete").await;
        let session = app.issue_session(&fixture.user_id).await;
        let signed_in = |ago: &'static str| {
            query(AssertSqlSafe(format!(
                "UPDATE session SET password_proved_at = now() - interval '{ago}'"
            )))
            .execute(&app.pool)
        };
        let delete = |request_id: &'static str, email: &str| {
            app.api_json(
                Method::DELETE,
                "/api/v1/users/me",
                Some(json!({ "confirmEmail": email })),
                account_deletion_headers(&session.token, request_id),
            )
        };
        const MISMATCH: &str = "018f05c4-7b6a-4a89-9237-2e612fa96e01";
        const DELETION: &str = "018f05c4-7b6a-4a89-9237-2e612fa96e02";

        let mismatch = delete(MISMATCH, "other@example.com").await;
        assert_eq!(
            mismatch.status,
            StatusCode::BAD_REQUEST,
            "{}",
            mismatch.body
        );

        signed_in("11 minutes").await.unwrap();
        let refused = delete(DELETION, &fixture.email).await;
        refused.assert_contract_status();
        assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.body);
        assert_eq!(refused.body["code"], "RECENT_SIGN_IN_REQUIRED");
        // An answer that was given already does not ask for another sign-in.
        let repeated = delete(MISMATCH, "other@example.com").await;
        assert_eq!(repeated.status, StatusCode::BAD_REQUEST);
        assert_eq!(repeated.body, mismatch.body);
        assert_eq!(repeated.headers["idempotency-replayed"], "true");

        signed_in("9 minutes").await.unwrap();
        for replayed in [false, true] {
            let deleted = delete(DELETION, &fixture.email).await;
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
            assert_handler_error(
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
            assert_handler_error(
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
                .api_json(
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
                .api_json(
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
                .api_json(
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
                .api_json(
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
                .api_json(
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
                .api_json(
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
                .api_json(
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
            "free",
            "active",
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
            .api_json(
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
            .api_json(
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
        .api_json(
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
    seed_team(
        pool,
        "team",
        "Team",
        "alice",
        "organization",
        "team",
        "active",
    )
    .await;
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
        seed_team(
            &app.pool, "team", "Team", "alice", "family", "family", "active",
        )
        .await;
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
    with_default_cloud_auth_config(async {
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
            let fixture = build_auth_invitation_fixture(&app.pool, "former").await;
            for (email, invitation) in [
                (
                    fixture.invited_email.as_str(),
                    Some(fixture.invitation_token.as_str()),
                ),
                ("public@example.com", None),
            ] {
                let token = issue_signup_verification_token(&app, email, invitation).await;
                let crypto = build_auth_crypto_fixture("former-id", "former-id-pass");
                let mut body = json!({
                    "userId": "former_user_id_1",
                    "email": email,
                    "signupVerificationToken": token,
                    "name": "Impostor",
                    "secretKeyHint": crypto.secret_key_hint,
                    "srpSalt": crypto.srp_salt,
                    "srpVerifier": crypto.srp_verifier,
                    "publicKey": crypto.public_key,
                    "encryptedPrivateKey": crypto.encrypted_private_key,
                    "encryptedMasterKey": crypto.encrypted_master_key,
                    "recoveryKeyHint": crypto.recovery_key_hint,
                    "encryptedVaultKey": crypto.encrypted_vault_key,
                    "kdfParams": floor_kdf_params_json(),
                });
                if let Some(invitation) = invitation {
                    body["invitationToken"] = json!(invitation);
                }

                let refused = app
                    .api_json(
                        Method::POST,
                        "/api/v1/auth/signups",
                        Some(body.clone()),
                        unauthenticated_json_headers(),
                    )
                    .await;

                assert_handler_error(&refused.body, "BAD_REQUEST", "Unable to create account");
                body["userId"] = json!(format!("fresh_user_id_{}", invitation.is_some()));
                let accepted = app
                    .api_json(
                        Method::POST,
                        "/api/v1/auth/signups",
                        Some(body),
                        unauthenticated_json_headers(),
                    )
                    .await;
                assert_eq!(accepted.status, StatusCode::CREATED, "{}", accepted.body);
            }
        })
        .await;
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
            &app.pool, "bobs-team", "Bob", "bob", "personal", "free", "none",
        )
        .await;
        assign_user_to_team(&app.pool, "bob", "bobs-team", "owner").await;
        query("INSERT INTO sync_event (id, event_type, entity_id, entity_type, vault_id, user_id, version) VALUES ('event', 'item_updated', 'item-bob', 'item', 'shared', 'bob', 1)")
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
                "/api/v1/vaults/shared/items",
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
            "team",
            "active",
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
            .api_json(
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
            .api_json(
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
            .api_json(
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
            .api_json(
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
            .api_json(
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
        let control = install_account_deletion_before_commit_hook(request_id);

        let first_app = app.clone();
        let first_token = session.token.clone();
        let first = tokio::spawn(async move {
            first_app
                .api_json(
                    Method::DELETE,
                    "/api/v1/users/me",
                    Some(json!({ "confirmEmail": "concurrent@example.com" })),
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
                    Some(json!({ "confirmEmail": "concurrent@example.com" })),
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
            let control = install_account_deletion_before_commit_hook(request_id);

            let first_app = app.clone();
            let first_token = session.token.clone();
            let first = tokio::spawn(async move {
                first_app
                    .api_json(
                        Method::DELETE,
                        "/api/v1/users/me",
                        Some(json!({ "confirmEmail": "conflicting@example.com" })),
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
                        Some(json!({ "confirmEmail": "changed@example.com" })),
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
            let control = install_account_deletion_before_commit_hook(winner_id);

            let first_app = app.clone();
            let first_token = session.token.clone();
            let first = tokio::spawn(async move {
                first_app
                    .api_json(
                        Method::DELETE,
                        "/api/v1/users/me",
                        Some(json!({ "confirmEmail": "different-uuid@example.com" })),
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
                        Some(json!({ "confirmEmail": "different-uuid@example.com" })),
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
        seed_user(
            &app.pool,
            "usr_delete_snapshot_joiner",
            "Snapshot Joiner",
            "snapshot-joiner@example.com",
        )
        .await;
        seed_team(
            &app.pool,
            "team_delete_snapshot",
            "Snapshot Team",
            "usr_delete_snapshot_owner",
            "organization",
            "team",
            "active",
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
            Some("[]"),
        )
        .await;
        let owner_session = app.issue_session("usr_delete_snapshot_owner").await;
        let joiner_session = app.issue_session("usr_delete_snapshot_joiner").await;
        let request_id = "018f05c4-7b6a-4a89-9237-2e612fa96c61";
        let control = install_account_deletion_after_decision_hook(request_id);

        let deletion_app = app.clone();
        let deletion_token = owner_session.token.clone();
        let deletion = tokio::spawn(async move {
            deletion_app
                .api_json(
                    Method::DELETE,
                    "/api/v1/users/me",
                    Some(json!({ "confirmEmail": "snapshot-owner@example.com" })),
                    account_deletion_headers(&deletion_token, request_id),
                )
                .await
        });
        control.wait_until_entered().await;

        let join_app = app.clone();
        let join_token = joiner_session.token.clone();
        let mut join = tokio::spawn(async move {
            join_app
                .api_json(
                    Method::POST,
                    &format!("/api/v1/public/team-invitations/{invitation_token}/accept"),
                    None,
                    authenticated_json_headers(&join_token),
                )
                .await
        });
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
        let joiner_team: Option<String> =
            query_scalar("SELECT team_id FROM \"user\" WHERE id = $1")
                .bind("usr_delete_snapshot_joiner")
                .fetch_one(&app.pool)
                .await
                .expect("joiner team should load");
        assert_eq!(joiner_team, None);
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
            "team",
            "active",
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
        let control = install_account_deletion_after_decision_hook(request_id);

        let deletion_app = app.clone();
        let deletion_token = owner_session.token.clone();
        let deletion = tokio::spawn(async move {
            deletion_app
                .api_json(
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
                    Method::DELETE,
                    "/api/v1/vaults/vault_delete_snapshot",
                    None,
                    authenticated_json_headers(&vault_token),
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
        assert_eq!(vault_delete.status, StatusCode::OK);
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
            .api_json(
                Method::DELETE,
                "/api/v1/users/me",
                Some(json!({ "confirmEmail": "wrong@example.com" })),
                account_deletion_headers(&original.token, request_id),
            )
            .await;
        assert_eq!(retained.status, StatusCode::BAD_REQUEST);

        let foreign_proof = app
            .api_json(
                Method::DELETE,
                "/api/v1/users/me",
                Some(json!({ "confirmEmail": "wrong@example.com" })),
                account_deletion_headers(&foreign.token, request_id),
            )
            .await;
        assert_eq!(foreign_proof.status, StatusCode::UNAUTHORIZED);
        assert_eq!(foreign_proof.body["code"], json!("UNAUTHORIZED"));

        let changed_body = app
            .api_json(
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
        let control = install_account_deletion_after_decision_hook(request_id);

        let request_app = app.clone();
        let token = session.token.clone();
        let request = tokio::spawn(async move {
            request_app
                .api_json(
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
fn signup_helpers_normalize_plans_member_limits_and_names() {
    assert_eq!(
        normalize_signup_plan(None).expect("default plan should be valid"),
        BillingPlan::Personal
    );
    assert_eq!(
        normalize_signup_plan(Some(" Team ")).expect("team plan should be valid"),
        BillingPlan::Team,
    );
    assert_eq!(
        normalize_signup_plan(Some("enterprise"))
            .expect_err("unknown plan should fail")
            .message,
        "Invalid plan",
    );

    assert_eq!(
        super::map_plan_to_team_type(BillingPlan::Family),
        TeamType::Family
    );
    assert_eq!(
        super::map_plan_to_team_type(BillingPlan::Team),
        TeamType::Organization
    );
    assert_eq!(
        super::map_plan_to_team_type(BillingPlan::Personal),
        TeamType::Personal
    );

    assert_eq!(plan_member_limit(BillingPlan::Personal), Some(1));
    assert_eq!(plan_member_limit(BillingPlan::Family), Some(6));
    assert_eq!(plan_member_limit(BillingPlan::Team), None);

    assert_eq!(
        signup_team_name(true, TeamType::Organization, None),
        "Bittery Instance"
    );
    assert_eq!(
        signup_team_name(true, TeamType::Organization, Some("  Example Org  ")),
        "Example Org",
    );
    assert_eq!(signup_team_name(false, TeamType::Family, None), "My Family");
    assert_eq!(signup_team_name(false, TeamType::Personal, None), "My Team");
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
fn pending_vault_key_parser_accepts_valid_payloads() {
    assert!(parse_pending_vault_keys(None)
        .expect("missing payload should succeed")
        .is_empty());
    assert!(parse_pending_vault_keys(Some("  "))
        .expect("blank payload should succeed")
        .is_empty());

    let parsed = parse_pending_vault_keys(Some(
			r#"[{"vaultId":"vault-1","encryptedVaultKey":"key-1","vaultKeyVersion":1},{"vaultId":"vault-2","encryptedVaultKey":"key-2","vaultKeyVersion":1}]"#,
		))
		.expect("valid payload should parse");

    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed[0].vault_id, "vault-1");
    assert_eq!(parsed[1].encrypted_vault_key, "key-2");
}

#[test]
fn pending_vault_key_parser_rejects_invalid_entries_and_duplicates() {
    assert_eq!(
        parse_pending_vault_keys(Some(
            r#"[{"vaultId":"vault-1","encryptedVaultKey":"   ","vaultKeyVersion":1}]"#
        ))
        .expect_err("blank encrypted keys should fail")
        .message,
        "Invalid pendingVaultKeys entry at index 0",
    );

    assert_eq!(
			parse_pending_vault_keys(Some(
				r#"[{"vaultId":"vault-1","encryptedVaultKey":"key-1","vaultKeyVersion":1},{"vaultId":" vault-1 ","encryptedVaultKey":"key-2","vaultKeyVersion":1}]"#,
			))
				.expect_err("duplicate vault ids should fail")
				.message,
			"Duplicate vault IDs are not allowed in pendingVaultKeys",
		);
}

#[test]
fn every_auth_vault_key_input_rejects_oversized_values() {
    let oversized = "k".repeat(crate::domains::vaults::key::ENCRYPTED_VAULT_KEY_MAX_BYTES + 1);
    let entries = vec![super::EncryptedVaultKeyInput {
        vault_id: "vault_auth_limit".to_string(),
        encrypted_vault_key: oversized.clone(),
        vault_key_version: 1,
    }];
    assert!(super::validate_encrypted_vault_keys(&entries).is_err());
    let pending = serde_json::to_string(&vec![json!({
        "vaultId": "vault_auth_limit",
        "encryptedVaultKey": oversized,
        "vaultKeyVersion": 1,
    })])
    .expect("pending keys should serialize");
    assert!(parse_pending_vault_keys(Some(&pending)).is_err());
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
        let expected_ids: Vec<String> = (0..70)
            .map(|index| format!("vault_auth_key_page_{index:03}"))
            .collect();
        for (index, vault_id) in expected_ids.iter().enumerate() {
            seed_vault(&app.pool, vault_id, "n", "personal", user_id, None).await;
            seed_vault_key(
                &app.pool,
                &format!("key_auth_page_{index:03}"),
                vault_id,
                user_id,
                &large_key,
                "owner",
            )
            .await;
        }
        query("UPDATE vault SET created_at = $1 WHERE id = ANY($2)")
            .bind(OffsetDateTime::UNIX_EPOCH)
            .bind(&expected_ids)
            .execute(&app.pool)
            .await
            .expect("vault timestamps should align");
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
    assert_eq!(lower.len(), 11);
}

#[test]
fn auth_email_normalization_uses_nfkc() {
    assert_eq!(
        normalize_email("  mu\u{0308}ller@EXAMPLE.com  "),
        "müller@example.com"
    );
}

fn build_auth_crypto_fixture(label: &str, auth_password: &str) -> AuthCryptoFixture {
    let client = SrpClient::new(super::HashAlgorithm::Sha256, super::PrimeGroup::G4096);
    let srp_salt = client.generate_salt();
    let private_key = client
        .derive_safe_private_key(&srp_salt, auth_password, Some(TEST_SRP_ITERATIONS))
        .expect("private key should derive");
    let srp_verifier = client
        .derive_verifier(&private_key)
        .expect("verifier should derive");

    AuthCryptoFixture {
        auth_password: auth_password.to_string(),
        srp_salt,
        srp_verifier,
        secret_key_hint: format!("SKH-{label}"),
        public_key: format!("public-key-{label}"),
        encrypted_private_key: format!("encrypted-private-key-{label}"),
        encrypted_master_key: format!("encrypted-master-key-{label}"),
        recovery_key_hint: format!("recovery-key-hint-{label}"),
        encrypted_vault_key: format!("encrypted-vault-key-{label}"),
    }
}

fn build_login_ephemeral_fixture() -> LoginEphemeralFixture {
    let client = SrpClient::new(super::HashAlgorithm::Sha256, super::PrimeGroup::G4096);
    let ephemeral = client.generate_ephemeral();
    LoginEphemeralFixture {
        public_key: ephemeral.public.clone(),
        secret: ephemeral.secret.clone(),
    }
}

fn derive_login_proof(
    ephemeral: &LoginEphemeralFixture,
    salt: &str,
    server_public_key: &str,
    auth_password: &str,
    iterations: u32,
) -> String {
    let client = SrpClient::new(super::HashAlgorithm::Sha256, super::PrimeGroup::G4096);
    let private_key = client
        .derive_safe_private_key(salt, auth_password, Some(iterations))
        .expect("private key should derive");
    let session = client
        .derive_session(&ephemeral.secret, server_public_key, salt, "", &private_key)
        .expect("login proof should derive");
    session.proof.clone()
}

async fn with_default_cloud_auth_config<T, F>(future: F) -> T
where
    F: Future<Output = T>,
{
    future.await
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

fn assert_handler_error(body: &serde_json::Value, code: &str, message: &str) {
    assert_eq!(body["code"], json!(code));
    assert_eq!(body["detail"], json!(message));
}

fn assert_transport_error(body: &serde_json::Value, code: &str, message: &str) {
    assert_eq!(body["detail"], json!(message));
    assert_eq!(body["code"], json!(code));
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

/// Verification codes are stored as SHA-256 digests, so the plaintext can only be
/// obtained where a real user would get it: the outbound email.
async fn latest_signup_verification_code(
    pool: &PgPool,
    email: &str,
    invitation_token: Option<&str>,
) -> String {
    let normalized_email = normalize_email(email);
    let verification_id = match invitation_token {
        Some(invitation_token) => query_scalar::<_, String>(
            "SELECT id FROM signup_verification WHERE email = $1 AND invitation_token_hash = $2 AND used_at IS NULL ORDER BY created_at DESC LIMIT 1",
        )
        .bind(&normalized_email)
        .bind(hash_token(invitation_token))
        .fetch_one(pool)
        .await,
        None => query_scalar::<_, String>(
            "SELECT id FROM signup_verification WHERE email = $1 AND invitation_token_hash IS NULL AND used_at IS NULL ORDER BY created_at DESC LIMIT 1",
        )
        .bind(&normalized_email)
        .fetch_one(pool)
        .await,
    }
    .expect("signup verification row should exist in this test database");

    emailed_code_capture::latest(&verification_id)
        .expect("signup verification code should have been emailed")
}

async fn latest_recovery_code(pool: &PgPool, email: &str) -> String {
    let verification_id = query_scalar::<_, String>(
        "SELECT id FROM recovery_verification WHERE email = $1 AND used_at IS NULL ORDER BY created_at DESC LIMIT 1",
    )
    .bind(normalize_email(email))
    .fetch_one(pool)
    .await
    .expect("recovery verification row should exist in this test database");

    emailed_code_capture::latest(&verification_id).expect("recovery code should have been emailed")
}

async fn issue_signup_verification_token(
    app: &ApiTestApp,
    email: &str,
    invitation_token: Option<&str>,
) -> String {
    let request = app
        .api_json(
            Method::POST,
            "/api/v1/auth/signup-verifications",
            Some(json!({ "email": email, "invitationToken": invitation_token })),
            unauthenticated_json_headers(),
        )
        .await;
    request.assert_contract_status();
    assert_eq!(request.body["success"], json!(true));

    let code = latest_signup_verification_code(&app.pool, email, invitation_token).await;
    let verified = app
        .api_json(
            Method::POST,
            "/api/v1/auth/signup-verifications/verify",
            Some(json!({ "email": email, "code": code, "invitationToken": invitation_token })),
            unauthenticated_json_headers(),
        )
        .await;
    verified.assert_contract_status();
    assert_eq!(verified.body["success"], json!(true));
    verified.body["signupVerificationToken"]
        .as_str()
        .expect("signup verification token should exist")
        .to_string()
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
) {
    query(
			"INSERT INTO team_invitation (id, team_id, email, role, invited_by_id, token_hash, pending_vault_keys, expires_at) VALUES ($1, $2, $3, $4::team_role, $5, $6, $7, $8)",
		)
		.bind(invitation_id)
		.bind(team_id)
		.bind(normalize_email(email))
		.bind(role)
		.bind(invited_by_id)
		.bind(hash_token(token))
		.bind(pending_vault_keys)
		.bind(now_utc() + Duration::days(1))
		.execute(pool)
		.await
		.expect("team invitation should seed");
}

async fn build_seeded_auth_account_fixture(pool: &PgPool, label: &str) -> AuthAccountFixture {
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
        "personal",
        "active",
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
        "seed-encrypted-vault-key",
        "owner",
    )
    .await;
    query(
			"UPDATE \"user\" SET secret_key_hint = $1, encrypted_master_key = $2, recovery_key_hint = $3 WHERE id = $4",
		)
		.bind(format!("SEED-HINT-{label}"))
		.bind(format!("seed-master-key-{label}"))
		.bind(format!("seed-recovery-hint-{label}"))
		.bind(&user_id)
		.execute(pool)
		.await
		.expect("seeded account should update");

    AuthAccountFixture {
        user_id,
        email,
        vault_id,
    }
}

async fn build_auth_invitation_fixture(pool: &PgPool, label: &str) -> AuthInvitationFixture {
    let inviter_user_id = format!("auth_inviter_{label}");
    let team_id = format!("auth_invite_team_{label}");
    let team_vault_id = format!("auth_invite_vault_{label}");
    let invitation_token = build_valid_token(&format!("invite_{label}"));
    let invited_email = format!("invited-{label}@example.com");
    let pending_vault_keys = json!([{
        "vaultId": team_vault_id,
        "encryptedVaultKey": format!("pending-vault-key-{label}"),
        "vaultKeyVersion": 1
    }])
    .to_string();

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
        "team",
        "active",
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
        Some(&pending_vault_keys),
    )
    .await;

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

async fn with_rate_limit_test_app<T, F, Fut>(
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

fn headers_with_ip(ip: &str) -> HeaderMap {
    let mut headers = unauthenticated_json_headers();
    headers.insert(
        "x-forwarded-for",
        HeaderValue::from_str(ip).expect("ip header should build"),
    );
    headers
}

fn object_keys(value: &serde_json::Value) -> Vec<String> {
    let mut keys: Vec<String> = value
        .as_object()
        .expect("expected an object")
        .keys()
        .cloned()
        .collect();
    keys.sort();
    keys
}

#[tokio::test]
async fn verify_recovery_code_locks_out_after_repeated_failures() {
    with_default_cloud_auth_config(async {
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
                assert_handler_error(
                    &tripped.body,
                    RATE_LIMITED_CODE,
                    crate::shared::rate_limit::RATE_LIMITED_MESSAGE,
                );

                // The correct code must still fail while locked.
                let correct = app
                    .api_json(Method::POST, "/api/v1/auth/recovery-verifications/verify", Some(json!({ "email": fixture.email, "code": code })), unauthenticated_json_headers())
                    .await;
                assert_handler_error(
                    &correct.body,
                    RATE_LIMITED_CODE,
                    crate::shared::rate_limit::RATE_LIMITED_MESSAGE,
                );

                // The pending recovery_verification row is invalidated.
                let invalidated = query_scalar::<_, i64>(
                    "SELECT COUNT(*)::bigint FROM recovery_verification WHERE email = $1 AND used_at IS NOT NULL",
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
                assert!(locked_until.is_some_and(|until| until > now_utc()));

                // An audit event was recorded.
                let audit_count = query_scalar::<_, i64>(
                    "SELECT COUNT(*)::bigint FROM audit_log WHERE user_id = $1 AND action = 'recovery_verification_locked'",
                )
                .bind(&fixture.user_id)
                .fetch_one(&app.pool)
                .await
                .expect("audit count should load");
                assert_eq!(audit_count, 1);
            },
        )
        .await;
    })
    .await;
}

/// Finding 5c: `signup_verification.code_hash` must never hold the code itself.
/// A database read (backup, replica, compromised read-only credential) must not
/// disclose a redeemable code, while the normal flow keeps working.
#[tokio::test]
async fn signup_verification_code_is_stored_hashed_and_still_verifies() {
    with_default_cloud_auth_config(async {
        with_api_test_app("signup_verification_code_hashed", |app| async move {
            let email = "signup-code-hashed@example.com";

            let request = app
                .api_json(Method::POST, "/api/v1/auth/signup-verifications", Some(json!({ "email": email, "invitationToken": null })), unauthenticated_json_headers())
                .await;
            assert_eq!(request.body["success"], json!(true));

            let code = latest_signup_verification_code(&app.pool, email, None).await;
            let stored = query_scalar::<_, String>(
                "SELECT code_hash FROM signup_verification WHERE email = $1 ORDER BY created_at DESC LIMIT 1",
            )
            .bind(normalize_email(email))
            .fetch_one(&app.pool)
            .await
            .expect("signup verification row should load");

            assert_ne!(stored, code, "the raw code must not be persisted");
            assert_eq!(stored, hash_token(&code));
            assert_eq!(stored.len(), 64);

            // Replaying the stored column as if it were the code must fail.
            let replayed = app
                .api_json(Method::POST, "/api/v1/auth/signup-verifications/verify", Some(json!({ "email": email, "code": stored, "invitationToken": null })), unauthenticated_json_headers())
                .await;
            assert_eq!(replayed.body["success"], json!(false));

            let wrong = app
                .api_json(Method::POST, "/api/v1/auth/signup-verifications/verify", Some(json!({ "email": email, "code": "000000", "invitationToken": null })), unauthenticated_json_headers())
                .await;
            assert_eq!(wrong.body["success"], json!(false));

            let verified = app
                .api_json(Method::POST, "/api/v1/auth/signup-verifications/verify", Some(json!({ "email": email, "code": code, "invitationToken": null })), unauthenticated_json_headers())
                .await;
            assert_eq!(verified.body["success"], json!(true));
        })
        .await;
    })
    .await;
}

/// Finding 5c: same guarantee for `recovery_verification.code_hash`.
#[tokio::test]
async fn recovery_verification_code_is_stored_hashed_and_still_verifies() {
    with_default_cloud_auth_config(async {
        with_api_test_app("recovery_verification_code_hashed", |app| async move {
            let fixture = build_seeded_auth_account_fixture(&app.pool, "codehash").await;

            let request = app
                .api_json(Method::POST, "/api/v1/auth/recovery-verifications", Some(json!({ "email": fixture.email })), unauthenticated_json_headers())
                .await;
            assert_eq!(request.body["success"], json!(true));

            let code = latest_recovery_code(&app.pool, &fixture.email).await;
            let stored = query_scalar::<_, String>(
                "SELECT code_hash FROM recovery_verification WHERE email = $1 ORDER BY created_at DESC LIMIT 1",
            )
            .bind(normalize_email(&fixture.email))
            .fetch_one(&app.pool)
            .await
            .expect("recovery verification row should load");

            assert_ne!(stored, code, "the raw code must not be persisted");
            assert_eq!(stored, hash_token(&code));

            let replayed = app
                .api_json(Method::POST, "/api/v1/auth/recovery-verifications/verify", Some(json!({ "email": fixture.email, "code": stored })), unauthenticated_json_headers())
                .await;
            assert_eq!(replayed.body["success"], json!(false));

            let verified = app
                .api_json(Method::POST, "/api/v1/auth/recovery-verifications/verify", Some(json!({ "email": fixture.email, "code": code })), unauthenticated_json_headers())
                .await;
            assert_eq!(verified.body["success"], json!(true));
        })
        .await;
    })
    .await;
}

/// Finding 5c: an invitation token carried through the signup flow is stored as a
/// digest in `signup_verification.invitation_token_hash`, and signup still works.
#[tokio::test]
async fn signup_verification_invitation_token_is_stored_hashed() {
    with_default_cloud_auth_config(async {
        with_api_test_app("signup_verification_invite_hashed", |app| async move {
            let fixture = build_auth_invitation_fixture(&app.pool, "invite_hashed").await;

            let request = app
                .api_json(Method::POST, "/api/v1/auth/signup-verifications", Some(json!({
                        "email": fixture.invited_email,
                        "invitationToken": fixture.invitation_token
                    })), unauthenticated_json_headers())
                .await;
            assert_eq!(request.body["success"], json!(true));

            let stored = query_scalar::<_, Option<String>>(
                "SELECT invitation_token_hash FROM signup_verification WHERE email = $1 ORDER BY created_at DESC LIMIT 1",
            )
            .bind(normalize_email(&fixture.invited_email))
            .fetch_one(&app.pool)
            .await
            .expect("signup verification row should load")
            .expect("invitation token hash should be present");

            assert_ne!(stored, fixture.invitation_token);
            assert_eq!(stored, hash_token(&fixture.invitation_token));

            // Redeeming with the raw token still resolves the same row.
            let code = latest_signup_verification_code(
                &app.pool,
                &fixture.invited_email,
                Some(&fixture.invitation_token),
            )
            .await;
            let verified = app
                .api_json(Method::POST, "/api/v1/auth/signup-verifications/verify", Some(json!({
                        "email": fixture.invited_email,
                        "code": code,
                        "invitationToken": fixture.invitation_token
                    })), unauthenticated_json_headers())
                .await;
            assert_eq!(verified.body["success"], json!(true));
        })
        .await;
    })
    .await;
}

/// The per-code cap in `signup_verification.max_attempts` is reset every time a
/// new code is requested, so on its own it bounds guesses per code rather than
/// per identity. This asserts the lifetime counter survives a code re-request:
/// attempts made before and after the re-request add up to the same lockout.
#[tokio::test]
async fn verify_signup_verification_locks_out_across_code_re_request() {
    with_default_cloud_auth_config(async {
        with_rate_limit_test_app(
            "rate_limit_signup_verify_lockout",
            &[
                ("RATE_LIMIT_SIGNUP_VERIFY_MAX", "3"),
                ("RATE_LIMIT_SIGNUP_VERIFY_LOCK_MINUTES", "15"),
                ("RATE_LIMIT_SIGNUP_VERIFY_REQUEST", "50"),
                ("RATE_LIMIT_AUTH_IP", "50"),
            ],
            |app| async move {
            let email = "signup-verify-lockout@example.com";
            let ip = "198.51.100.20";

            let request = app
                .api_json(Method::POST, "/api/v1/auth/signup-verifications", Some(json!({ "email": email, "invitationToken": null })), headers_with_ip(ip))
                .await;
            assert_eq!(request.body["success"], json!(true));

            // Two wrong guesses against the first code stay below the threshold.
            for _ in 0..2 {
                let wrong = app
                    .api_json(Method::POST, "/api/v1/auth/signup-verifications/verify", Some(json!({ "email": email, "code": "000000", "invitationToken": null })), headers_with_ip(ip))
                    .await;
                assert_eq!(wrong.body["success"], json!(false));
            }

            // Requesting a fresh code resets `signup_verification.attempts` to 0.
            let re_request = app
                .api_json(Method::POST, "/api/v1/auth/signup-verifications", Some(json!({ "email": email, "invitationToken": null })), headers_with_ip(ip))
                .await;
            assert_eq!(re_request.body["success"], json!(true));
            let code = latest_signup_verification_code(&app.pool, email, None).await;

            // The lifetime counter is unaffected, so the very next wrong guess trips it.
            let tripped = app
                .api_json(Method::POST, "/api/v1/auth/signup-verifications/verify", Some(json!({ "email": email, "code": "000000", "invitationToken": null })), headers_with_ip(ip))
                .await;
            assert_handler_error(
                &tripped.body,
                RATE_LIMITED_CODE,
                crate::shared::rate_limit::RATE_LIMITED_MESSAGE,
            );

            // The correct code must still fail while locked.
            let correct = app
                .api_json(Method::POST, "/api/v1/auth/signup-verifications/verify", Some(json!({ "email": email, "code": code, "invitationToken": null })), headers_with_ip(ip))
                .await;
            assert_handler_error(
                &correct.body,
                RATE_LIMITED_CODE,
                crate::shared::rate_limit::RATE_LIMITED_MESSAGE,
            );

            // Every pending code was burned, so none survives the lock expiring.
            let pending = query_scalar::<_, i64>(
                "SELECT COUNT(*)::bigint FROM signup_verification WHERE email = $1 AND used_at IS NULL",
            )
            .bind(normalize_email(email))
            .fetch_one(&app.pool)
            .await
            .expect("signup verification count should load");
            assert_eq!(pending, 0);

            let locked_until = query_scalar::<_, Option<OffsetDateTime>>(
                "SELECT locked_until FROM rate_limit_state WHERE scope = 'auth_signup_verify'",
            )
            .fetch_one(&app.pool)
            .await
            .expect("lock row should load");
            assert!(locked_until.is_some_and(|until| until > now_utc()));
            },
        )
        .await;
    })
    .await;
}

/// Guessing against an email with no pending code must not count toward the
/// lockout, otherwise anyone could lock an arbitrary address out of signup.
#[tokio::test]
async fn verify_signup_verification_does_not_lock_email_without_pending_code() {
    with_default_cloud_auth_config(async {
        with_rate_limit_test_app(
            "rate_limit_signup_verify_no_pending",
            &[
                ("RATE_LIMIT_SIGNUP_VERIFY_MAX", "2"),
                ("RATE_LIMIT_SIGNUP_VERIFY_REQUEST", "50"),
                ("RATE_LIMIT_AUTH_IP", "50"),
            ],
            |app| async move {
                let email = "signup-verify-no-pending@example.com";
                let ip = "198.51.100.21";

                for _ in 0..4 {
                    let attempt = app
                    .api_json(
                        Method::POST,
                        "/api/v1/auth/signup-verifications/verify",
                        Some(json!({ "email": email, "code": "000000", "invitationToken": null })),
                        headers_with_ip(ip),
                    )
                    .await;
                    assert_eq!(attempt.body["success"], json!(false));
                }

                // A genuine code issued afterwards still works.
                let token = issue_signup_verification_token(&app, email, None).await;
                assert!(!token.is_empty());
            },
        )
        .await;
    })
    .await;
}

/// Malformed codes are rejected before the database lookup and must not consume
/// an attempt against the live code.
#[tokio::test]
async fn verify_signup_verification_rejects_malformed_codes_without_consuming_attempts() {
    with_default_cloud_auth_config(async {
        with_rate_limit_test_app(
            "rate_limit_signup_verify_malformed",
            &[
                ("RATE_LIMIT_SIGNUP_VERIFY_MAX", "50"),
                ("RATE_LIMIT_SIGNUP_VERIFY_REQUEST", "50"),
                ("RATE_LIMIT_AUTH_IP", "50"),
            ],
            |app| async move {
            let email = "signup-verify-malformed@example.com";
            let ip = "198.51.100.22";

            let request = app
                .api_json(Method::POST, "/api/v1/auth/signup-verifications", Some(json!({ "email": email, "invitationToken": null })), headers_with_ip(ip))
                .await;
            assert_eq!(request.body["success"], json!(true));
            let code = latest_signup_verification_code(&app.pool, email, None).await;

            for malformed in ["", "12345", "1234567", "abcdef", "12 456"] {
                let attempt = app
                    .api_json(Method::POST, "/api/v1/auth/signup-verifications/verify", Some(json!({ "email": email, "code": malformed, "invitationToken": null })), headers_with_ip(ip))
                    .await;
                assert_eq!(attempt.body["success"], json!(false));
            }

            let attempts = query_scalar::<_, i32>(
                "SELECT attempts FROM signup_verification WHERE email = $1 ORDER BY created_at DESC LIMIT 1",
            )
            .bind(normalize_email(email))
            .fetch_one(&app.pool)
            .await
            .expect("signup verification attempts should load");
            assert_eq!(attempts, 0);

            // The real code is still redeemable.
            let verified = app
                .api_json(Method::POST, "/api/v1/auth/signup-verifications/verify", Some(json!({ "email": email, "code": code, "invitationToken": null })), headers_with_ip(ip))
                .await;
            assert_eq!(verified.body["success"], json!(true));
            },
        )
        .await;
    })
    .await;
}

/// Rotating the client IP must not mint a fresh code-request budget.
#[tokio::test]
async fn request_signup_verification_limits_one_email_across_rotating_ips() {
    with_default_cloud_auth_config(async {
        with_rate_limit_test_app(
            "rate_limit_signup_verify_req_ip_rotation",
            &[("RATE_LIMIT_SIGNUP_VERIFY_REQUEST", "2")],
            |app| async move {
                let email = "signup-verify-req-rotate@example.com";

                for ip in ["203.0.113.31", "203.0.113.32"] {
                    let response = app
                        .api_json(
                            Method::POST,
                            "/api/v1/auth/signup-verifications",
                            Some(json!({ "email": email, "invitationToken": null })),
                            headers_with_ip(ip),
                        )
                        .await;
                    assert_eq!(response.body["success"], json!(true));
                }

                let blocked = app
                    .api_json(
                        Method::POST,
                        "/api/v1/auth/signup-verifications",
                        Some(json!({ "email": email, "invitationToken": null })),
                        headers_with_ip("203.0.113.33"),
                    )
                    .await;
                assert_handler_error(
                    &blocked.body,
                    RATE_LIMITED_CODE,
                    crate::shared::rate_limit::RATE_LIMITED_MESSAGE,
                );
            },
        )
        .await;
    })
    .await;
}

/// Rotating the email must not mint a fresh per-IP code-request budget either.
#[tokio::test]
async fn request_signup_verification_limits_one_ip_across_rotating_emails() {
    with_default_cloud_auth_config(async {
        with_rate_limit_test_app(
            "rate_limit_signup_verify_req_email_rotation",
            &[("RATE_LIMIT_SIGNUP_VERIFY_REQUEST", "2")],
            |app| async move {
                let ip = "203.0.113.41";

                for email in ["sv-rot-a@example.com", "sv-rot-b@example.com"] {
                    let response = app
                        .api_json(
                            Method::POST,
                            "/api/v1/auth/signup-verifications",
                            Some(json!({ "email": email, "invitationToken": null })),
                            headers_with_ip(ip),
                        )
                        .await;
                    assert_eq!(response.body["success"], json!(true));
                }

                let blocked = app
                    .api_json(
                        Method::POST,
                        "/api/v1/auth/signup-verifications",
                        Some(json!({ "email": "sv-rot-c@example.com", "invitationToken": null })),
                        headers_with_ip(ip),
                    )
                    .await;
                assert_handler_error(
                    &blocked.body,
                    RATE_LIMITED_CODE,
                    crate::shared::rate_limit::RATE_LIMITED_MESSAGE,
                );
            },
        )
        .await;
    })
    .await;
}

#[tokio::test]
async fn start_login_is_rate_limited_per_ip() {
    with_default_cloud_auth_config(async {
        with_rate_limit_test_app(
            "rate_limit_start_login_ip",
            &[
                ("RATE_LIMIT_LOGIN_IP", "3"),
                ("RATE_LIMIT_LOGIN_EMAIL", "50"),
            ],
            |app| async move {
                let ephemeral = build_login_ephemeral_fixture();
                let email = "rl-login-ip@example.com";

                for _ in 0..3 {
                    let response = app
                        .api_json(
                            Method::POST,
                            "/api/v1/auth/login-attempts",
                            Some(
                                json!({ "email": email, "clientPublicKey": ephemeral.public_key }),
                            ),
                            headers_with_ip("203.0.113.10"),
                        )
                        .await;
                    assert!(response.body.is_object());
                }

                let blocked = app
                    .api_json(
                        Method::POST,
                        "/api/v1/auth/login-attempts",
                        Some(json!({ "email": email, "clientPublicKey": ephemeral.public_key })),
                        headers_with_ip("203.0.113.10"),
                    )
                    .await;
                assert_handler_error(
                    &blocked.body,
                    RATE_LIMITED_CODE,
                    crate::shared::rate_limit::RATE_LIMITED_MESSAGE,
                );

                // A different IP is unaffected.
                let other_ip = app
                    .api_json(
                        Method::POST,
                        "/api/v1/auth/login-attempts",
                        Some(json!({ "email": email, "clientPublicKey": ephemeral.public_key })),
                        headers_with_ip("203.0.113.99"),
                    )
                    .await;
                assert!(other_ip.body.is_object());
            },
        )
        .await;
    })
    .await;
}

/// Without `TRUST_PROXY_MODE`, `x-forwarded-for` is caller-controlled: if the
/// limiter keyed on it, rotating the header would mint a fresh per-IP budget on
/// every request. All spoofed values must collapse onto the same key instead.
#[tokio::test]
async fn start_login_ignores_forwarded_for_when_proxy_is_not_trusted() {
    with_default_cloud_auth_config(async {
        with_configured_auth_test_app(
            "rate_limit_start_login_spoofed_ip",
            &[
                ("TRUST_PROXY_MODE", "none"),
                ("RATE_LIMIT_LOGIN_IP", "3"),
                ("RATE_LIMIT_LOGIN_EMAIL", "50"),
            ],
            |app| async move {
                let ephemeral = build_login_ephemeral_fixture();
                let email = "rl-login-spoof@example.com";

                for index in 0..3 {
                    let response = app
                        .api_json(
                            Method::POST,
                            "/api/v1/auth/login-attempts",
                            Some(
                                json!({ "email": email, "clientPublicKey": ephemeral.public_key }),
                            ),
                            headers_with_ip(&format!("203.0.113.{index}")),
                        )
                        .await;
                    assert!(response.body.is_object());
                }

                // A fourth forged address does not escape the per-IP window.
                let blocked = app
                    .api_json(
                        Method::POST,
                        "/api/v1/auth/login-attempts",
                        Some(json!({ "email": email, "clientPublicKey": ephemeral.public_key })),
                        headers_with_ip("203.0.113.250"),
                    )
                    .await;
                assert_handler_error(
                    &blocked.body,
                    RATE_LIMITED_CODE,
                    crate::shared::rate_limit::RATE_LIMITED_MESSAGE,
                );
            },
        )
        .await;
    })
    .await;
}

#[tokio::test]
async fn start_login_is_rate_limited_per_email_across_ips_without_enumeration() {
    with_default_cloud_auth_config(async {
        with_rate_limit_test_app(
            "rate_limit_start_login_email",
            &[
                ("RATE_LIMIT_LOGIN_IP", "50"),
                ("RATE_LIMIT_LOGIN_EMAIL", "3"),
            ],
            |app| async move {
            let ephemeral = build_login_ephemeral_fixture();
            let unregistered = "rl-login-missing@example.com";

            // The per-email counter increments even for an account that does not exist,
            // across different IPs.
            for index in 0..3 {
                let response = app
                    .api_json(Method::POST, "/api/v1/auth/login-attempts", Some(json!({ "email": unregistered, "clientPublicKey": ephemeral.public_key })), headers_with_ip(&format!("198.51.100.{index}")))
                    .await;
                assert!(response.body.is_object());
            }
            let blocked = app
                .api_json(Method::POST, "/api/v1/auth/login-attempts", Some(json!({ "email": unregistered, "clientPublicKey": ephemeral.public_key })), headers_with_ip("198.51.100.200"))
                .await;
            assert_handler_error(
                &blocked.body,
                RATE_LIMITED_CODE,
                crate::shared::rate_limit::RATE_LIMITED_MESSAGE,
            );

            // Enumeration safety: registered and unregistered emails yield the same
            // response shape.
            let fixture = build_seeded_auth_account_fixture(&app.pool, "rl_login_enum").await;
            let registered_crypto = build_auth_crypto_fixture("rl-login-enum", "enum-password-123");
            query("UPDATE \"user\" SET srp_salt = $1, srp_verifier = $2 WHERE id = $3")
                .bind(&registered_crypto.srp_salt)
                .bind(&registered_crypto.srp_verifier)
                .bind(&fixture.user_id)
                .execute(&app.pool)
                .await
                .expect("registered account SRP fixture should update");
            let registered = app
                .api_json(Method::POST, "/api/v1/auth/login-attempts", Some(json!({ "email": fixture.email, "clientPublicKey": ephemeral.public_key })), headers_with_ip("198.51.100.240"))
                .await;
            let fresh_missing = app
                .api_json(Method::POST, "/api/v1/auth/login-attempts", Some(json!({ "email": "rl-login-fresh-missing@example.com", "clientPublicKey": ephemeral.public_key })), headers_with_ip("198.51.100.241"))
                .await;
            assert_eq!(
                object_keys(&registered.body),
                object_keys(&fresh_missing.body),
            );
            },
        )
        .await;
    })
    .await;
}

#[tokio::test]
async fn signup_is_rate_limited_per_ip_and_per_email() {
    with_default_cloud_auth_config(async {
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
                        // Rejected for a non-rate-limit reason (missing verification), but counted.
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
    })
    .await;
}

#[tokio::test]
async fn request_recovery_verification_is_rate_limited() {
    with_default_cloud_auth_config(async {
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
                    assert_eq!(response.body["success"], json!(true));
                }

                let blocked = app
                    .api_json(
                        Method::POST,
                        "/api/v1/auth/recovery-verifications",
                        Some(json!({ "email": fixture.email })),
                        headers_with_ip("192.0.2.55"),
                    )
                    .await;
                assert_handler_error(
                    &blocked.body,
                    RATE_LIMITED_CODE,
                    crate::shared::rate_limit::RATE_LIMITED_MESSAGE,
                );
            },
        )
        .await;
    })
    .await;
}

/// Rotating the client IP must not mint a fresh budget: the email dimension is
/// keyed on the email hash alone, so it still trips.
#[tokio::test]
async fn request_recovery_verification_limits_one_email_across_rotating_ips() {
    with_default_cloud_auth_config(async {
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
                    assert_eq!(response.body["success"], json!(true));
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
                assert_handler_error(
                    &blocked.body,
                    RATE_LIMITED_CODE,
                    crate::shared::rate_limit::RATE_LIMITED_MESSAGE,
                );
            },
        )
        .await;
    })
    .await;
}

/// Rotating the email must not mint a fresh budget either: the IP dimension is
/// keyed on the client IP alone, so a single source still trips.
#[tokio::test]
async fn request_recovery_verification_limits_one_ip_across_rotating_emails() {
    with_default_cloud_auth_config(async {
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
                    assert_eq!(response.body["success"], json!(true));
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
                assert_handler_error(
                    &blocked.body,
                    RATE_LIMITED_CODE,
                    crate::shared::rate_limit::RATE_LIMITED_MESSAGE,
                );
            },
        )
        .await;
    })
    .await;
}

fn signup_params(crypto: &AuthCryptoFixture, email: &str) -> serde_json::Value {
    json!({
        "email": email,
        "signupVerificationToken": "invalid-token",
        "name": "Rate Limit Signup",
        "plan": "personal",
        "organizationName": null,
        "secretKeyHint": crypto.secret_key_hint,
        "srpSalt": crypto.srp_salt,
        "srpVerifier": crypto.srp_verifier,
        "publicKey": crypto.public_key,
        "encryptedPrivateKey": crypto.encrypted_private_key,
        "encryptedMasterKey": crypto.encrypted_master_key,
        "recoveryKeyHint": crypto.recovery_key_hint,
        "encryptedVaultKey": crypto.encrypted_vault_key,
        "kdfParams": floor_kdf_params_json(),
    })
}

// ---------------------------------------------------------------------------
// KDF-agility helpers + tests
// ---------------------------------------------------------------------------

/// Insert a login-capable user directly, with a real (hex) SRP verifier/salt so
/// `startLogin` can build an ephemeral, and an explicit stored KDF work factor.
async fn insert_kdf_login_user(
    pool: &PgPool,
    user_id: &str,
    email: &str,
    crypto: &AuthCryptoFixture,
    kdf_iterations: i32,
) {
    query(
        "INSERT INTO \"user\" (id, name, email, email_verified, secret_key_hint, srp_salt, srp_verifier, public_key, encrypted_private_key, kdf_algorithm, kdf_iterations, kdf_schema_version) VALUES ($1, $2, $3, true, $4, $5, $6, $7, $8, 'pbkdf2-sha256', $9, 1)",
    )
    .bind(user_id)
    .bind(user_id)
    .bind(normalize_email(email))
    .bind(&crypto.secret_key_hint)
    .bind(&crypto.srp_salt)
    .bind(&crypto.srp_verifier)
    .bind(&crypto.public_key)
    .bind(&crypto.encrypted_private_key)
    .bind(kdf_iterations)
    .execute(pool)
    .await
    .expect("kdf login user should seed");
}

async fn start_login_ok(app: &ApiTestApp, email: &str) -> serde_json::Value {
    let ephemeral = build_login_ephemeral_fixture();
    let response = app
        .api_json(
            Method::POST,
            "/api/v1/auth/login-attempts",
            Some(json!({ "email": email, "clientPublicKey": ephemeral.public_key })),
            unauthenticated_json_headers(),
        )
        .await;
    response.assert_contract_status();
    response.body.clone()
}

async fn stored_kdf_row(pool: &PgPool, user_id: &str) -> (String, i32, i32) {
    sqlx::query_as::<_, (String, i32, i32)>(
        "SELECT kdf_algorithm, kdf_iterations, kdf_schema_version FROM \"user\" WHERE id = $1",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await
    .expect("kdf row should load")
}

#[tokio::test]
async fn start_login_known_and_unknown_emails_return_identical_kdf_profiles() {
    with_api_test_app("start_login_indistinguishable_kdf", |app| async move {
        let known = build_auth_crypto_fixture("kdf-known", "pw-known");
        insert_kdf_login_user(
            &app.pool,
            "kdf_user_known",
            "known-kdf@example.com",
            &known,
            600_000,
        )
        .await;

        let known_start = start_login_ok(&app, "known-kdf@example.com").await;
        let unknown_start = start_login_ok(&app, "unknown-kdf@example.com").await;
        assert_eq!(known_start["kdfParams"], unknown_start["kdfParams"]);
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
        assert_eq!(
            first["kdfParams"]["iterations"],
            json!(bittery_crypto_core::PBKDF2_ITERATIONS)
        );
        assert_eq!(first["kdfParams"]["algorithm"], json!("pbkdf2-sha256"));
        assert_eq!(first["kdfParams"]["schemaVersion"], json!(1));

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
            Some(json!({ "email": email, "clientPublicKey": ephemeral.public_key })),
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
        TEST_SRP_ITERATIONS,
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
/// blank until something else refills it. A personal team on the free plan proves the badge
/// is a property of *having a team*, which every user does, and never of paying for one.
#[tokio::test]
async fn finish_login_returns_the_team_badge_a_solo_account_shows() {
    with_api_test_app_state(
        "finish_login_team_badge",
        |state| with_test_config(state, &[("BITTERY_STORAGE_CDN_URL", TEST_CDN_URL)]),
        |app| async move {
            let crypto = build_auth_crypto_fixture("login-badge", "login-badge-password");
            insert_kdf_login_user(
                &app.pool,
                "login_badge_user",
                "login-badge@example.com",
                &crypto,
                CURRENT_KDF_ITERATIONS as i32,
            )
            .await;
            seed_team(
                &app.pool,
                "login_badge_team",
                "Solo Team",
                "login_badge_user",
                "personal",
                "free",
                "none",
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
        insert_kdf_login_user(
            &app.pool,
            "login_teamless_user",
            "login-teamless@example.com",
            &crypto,
            CURRENT_KDF_ITERATIONS as i32,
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
async fn signup_persists_only_the_exact_current_kdf_profile() {
    with_default_cloud_auth_config(async {
        with_api_test_app("signup_kdf_round_trip", |app| async move {
            let email = "kdf-signup@example.com";
            let crypto = build_auth_crypto_fixture("kdf-signup", "kdf-signup-pass");
            let signup_verification_token =
                issue_signup_verification_token(&app, email, None).await;

            let signup = app
                .api_json(
                    Method::POST,
                    "/api/v1/auth/signups",
                    Some(json!({
                        "email": email,
                        "signupVerificationToken": signup_verification_token,
                        "name": "KDF Signup User",
                        "plan": "personal",
                        "organizationName": null,
                        "secretKeyHint": crypto.secret_key_hint,
                        "srpSalt": crypto.srp_salt,
                        "srpVerifier": crypto.srp_verifier,
                        "publicKey": crypto.public_key,
                        "encryptedPrivateKey": crypto.encrypted_private_key,
                        "encryptedMasterKey": crypto.encrypted_master_key,
                        "recoveryKeyHint": crypto.recovery_key_hint,
                        "encryptedVaultKey": crypto.encrypted_vault_key,
                        "kdfParams": kdf_params_json(CURRENT_KDF_ITERATIONS),
                    })),
                    unauthenticated_json_headers(),
                )
                .await;
            signup.assert_contract_status();
            assert_eq!(signup.body["success"], json!(true));
            let user_id = signup.body["userId"]
                .as_str()
                .expect("signup should return a user id")
                .to_string();

            let (algorithm, iterations, schema_version) = stored_kdf_row(&app.pool, &user_id).await;
            assert_eq!(algorithm, "pbkdf2-sha256");
            assert_eq!(iterations, CURRENT_KDF_ITERATIONS as i32);
            assert_eq!(schema_version, 1);

            // Login echoes the stored params back for this user.
            let start = start_login_ok(&app, email).await;
            assert_eq!(
                start["kdfParams"]["iterations"],
                json!(CURRENT_KDF_ITERATIONS)
            );

            // Below-floor submission is rejected before the account is created.
            let below_floor = app
                .api_json(
                    Method::POST,
                    "/api/v1/auth/signups",
                    Some(json!({
                        "email": "kdf-weak@example.com",
                        "signupVerificationToken": "unused",
                        "name": "Weak KDF User",
                        "plan": "personal",
                        "organizationName": null,
                        "secretKeyHint": crypto.secret_key_hint,
                        "srpSalt": crypto.srp_salt,
                        "srpVerifier": crypto.srp_verifier,
                        "publicKey": crypto.public_key,
                        "encryptedPrivateKey": crypto.encrypted_private_key,
                        "encryptedMasterKey": crypto.encrypted_master_key,
                        "recoveryKeyHint": crypto.recovery_key_hint,
                        "encryptedVaultKey": crypto.encrypted_vault_key,
                        "kdfParams": kdf_params_json(310_000),
                    })),
                    unauthenticated_json_headers(),
                )
                .await;
            below_floor.assert_contract_status();
            assert_handler_error(&below_floor.body, "BAD_REQUEST", "Invalid KDF parameters");
        })
        .await;
    })
    .await;
}

#[tokio::test]
async fn change_password_rewrites_kdf_params_alongside_verifier() {
    with_api_test_app("change_password_kdf", |app| async move {
        let original = build_auth_crypto_fixture("kdf-change-orig", "orig-pass");
        insert_kdf_login_user(
            &app.pool,
            "kdf_change_user",
            "kdf-change@example.com",
            &original,
            CURRENT_KDF_ITERATIONS as i32,
        )
        .await;
        let session = app.issue_session("kdf_change_user").await;

        let next = build_auth_crypto_fixture("kdf-change-next", "next-pass");
        let change = app
            .api_json(
                Method::POST,
                "/api/v1/users/me/password-changes",
                Some(json!({
                    "srpSalt": next.srp_salt,
                    "srpVerifier": next.srp_verifier,
                    "encryptedPrivateKey": next.encrypted_private_key,
                    "encryptedVaultKeys": [],
                    "kdfParams": kdf_params_json(600_000),
                })),
                authenticated_json_headers(&session.token),
            )
            .await;
        change.assert_contract_status();
        assert_eq!(change.body["success"], json!(true));

        // Params written in the same transaction as the new verifier.
        let (algorithm, iterations, schema_version) =
            stored_kdf_row(&app.pool, "kdf_change_user").await;
        assert_eq!(algorithm, "pbkdf2-sha256");
        assert_eq!(iterations, 600_000);
        assert_eq!(schema_version, 1);

        // A subsequent login receives the new work factor.
        let start = start_login_ok(&app, "kdf-change@example.com").await;
        assert_eq!(start["kdfParams"]["iterations"], json!(600_000));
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
        let invalid_profiles = [
            kdf_params_json(310_000),
            kdf_params_json(1_200_001),
            kdf_params_json(u32::MAX),
            json!({
                "schemaVersion": 1,
                "algorithm": "PBKDF2-SHA256",
                "iterations": CURRENT_KDF_ITERATIONS,
            }),
            json!({
                "schemaVersion": 2,
                "algorithm": "pbkdf2-sha256",
                "iterations": CURRENT_KDF_ITERATIONS,
            }),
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
                    .api_json(
                        Method::POST,
                        path,
                        Some(payload),
                        authenticated_json_headers(&session.token),
                    )
                    .await;
                assert_handler_error(&response.body, "BAD_REQUEST", "Invalid KDF parameters");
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

/// The path, body and headers of such a change, which covers the Account's own Vault.
async fn credential_change(
    app: &ApiTestApp,
    fixture: &AuthAccountFixture,
    change: &str,
) -> (String, serde_json::Value, HeaderMap) {
    let next = build_auth_crypto_fixture("next", "next-pass");
    let mut body = json!({
        "srpSalt": next.srp_salt,
        "srpVerifier": next.srp_verifier,
        "encryptedPrivateKey": next.encrypted_private_key,
        "encryptedVaultKeys": [{ "vaultId": fixture.vault_id, "encryptedVaultKey": "rewrapped", "vaultKeyVersion": 1 }],
        "kdfParams": floor_kdf_params_json(),
    });
    if change == "recovery" {
        app.api_json(
            Method::POST,
            "/api/v1/auth/recovery-verifications",
            Some(json!({ "email": fixture.email })),
            unauthenticated_json_headers(),
        )
        .await;
        let code = latest_recovery_code(&app.pool, &fixture.email).await;
        let verified = app
            .api_json(
                Method::POST,
                "/api/v1/auth/recovery-verifications/verify",
                Some(json!({ "email": fixture.email, "code": code })),
                unauthenticated_json_headers(),
            )
            .await;
        body["recoveryToken"] = verified.body["recoveryToken"].clone();
        body["encryptedMasterKey"] = json!(next.encrypted_master_key);
        body["recoveryKeyHint"] = json!(next.recovery_key_hint);
        return (
            "/api/v1/auth/recovery-sessions/reset-password".to_owned(),
            body,
            unauthenticated_json_headers(),
        );
    }
    if change == "email-changes" {
        body["newEmail"] = json!("next@example.com");
    }
    if change == "secret-key-rotations" {
        body["secretKeyHint"] = json!(next.secret_key_hint);
    }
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
        with_default_cloud_auth_config(async {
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
        with_default_cloud_auth_config(async {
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
                    json!({ "vaultId": "created_vault", "encryptedVaultKey": "rewrapped too", "vaultKeyVersion": 1 }),
                );
                let complete = app.api_json(Method::POST, &path, Some(body), headers).await;

                assert_eq!(complete.status, StatusCode::OK, "{change}: {}", complete.body);
                let keys: Vec<String> = query_scalar(
                    "SELECT encrypted_vault_key FROM vault_key WHERE user_id = $1 ORDER BY vault_id",
                )
                .bind(&fixture.user_id)
                .fetch_all(&app.pool)
                .await
                .unwrap();
                assert_eq!(keys, ["rewrapped", "rewrapped too", "c2hhcmVk"], "{change}");
            })
            .await;
        })
        .await;
    }
}

/// Both requests were let in with a Session that the change ahead of them ends.
#[tokio::test]
async fn requests_that_wait_behind_a_credential_change_are_refused() {
    for change in NEW_MASTER_UNLOCK_KEY {
        with_default_cloud_auth_config(async {
            with_api_test_app("credential_change_waiting", |app| async move {
                let fixture = build_seeded_auth_account_fixture(&app.pool, "waiting").await;
                let (path, body, headers) = credential_change(&app, &fixture, change).await;
                let mut create_headers =
                    authenticated_json_headers(&app.issue_session(&fixture.user_id).await.token);
                create_headers.insert("idempotency-key", HeaderValue::from_static("create"));
                let recovery_key_headers =
                    authenticated_json_headers(&app.issue_session(&fixture.user_id).await.token);
                let barrier = crate::db::events::begin_sync_event_transaction(&app.pool)
                    .await
                    .unwrap();
                // Each one queues before the next is sent, and the lock goes to them in that order.
                let after = |waiting: i64| wait_for_advisory_waiters(&app.pool, waiting);

                let (changed, created, stored, ()) = tokio::join!(
                    app.api_json(Method::POST, &path, Some(body), headers),
                    async {
                        after(1).await;
                        app.api_json(
                            Method::PUT,
                            "/api/v1/vaults/late_vault",
                            Some(json!({ "name": "Late", "vaultType": "personal", "encryptedVaultKey": "{}", "icon": "lock" })),
                            create_headers,
                        )
                        .await
                    },
                    async {
                        after(2).await;
                        app.api_json(
                            Method::PUT,
                            "/api/v1/users/me/recovery-key",
                            Some(json!({ "encryptedMasterKey": "late", "recoveryKeyHint": "R1-LATE" })),
                            recovery_key_headers,
                        )
                        .await
                    },
                    async {
                        after(3).await;
                        barrier.commit().await.unwrap();
                    },
                );

                assert_eq!(changed.status, StatusCode::OK, "{change}: {}", changed.body);
                for refused in [created, stored] {
                    refused.assert_contract_status();
                    assert_eq!(refused.status, StatusCode::UNAUTHORIZED, "{change}: {}", refused.body);
                }
                let left: (i64, i64) = sqlx::query_as(
                    "SELECT (SELECT COUNT(*) FROM vault WHERE id = 'late_vault'), (SELECT COUNT(*) FROM \"user\" WHERE encrypted_master_key = 'late')",
                )
                .fetch_one(&app.pool)
                .await
                .unwrap();
                assert_eq!(left, (0, 0), "{change}");
            })
            .await;
        })
        .await;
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
async fn prove_login(
    app: &ApiTestApp,
    email: &str,
    crypto: &AuthCryptoFixture,
) -> (String, serde_json::Value) {
    let ephemeral = build_login_ephemeral_fixture();
    let started = app
        .api_json(
            Method::POST,
            "/api/v1/auth/login-attempts",
            Some(json!({ "email": email, "clientPublicKey": ephemeral.public_key })),
            unauthenticated_json_headers(),
        )
        .await;
    assert_eq!(started.status, StatusCode::CREATED, "{}", started.body);
    let proof = derive_login_proof(
        &ephemeral,
        started.body["salt"].as_str().unwrap(),
        started.body["serverPublicKey"].as_str().unwrap(),
        &crypto.auth_password,
        TEST_SRP_ITERATIONS,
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
        with_default_cloud_auth_config(async {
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
        })
        .await;
    }
}

/// The other order: the sign-in has checked the credentials, and the change waits for its Session.
#[tokio::test]
async fn a_credential_change_ends_the_session_of_a_sign_in_ahead_of_it() {
    for change in NEW_MASTER_UNLOCK_KEY {
        with_default_cloud_auth_config(async {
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
                        query("INSERT INTO session (id, user_id, expires_at, created_at, updated_at, last_active_at) VALUES ('ahead', $1, now() + interval '1 day', now(), now(), now())")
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
        with_default_cloud_auth_config(async {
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
                    "CREATE TRIGGER test_hold BEFORE UPDATE ON session FOR EACH ROW WHEN (OLD.id IS DISTINCT FROM NEW.id) EXECUTE FUNCTION test_hold()"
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
        })
        .await;
    }
}

#[tokio::test]
async fn travel_mode_stays_on_if_the_password_was_changed_after_the_proof() {
    with_default_cloud_auth_config(async {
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
                    Some(json!({ "hiddenVaultIds": [fixture.vault_id] })),
                    headers.clone(),
                )
                .await;
            assert_eq!(enabled.status, StatusCode::OK, "{}", enabled.body);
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
                query_scalar::<_, bool>("SELECT enabled FROM user_travel_mode")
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
    })
    .await;
}

#[tokio::test]
async fn change_password_rolls_back_credentials_and_vault_keys_after_late_failure() {
    with_api_test_app("change_password_kdf_rollback", |app| async move {
        let original = build_auth_crypto_fixture("kdf-rollback-orig", "orig-pass");
        insert_kdf_login_user(
            &app.pool,
            "kdf_rollback_user",
            "kdf-rollback@example.com",
            &original,
            CURRENT_KDF_ITERATIONS as i32,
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

        let before = sqlx::query_as::<_, (String, String, String, String, i32, i32)>(
            "SELECT srp_salt, srp_verifier, encrypted_private_key, kdf_algorithm, kdf_iterations, kdf_schema_version FROM \"user\" WHERE id = $1",
        )
        .bind("kdf_rollback_user")
        .fetch_one(&app.pool)
        .await
        .expect("credentials should load");
        let session = app.issue_session("kdf_rollback_user").await;
        let next = build_auth_crypto_fixture("kdf-rollback-next", "next-pass");
        let response = app
            .api_json(Method::POST, "/api/v1/users/me/password-changes", Some(json!({
                    "srpSalt": next.srp_salt,
                    "srpVerifier": next.srp_verifier,
                    "encryptedPrivateKey": next.encrypted_private_key,
                    "encryptedVaultKeys": [{
                        "vaultId": "kdf_rollback_vault",
                        "encryptedVaultKey": "replacement-vault-key", "vaultKeyVersion": 1,
                    }],
                    "kdfParams": floor_kdf_params_json(),
                })), authenticated_json_headers(&session.token))
            .await;
        assert_handler_error(
            &response.body,
            "INTERNAL_ERROR",
            "The server could not complete the request.",
        );

        let after = sqlx::query_as::<_, (String, String, String, String, i32, i32)>(
            "SELECT srp_salt, srp_verifier, encrypted_private_key, kdf_algorithm, kdf_iterations, kdf_schema_version FROM \"user\" WHERE id = $1",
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

#[tokio::test]
async fn empty_database_kdf_migration_succeeds() {
    use sqlx::migrate::Migrator;

    with_raw_test_db("kdf_empty_migration", |pool| async move {
        let migrations_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
        let migrator = Migrator::new(migrations_dir)
            .await
            .expect("migrator should load migration chain");
        migrator
            .run(&pool)
            .await
            .expect("empty database should accept KDF migration");
    })
    .await;
}

#[tokio::test]
async fn populated_legacy_database_kdf_migration_requires_reset() {
    use sqlx::migrate::{Migrate, Migrator};

    with_raw_test_db("kdf_reset_required", |pool| async move {
        let migrations_dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
        let migrator = Migrator::new(migrations_dir)
            .await
            .expect("migrator should load migration chain");

        // Pin the migration under test by name, not by max(version): deriving it
        // as "the newest migration" silently retargets this test at whatever
        // migration someone adds next, and it would still pass while no longer
        // exercising the KDF reset guard at all.
        // sqlx derives `description` from the filename slug, with `_` replaced by
        // spaces (`..._add_user_kdf_params.sql` -> "add user kdf params").
        const MIGRATION_NAME: &str = "add user kdf params";
        let migration_version = migrator
            .iter()
            .find(|migration| migration.description == MIGRATION_NAME)
            .unwrap_or_else(|| panic!("migration '{MIGRATION_NAME}' should exist in the chain"))
            .version;

        let mut conn = pool.acquire().await.expect("connection should acquire");
        conn.ensure_migrations_table("_sqlx_migrations")
            .await
            .expect("migrations table should initialize");

        // Apply everything BEFORE the KDF migration so the user table exists in
        // its legacy (pre-KDF-columns) shape.
        for migration in migrator.iter() {
            if migration.version < migration_version {
                conn.apply("_sqlx_migrations", migration)
                    .await
                    .expect("legacy migration should apply");
            }
        }

        // Insert a legacy-shaped row (no KDF columns yet).
        query(
            "INSERT INTO \"user\" (id, name, email, email_verified, srp_salt, srp_verifier, public_key, encrypted_private_key) VALUES ($1, $2, $3, true, $4, $5, $6, $7)",
        )
        .bind("legacy_kdf_user")
        .bind("Legacy User")
        .bind("legacy-kdf@example.com")
        .bind("salt")
        .bind("verifier")
        .bind("public-key")
        .bind("encrypted-private-key")
        .execute(&mut *conn)
        .await
        .expect("legacy user should insert");

        let migration = migrator
            .iter()
            .find(|migration| migration.version == migration_version)
            .expect("KDF migration should exist");
        let error = conn
            .apply("_sqlx_migrations", migration)
            .await
            .expect_err("populated legacy database must be reset first");
        assert!(error.to_string().contains("reset the database before applying the KDF migration"));
    })
    .await;
}
