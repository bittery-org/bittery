//! What administrators read about sign-ins, through the routes.
use std::time::Duration;

use axum::http::{Method, StatusCode};
use futures_util::future::join_all;
use serde_json::{json, Value};
use sqlx::{query, query_scalar, PgPool};
use time::OffsetDateTime;

use crate::{
    domains::auth::tests::{
        build_auth_crypto_fixture, build_login_ephemeral_fixture, derive_login_proof,
        headers_with_ip, insert_kdf_login_user, latest_recovery_code, with_rate_limit_test_app,
        AuthCryptoFixture, TEST_SRP_ITERATIONS,
    },
    test_support::{
        accept_log_entries, assign_user_to_team, authenticated_json_headers, seed_team, seed_user,
        ApiTestApp, ApiTestResponse,
    },
};

const BOB: &str = "bob@example.com";
const HOME: &str = "203.0.113.7";
const MANY: &[(&str, &str)] = &[
    ("RATE_LIMIT_LOGIN_IP", "1000"),
    ("RATE_LIMIT_LOGIN_EMAIL", "1000"),
    ("RATE_LIMIT_AUTH_IP", "1000"),
];

/// Alice owns the Team and Bob is a Member who can sign in.
async fn seed(pool: &PgPool) -> AuthCryptoFixture {
    let bob = build_auth_crypto_fixture("bob", "right-password");
    seed_user(pool, "alice", "Alice", "alice@example.com").await;
    insert_kdf_login_user(pool, "bob", BOB, &bob, 600_000).await;
    seed_team(pool, "team", "Team", "alice", "organization").await;
    assign_user_to_team(pool, "alice", "team", "owner").await;
    assign_user_to_team(pool, "bob", "team", "member").await;
    query("UPDATE \"user\" SET encrypted_master_key = 'sealed' WHERE id = 'bob'")
        .execute(pool)
        .await
        .unwrap();
    bob
}

async fn post(app: &ApiTestApp, path: &str, body: Value, from: &str) -> ApiTestResponse {
    let mut headers = headers_with_ip(from);
    headers.insert("user-agent", "Mozilla/5.0 Firefox/124.0".parse().unwrap());
    headers.insert("bittery-client-id", from.parse().unwrap());
    let path = format!("/api/v1/auth/{path}");
    let answer = app.api_json(Method::POST, &path, Some(body), headers).await;
    answer.assert_contract_status();
    answer
}

/// Without the right keys the proof is wrong. Each address is one device.
async fn sign_in(
    app: &ApiTestApp,
    email: &str,
    from: &str,
    keys: Option<&AuthCryptoFixture>,
) -> ApiTestResponse {
    let ephemeral = build_login_ephemeral_fixture();
    let start = json!({ "email": email, "clientPublicKey": ephemeral.public_key });
    let start = post(app, "login-attempts", start, from).await;
    assert_eq!(start.status, StatusCode::CREATED, "{}", start.body);
    let proof = keys.map_or("ab".repeat(32), |keys| {
        let server_key = start.body["serverPublicKey"].as_str().unwrap();
        derive_login_proof(
            &ephemeral,
            &keys.srp_salt,
            server_key,
            &keys.auth_password,
            TEST_SRP_ITERATIONS,
        )
    });
    let attempt = start.body["attemptId"].as_str().unwrap();
    let finish = json!({ "clientPublicKey": ephemeral.public_key, "clientProof": proof });
    post(
        app,
        &format!("login-attempts/{attempt}/finish"),
        finish,
        from,
    )
    .await
}

async fn log(app: &ApiTestApp, user: &str, filter: &str) -> ApiTestResponse {
    let session = app.issue_session(user).await;
    let headers = authenticated_json_headers(&session.token);
    let path = format!("/api/v1/audit-events?{filter}");
    app.api_json(Method::GET, &path, None, headers).await
}

/// Action, result and number of tries, the newest first.
async fn lines(app: &ApiTestApp, filter: &str) -> Vec<(String, String, Option<u64>)> {
    let answer = log(app, "alice", filter).await;
    let events = answer.body["events"].as_array().unwrap().iter();
    let text = |value: &Value| value.as_str().unwrap().to_owned();
    events
        .map(|event| {
            let tries = event["metadata"]["tries"].as_u64();
            (text(&event["action"]), text(&event["result"]), tries)
        })
        .collect()
}

fn line(action: &str, result: &str, tries: Option<u64>) -> (String, String, Option<u64>) {
    (action.to_owned(), result.to_owned(), tries)
}

