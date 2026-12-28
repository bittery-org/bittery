//! Changing the email address of an Account, through the routes.
use axum::http::{Method, StatusCode};
use serde_json::{json, Value};
use sqlx::{query_as, query_scalar, PgPool};

use super::tests::email_change_code;
use crate::test_support::{
    authenticated_json_headers, overtaken_by, seed_user, with_api_test_app,
    with_api_test_app_state, with_test_config, ApiTestApp, ApiTestResponse,
};

const NEW: &str = "alice@new.example.com";

async fn seed(pool: &PgPool) {
    seed_user(pool, "alice", "Alice", "alice@example.com").await;
    seed_user(pool, "bob", "Bob", "bob@example.com").await;
}

async fn send(app: &ApiTestApp, user: &str, path: &str, body: Value) -> ApiTestResponse {
    let session = app.issue_session(user).await;
    let headers = authenticated_json_headers(&session.token);
    let path = format!("/api/v1/users/me/{path}");
    let answer = app
        .api_json_proved(Method::POST, &path, Some(body), headers)
        .await;
    answer.assert_contract_status();
    answer
}

async fn request_code(app: &ApiTestApp, user: &str, new_email: &str) -> ApiTestResponse {
    send(
        app,
        user,
        "email-change-codes",
        json!({ "newEmail": new_email }),
    )
    .await
}

async fn change(app: &ApiTestApp, user: &str, new_email: &str, code: Value) -> ApiTestResponse {
    let body = json!({
        "newEmail": new_email, "code": code, "srpSalt": "aa", "srpVerifier": "bb",
        "encryptedPrivateKey": "private", "encryptedVaultKeys": [],
        "kdfParams": crate::test_support::current_kdf_params()
    });
    send(app, user, "email-changes", body).await
}

