//! What a locked Account can still do, through the routes.
use axum::http::{Method, StatusCode};
use serde_json::{json, Value};
use sqlx::{query, query_scalar};

use super::tests::{
    build_auth_crypto_fixture, build_auth_invitation_fixture, latest_recovery_code, prove_login,
    signup_ids, unauthenticated_json_headers, AuthCryptoFixture,
};
use crate::domains::auth::email::emailed_code_capture;
use crate::test_support::{
    authenticated_json_headers, own_vault_key, seed_item, wait_for_advisory_waiters,
    with_api_test_app, ApiTestApp, ApiTestResponse, LiveTab,
};

const TEAM: &str = "auth_invite_team_lock";
const OWNER: &str = "auth_inviter_lock";

struct Invited {
    id: String,
    email: String,
    token: String,
    crypto: AuthCryptoFixture,
}

/// Somebody whose Account was made with an Invitation of the Team.
async fn invited(app: &ApiTestApp) -> Invited {
    let fixture = build_auth_invitation_fixture(&app.pool, "lock").await;
    let crypto = build_auth_crypto_fixture("lock", "lock-pass");
    let (user_id, vault_id) = signup_ids();
    let body = json!({
        "invitationToken": fixture.invitation_token,
        "userId": user_id,
        "vaultId": vault_id,
        "vaultName": "Personal",
    "serverName": crate::test_support::TEST_SERVER_NAME,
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
        "kdfParams": crate::test_support::current_kdf_params(),
    });
    let signup = post(app, "/api/v1/auth/signups", body).await;
    assert!(signup.status.is_success(), "{}", signup.body);
    let id: String = query_scalar("SELECT id FROM \"user\" WHERE email = $1")
        .bind(&fixture.invited_email)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    Invited {
        token: app.issue_session(&id).await.token,
        id,
        email: fixture.invited_email,
        crypto,
    }
}

async fn post(app: &ApiTestApp, path: &str, body: Value) -> ApiTestResponse {
    let answer = app
        .api_json(
            Method::POST,
            path,
            Some(body),
            unauthenticated_json_headers(),
        )
        .await;
    answer.assert_contract_status();
    answer
}

async fn sign_in(app: &ApiTestApp, person: &Invited) -> ApiTestResponse {
    let (attempt, proof) = prove_login(app, &person.email, &person.crypto).await;
    let path = format!("/api/v1/auth/login-attempts/{attempt}/finish");
    post(app, &path, proof).await
}

async fn as_owner(app: &ApiTestApp, method: Method, path: &str) -> ApiTestResponse {
    let session = app.issue_session(OWNER).await;
    let headers = authenticated_json_headers(&session.token);
    let answer = app.api_json(method, path, None, headers).await;
    answer.assert_contract_status();
    answer
}

async fn lock(app: &ApiTestApp, person: &Invited) -> ApiTestResponse {
    let path = format!(
        "/api/v1/teams/{TEAM}/members/{}?lockAccount=true",
        person.id
    );
    as_owner(app, Method::DELETE, &path).await
}

async fn ask_for_code(app: &ApiTestApp, email: &str) {
    let path = "/api/v1/auth/recovery-verifications";
    let asked = post(app, path, json!({ "email": email })).await;
    assert_eq!(asked.body["codeRequired"], json!(true), "{}", asked.body);
}