/// No answer waits for the event of a try that failed.
async fn wait_for_tries(pool: &PgPool, action: &str, tries: i64) {
    let written = async {
        loop {
            let sum: i64 = query_scalar("SELECT coalesce(sum((metadata::jsonb->>'tries')::bigint), 0)::bigint FROM audit_log WHERE action = $1")
                .bind(action)
                .fetch_one(pool)
                .await
                .unwrap();
            if sum == tries {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let waited = tokio::time::timeout(Duration::from_secs(20), written).await;
    waited.unwrap_or_else(|_| panic!("{action} was not written {tries} times"));
}

#[tokio::test]
async fn an_administrator_reads_one_sign_in_and_thirty_tries_as_two_lines() {
    with_rate_limit_test_app("sign_in_log", MANY, |app| async move {
        let bob = seed(&app.pool).await;
        let signed_in = sign_in(&app, BOB, HOME, Some(&bob)).await;
        assert_eq!(signed_in.status, StatusCode::OK, "{}", signed_in.body);
        // Several at once count like one after the other.
        for _ in 0..5 {
            let tries = (0..6).map(|_| sign_in(&app, BOB, "198.51.100.9", None));
            for refused in join_all(tries).await {
                assert_eq!(refused.status, StatusCode::UNAUTHORIZED);
            }
        }
        let unknown = sign_in(&app, "nobody@example.com", "198.51.100.9", None).await;
        assert_eq!(unknown.status, StatusCode::UNAUTHORIZED);
        wait_for_tries(&app.pool, "sign_in_failed", 30).await;

        let failed = line("sign_in_failed", "failure", Some(30));
        let succeeded = line("sign_in", "success", None);
        assert_eq!(
            lines(&app, "actionGroup=auth").await,
            [failed.clone(), succeeded.clone()]
        );
        assert_eq!(
            lines(&app, "result=failure").await,
            std::slice::from_ref(&failed)
        );
        assert_eq!(
            lines(&app, "result=success").await,
            std::slice::from_ref(&succeeded)
        );
        let network = &log(&app, "alice", "result=failure").await.body["events"][0]["network"];
        assert_eq!(network["fullIp"], "198.51.100.9");
        assert_eq!(network["maskedUserAgent"], "Firefox");
        // Nothing about the address that belongs to nobody.
        let written: i64 = query_scalar("SELECT count(*) FROM audit_log")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(written, 2);
        assert_eq!(log(&app, "bob", "").await.status, StatusCode::FORBIDDEN);

        // Another address, and the same one after an hour of quiet, are lines of their own.
        sign_in(&app, BOB, HOME, None).await;
        wait_for_tries(&app.pool, "sign_in_failed", 31).await;
        query("UPDATE audit_log SET created_at = created_at - interval '61 minutes'")
            .execute(&app.pool)
            .await
            .unwrap();
        sign_in(&app, BOB, HOME, None).await;
        wait_for_tries(&app.pool, "sign_in_failed", 32).await;
        let once = line("sign_in_failed", "failure", Some(1));
        assert_eq!(
            lines(&app, "actionGroup=auth").await,
            [once.clone(), once, failed, succeeded]
        );
    })
    .await;
}

#[tokio::test]
async fn an_unknown_address_and_a_wrong_secret_are_answered_alike() {
    with_rate_limit_test_app("sign_in_log_alike", MANY, |app| async move {
        seed(&app.pool).await;
        // As long as this lasts nobody can write an event, and still everybody gets an answer.
        let mut busy = app.pool.begin().await.unwrap();
        query("LOCK TABLE audit_log IN ACCESS EXCLUSIVE MODE")
            .execute(&mut *busy)
            .await
            .unwrap();
        let tried = async |email: &str| {
            let password = sign_in(&app, email, HOME, None).await;
            let code = json!({ "email": email, "code": "000000" });
            let code = post(&app, "recovery-verifications/verify", code, HOME).await;
            [password, code].map(|answer| {
                let mut body = answer.body;
                for own in ["requestId", "instance"] {
                    body.as_object_mut().unwrap().remove(own);
                }
                (answer.status, body)
            })
        };
        let answers = async { (tried(BOB).await, tried("nobody@example.com").await) };
        let (known, unknown) = tokio::time::timeout(Duration::from_secs(20), answers)
            .await
            .expect("no answer waits for the log");

        assert_eq!(known, unknown);
        assert_eq!(known[0].0, StatusCode::UNAUTHORIZED);
        busy.rollback().await.unwrap();
        wait_for_tries(&app.pool, "sign_in_failed", 1).await;
        wait_for_tries(&app.pool, "recovery_code_failed", 1).await;
    })
    .await;
}

#[tokio::test]
async fn recovery_with_a_code_is_in_the_log_too() {
    let limits = &[("RATE_LIMIT_RECOVERY_VERIFY_MAX", "3")];
    with_rate_limit_test_app("sign_in_log_recovery", limits, |app| async move {
        seed(&app.pool).await;
        let ask = json!({ "email": BOB });
        post(&app, "recovery-verifications", ask.clone(), HOME).await;
        let right = latest_recovery_code(&app.pool, BOB).await;
        let enter = async |code: &str| {
            let body = json!({ "email": BOB, "code": code });
            post(&app, "recovery-verifications/verify", body, HOME).await
        };
        let wrong = if right == "000000" {
            "000001"
        } else {
            "000000"
        };
        enter(wrong).await;
        enter(wrong).await;
        wait_for_tries(&app.pool, "recovery_code_failed", 2).await;
        assert_eq!(enter(&right).await.body["success"], true);
        post(&app, "recovery-verifications", ask, HOME).await;
        for _ in 0..3 {
            enter(wrong).await;
        }
        wait_for_tries(&app.pool, "recovery_verification_locked", 1).await;

        let mut lines = lines(&app, "actionGroup=auth").await;
        lines.sort();
        let [failed, locked] = ["recovery_code_failed", "recovery_verification_locked"];
        assert_eq!(
            lines,
            [
                line("recovery_code_accepted", "success", None),
                line(failed, "failure", Some(4)),
                line(locked, "failure", Some(1)),
            ]
        );
    })
    .await;
}

#[tokio::test]
async fn a_sign_in_shows_when_the_last_try_was() {
    with_rate_limit_test_app("sign_in_log_time", MANY, |app| async move {
        seed(&app.pool).await;
        sign_in(&app, BOB, HOME, None).await;
        wait_for_tries(&app.pool, "sign_in_failed", 1).await;
        query("UPDATE audit_log SET created_at = created_at - interval '50 minutes'")
            .execute(&app.pool)
            .await
            .unwrap();
        let before = OffsetDateTime::now_utc();
        sign_in(&app, BOB, HOME, None).await;
        wait_for_tries(&app.pool, "sign_in_failed", 2).await;
        let last: OffsetDateTime = query_scalar("SELECT created_at FROM audit_log")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert!(last >= before - time::Duration::seconds(5));
    })
    .await;
}

#[tokio::test]
async fn unlocking_a_device_is_no_sign_in() {
    with_rate_limit_test_app("sign_in_log_unlock", MANY, |app| async move {
        let bob = seed(&app.pool).await;
        for from in [HOME, HOME, "198.51.100.9", HOME] {
            let opened = sign_in(&app, BOB, from, Some(&bob)).await;
            assert_eq!(opened.status, StatusCode::OK, "{}", opened.body);
        }
        let signed_in = line("sign_in", "success", None);
        assert_eq!(
            lines(&app, "").await,
            [signed_in.clone(), signed_in.clone()]
        );

        // Signed out, the same device signs in again.
        query("DELETE FROM session WHERE client_id = $1")
            .bind(HOME)
            .execute(&app.pool)
            .await
            .unwrap();
        sign_in(&app, BOB, HOME, Some(&bob)).await;
        assert_eq!(lines(&app, "").await.len(), 3);
    })
    .await;
}

#[tokio::test]
async fn a_sign_in_or_a_recovery_code_that_cannot_be_logged_did_not_happen() {
    with_rate_limit_test_app("sign_in_unlogged", MANY, |app| async move {
        let bob = seed(&app.pool).await;
        let sessions = || {
            query_scalar::<_, i64>("SELECT count(*) FROM session WHERE user_id = 'bob'")
                .fetch_one(&app.pool)
        };
        let request = json!({ "email": BOB });
        let sent = post(&app, "recovery-verifications", request, HOME).await;
        assert_eq!(sent.status, StatusCode::OK, "{}", sent.body);
        let code = json!({ "email": BOB, "code": latest_recovery_code(&app.pool, BOB).await });
        let recover = || {
            post(
                &app,
                "recovery-verifications/verify",
                code.clone(),
                HOME,
            )
        };

        accept_log_entries(&app, "audit_log", false).await;
        let refused = sign_in(&app, BOB, HOME, Some(&bob)).await;
        assert_eq!(refused.status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(sessions().await.unwrap(), 0);
        assert_eq!(recover().await.status, StatusCode::INTERNAL_SERVER_ERROR);

        accept_log_entries(&app, "audit_log", true).await;
        let accepted = sign_in(&app, BOB, HOME, Some(&bob)).await;
        assert_eq!(accepted.status, StatusCode::OK, "{}", accepted.body);
        assert_eq!(recover().await.body["success"], json!(true));
    })
    .await;
}