/// The address and whether it is confirmed.
async fn email_of(pool: &PgPool, user: &str) -> (String, bool) {
    query_as("SELECT email, email_verified FROM \"user\" WHERE id = $1")
        .bind(user)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// What an answer tells the person.
fn told(answer: &ApiTestResponse) -> (StatusCode, Value, Value) {
    let field = |name: &str| answer.body[name].clone();
    (answer.status, field("code"), field("detail"))
}

fn wrong_code() -> (StatusCode, Value, Value) {
    (
        StatusCode::BAD_REQUEST,
        json!("BAD_REQUEST"),
        json!("Invalid or expired verification code"),
    )
}

/// A code that is not the right one.
fn another_code(code: &str) -> Value {
    json!(if code == "123456" { "654321" } else { "123456" })
}

#[tokio::test]
async fn the_code_from_the_new_address_changes_it_once() {
    let limits = |state| with_test_config(state, &[("RATE_LIMIT_ACCOUNT_MUTATION", "100")]);
    with_api_test_app_state("email_change_code", limits, |app| async move {
        seed(&app.pool).await;
        let code = email_change_code(&app, "alice", NEW).await.unwrap();

        for missing_or_wrong in [Value::Null, json!(""), json!("12345"), another_code(&code)] {
            let refused = change(&app, "alice", NEW, missing_or_wrong).await;
            assert_eq!(told(&refused), wrong_code());
        }
        assert_eq!(email_of(&app.pool, "alice").await.0, "alice@example.com");
        // Another address, or another person, cannot use this code.
        let elsewhere = change(&app, "alice", "typo@new.example.com", json!(code)).await;
        assert_eq!(told(&elsewhere), wrong_code());
        let somebody_else = change(&app, "bob", NEW, json!(code)).await;
        assert_eq!(told(&somebody_else), wrong_code());

        let changed = change(&app, "alice", " Alice@NEW.example.com ", json!(code)).await;
        assert_eq!(changed.status, StatusCode::OK, "{}", changed.body);
        assert_eq!(email_of(&app.pool, "alice").await, (NEW.into(), true));

        let back = change(&app, "alice", NEW, json!(code)).await;
        assert_eq!(told(&back), wrong_code());
    })
    .await;
}

/// The person pressed twice, or two tabs sent the same change.
#[tokio::test]
async fn a_code_that_was_just_used_changes_nothing() {
    with_api_test_app("email_change_overtaken", |app| async move {
        seed(&app.pool).await;
        let code = email_change_code(&app, "alice", NEW).await.unwrap();

        let answer = overtaken_by(
            &app.pool,
            "UPDATE verification_code SET used_at = now()",
            change(&app, "alice", NEW, json!(code)),
        )
        .await;

        assert_eq!(told(&answer), wrong_code());
        assert_eq!(email_of(&app.pool, "alice").await.0, "alice@example.com");
    })
    .await;
}

/// Core sends the change again with the same code when a Vault got a new key meanwhile.
#[tokio::test]
async fn a_change_that_was_undone_leaves_the_code_usable() {
    const NEW_VAULT: &str = r#"WITH created AS (INSERT INTO vault (id, name, type, created_by_id) VALUES ('created', 'Created', 'personal', 'alice') RETURNING id) INSERT INTO vault_key (id, vault_id, user_id, encrypted_vault_key, role) SELECT 'created', id, 'alice', '{"version":1}', 'owner' FROM created"#;
    with_api_test_app("email_change_undone", |app| async move {
        seed(&app.pool).await;
        let code = email_change_code(&app, "alice", NEW).await.unwrap();

        let undone = overtaken_by(
            &app.pool,
            NEW_VAULT,
            change(&app, "alice", NEW, json!(code)),
        )
        .await;
        assert_eq!(undone.body["code"], "VAULT_KEY_SUPERSEDED");
        sqlx::query("DELETE FROM vault")
            .execute(&app.pool)
            .await
            .unwrap();

        let changed = change(&app, "alice", NEW, json!(code)).await;
        assert_eq!(changed.status, StatusCode::OK, "{}", changed.body);
    })
    .await;
}

/// Alice tries addresses to find out who has an Account. Bob does, and nobody has the other one.
#[tokio::test]
async fn no_answer_tells_whether_an_address_has_an_account() {
    for limit in ["3", "100"] {
        let mut answers = Vec::new();
        for email in ["bob@example.com", "nobody@example.com"] {
            let limits = |state| {
                with_test_config(
                    state,
                    &[
                        ("RATE_LIMIT_RECOVERY_VERIFY_MAX", limit),
                        ("RATE_LIMIT_ACCOUNT_MUTATION", "100"),
                    ],
                )
            };
            let seen = with_api_test_app_state("email_change_unknown", limits, |app| async move {
                seed(&app.pool).await;
                let requested = request_code(&app, "alice", email).await;
                assert_eq!(requested.body, json!({ "codeRequired": true }));
                let mut seen = vec![told(&requested)];
                for _ in 0..7 {
                    seen.push(told(&change(&app, "alice", email, json!("000000")).await));
                }
                assert_eq!(email_of(&app.pool, "alice").await.0, "alice@example.com");
                seen
            })
            .await;
            answers.push(seen);
        }
        assert_eq!(answers[0], answers[1]);
        let is_locked = answers[0].last().unwrap().0 == StatusCode::TOO_MANY_REQUESTS;
        assert_eq!(is_locked, limit == "3");
    }
}

#[tokio::test]
async fn an_address_that_somebody_took_meanwhile_stays_theirs() {
    with_api_test_app("email_change_taken", |app| async move {
        seed(&app.pool).await;
        let code = email_change_code(&app, "alice", NEW).await.unwrap();

        let answer = overtaken_by(
            &app.pool,
            "UPDATE \"user\" SET email = 'alice@new.example.com' WHERE id = 'bob'",
            change(&app, "alice", NEW, json!(code)),
        )
        .await;

        assert_eq!(told(&answer), wrong_code());
        assert_eq!(email_of(&app.pool, "alice").await.0, "alice@example.com");
        assert_eq!(email_of(&app.pool, "bob").await.0, NEW);
    })
    .await;
}

#[tokio::test]
async fn too_many_wrong_codes_make_the_right_one_worthless() {
    let limits = |state| {
        with_test_config(
            state,
            &[
                ("RATE_LIMIT_RECOVERY_VERIFY_MAX", "3"),
                ("RATE_LIMIT_ACCOUNT_MUTATION", "100"),
            ],
        )
    };
    with_api_test_app_state("email_change_lockout", limits, |app| async move {
        seed(&app.pool).await;
        let code = email_change_code(&app, "alice", NEW).await.unwrap();
        for _ in 0..3 {
            change(&app, "alice", NEW, another_code(&code)).await;
        }

        let locked = change(&app, "alice", NEW, json!(code)).await;

        assert_eq!(locked.status, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(email_of(&app.pool, "alice").await.0, "alice@example.com");
    })
    .await;
}

#[tokio::test]
async fn nobody_can_have_an_address_flooded_with_codes() {
    let limits = |state| with_test_config(state, &[("RATE_LIMIT_RECOVERY_REQUEST", "2")]);
    with_api_test_app_state("email_change_flood", limits, |app| async move {
        seed(&app.pool).await;
        seed_user(&app.pool, "carol", "Carol", "carol@example.com").await;
        for (user, email, expected) in [
            ("alice", NEW, StatusCode::OK),
            ("bob", NEW, StatusCode::OK),
            // The address has had enough, whoever asks. Then Alice has, whichever address she names.
            ("carol", NEW, StatusCode::TOO_MANY_REQUESTS),
            ("alice", "second@example.com", StatusCode::OK),
            ("alice", "third@example.com", StatusCode::TOO_MANY_REQUESTS),
        ] {
            let answer = request_code(&app, user, email).await;
            assert_eq!(answer.status, expected, "{user} {email}");
        }
    })
    .await;
}

#[tokio::test]
async fn a_code_is_sent_only_with_the_password_and_to_an_address() {
    with_api_test_app("email_change_request", |app| async move {
        seed(&app.pool).await;
        for no_address in ["", "alice", "@example.com", "alice@", "a b@example.com"] {
            let refused = request_code(&app, "alice", no_address).await;
            assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{no_address}");
        }
        let session = app.issue_session("alice").await;
        let proof_of_bob = app.proof("bob").await;
        for (body, status) in [
            (json!({ "newEmail": NEW }), StatusCode::UNPROCESSABLE_ENTITY),
            (
                json!({ "newEmail": NEW, "proof": proof_of_bob }),
                StatusCode::UNAUTHORIZED,
            ),
        ] {
            let headers = authenticated_json_headers(&session.token);
            let path = "/api/v1/users/me/email-change-codes";
            let refused = app.api_json(Method::POST, path, Some(body), headers).await;
            assert_eq!(refused.status, status, "{}", refused.body);
        }
        let codes: i64 = query_scalar("SELECT COUNT(*) FROM verification_code")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(codes, 0);
    })
    .await;
}

#[tokio::test]
async fn a_server_without_mail_changes_the_address_without_a_code() {
    let without_mail =
        |state| with_test_config(state, &[("BITTERY_ENABLE_DEV_AUTH_STUBS", "false")]);
    with_api_test_app_state("email_change_no_mail", without_mail, |app| async move {
        seed(&app.pool).await;
        let requested = request_code(&app, "alice", NEW).await;
        assert_eq!(requested.body, json!({ "codeRequired": false }));

        let taken = change(&app, "alice", "bob@example.com", Value::Null).await;
        assert_eq!(taken.status, StatusCode::BAD_REQUEST);
        assert_eq!(taken.body["detail"], "The email address was not changed");
        let changed = change(&app, "alice", NEW, Value::Null).await;

        assert_eq!(changed.status, StatusCode::OK, "{}", changed.body);
        assert_eq!(email_of(&app.pool, "alice").await, (NEW.into(), false));
    })
    .await;
}