#[tokio::test]
async fn a_locked_account_gets_no_session_until_it_is_unlocked() {
    with_api_test_app("locked_account", |app| async move {
        let person = invited(&app).await;
        let own: String = query_scalar("SELECT id FROM vault WHERE created_by_id = $1")
            .bind(&person.id)
            .fetch_one(&app.pool)
            .await
            .unwrap();
        seed_item(&app.pool, "mine", &own, "login", "data", "iv", &person.id).await;
        query("INSERT INTO share_link (id, item_id, created_by_id, token_hash, status, encrypted_item_data, encryption_iv, expires_at) VALUES ('link', 'mine', $1, 'hash', 'active', 'data', 'iv', now() + interval '1 day')")
            .bind(&person.id)
            .execute(&app.pool)
            .await
            .unwrap();
        // A code from before does not help either.
        ask_for_code(&app, &person.email).await;
        let code = latest_recovery_code(&app.pool, &person.email).await;
        let mut live = LiveTab::with_token(&app, person.token.clone()).await;

        let locked = lock(&app, &person).await;

        assert_eq!(locked.status, StatusCode::OK, "{}", locked.body);
        live.is_closed_by_the_server().await;
        let headers = authenticated_json_headers(&person.token);
        let old = app.api_json(Method::GET, "/api/v1/users/me", None, headers).await;
        assert_eq!(old.status, StatusCode::UNAUTHORIZED);
        let link: (String, Option<String>) =
            sqlx::query_as("SELECT status::text, encrypted_item_data FROM share_link")
                .fetch_one(&app.pool)
                .await
                .unwrap();
        assert_eq!(link, ("revoked".to_owned(), None));

        let refused = sign_in(&app, &person).await;
        assert_eq!(refused.status, StatusCode::FORBIDDEN);
        assert_eq!(refused.body["code"], "ACCOUNT_LOCKED");
        // Whoever does not know the password learns nothing.
        let stranger = Invited {
            crypto: build_auth_crypto_fixture("lock", "wrong-pass"),
            id: person.id.clone(),
            email: person.email.clone(),
            token: String::new(),
        };
        let wrong = sign_in(&app, &stranger).await;
        assert_eq!(wrong.status, StatusCode::UNAUTHORIZED, "{}", wrong.body);

        let verify = "/api/v1/auth/recovery-verifications/verify";
        let body = json!({ "email": person.email, "code": code });
        let recovered = post(&app, verify, body).await;
        assert_eq!(recovered.body["success"], json!(false), "{}", recovered.body);
        ask_for_code(&app, &person.email).await;
        let newest: String = query_scalar("SELECT id FROM verification_code WHERE purpose = 'recovery' ORDER BY created_at DESC LIMIT 1")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        let sent = emailed_code_capture::latest(&newest);
        assert!(sent.is_none_or(|sent| sent == code), "no new code is sent");

        let path = format!("/api/v1/teams/{TEAM}/locked-accounts/{}", person.id);
        let unlocked = as_owner(&app, Method::DELETE, &path).await;
        assert_eq!(unlocked.status, StatusCode::OK, "{}", unlocked.body);
        let back = sign_in(&app, &person).await;
        assert_eq!(back.status, StatusCode::OK, "{}", back.body);
        let headers = authenticated_json_headers(back.body["token"].as_str().unwrap());
        let path = "/api/v1/sync/bootstrap?phase=items";
        let items = app.api_json(Method::GET, path, None, headers).await;
        assert_eq!(items.body["items"].as_array().unwrap().len(), 1, "{}", items.body);
        let team: String = query_scalar("SELECT t.type::text FROM \"user\" u JOIN team t ON t.id = u.team_id WHERE u.id = $1")
            .bind(&person.id)
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(team, "personal", "the Team does not come back");
    })
    .await;
}

/// The person has proved the password, and the lock commits before their Session is stored.
#[tokio::test]
async fn a_sign_in_that_overlaps_the_lock_gets_no_session() {
    with_api_test_app("lock_overlap", |app| async move {
        let person = invited(&app).await;
        for statement in [
            "CREATE FUNCTION test_hold_lock() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock(hashtext('test-hold-lock')); RETURN NEW; END $$",
            "CREATE TRIGGER test_hold_lock BEFORE INSERT ON account_lock FOR EACH ROW EXECUTE FUNCTION test_hold_lock()",
        ] {
            query(statement).execute(&app.pool).await.unwrap();
        }
        let mut barrier = app.pool.begin().await.unwrap();
        query("SELECT pg_advisory_xact_lock(hashtext('test-hold-lock'))")
            .execute(&mut *barrier)
            .await
            .unwrap();

        let (locked, signed_in, ()) = tokio::join!(
            lock(&app, &person),
            async {
                wait_for_advisory_waiters(&app.pool, 1).await;
                sign_in(&app, &person).await
            },
            async {
                // The lock goes on once the sign-in waits for it, or has had the time to pass it.
                for _ in 0..300 {
                    let waiting: i64 = query_scalar("SELECT COUNT(*) FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock'")
                        .fetch_one(&app.pool)
                        .await
                        .unwrap();
                    if waiting == 2 {
                        break;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                }
                barrier.commit().await.unwrap();
            },
        );

        assert_eq!(locked.status, StatusCode::OK, "{}", locked.body);
        assert_eq!(signed_in.status, StatusCode::FORBIDDEN, "{}", signed_in.body);
        let sessions: i64 = query_scalar("SELECT COUNT(*) FROM session WHERE user_id = $1")
            .bind(&person.id)
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(sessions, 0);
    })
    .await;
}
