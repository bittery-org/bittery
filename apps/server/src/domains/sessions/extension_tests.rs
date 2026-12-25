//! The desktop app signs the browser extension in, through the routes.
use axum::http::{Method, StatusCode};
use serde_json::{json, Value};
use sqlx::{query, query_scalar};

use crate::test_support::{
    assign_user_to_team, authenticated_json_headers, seed_team, seed_user, with_api_test_app,
    ApiTestApp, ApiTestResponse,
};

const BROWSER: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/160.0.0.0 Safari/537.36";

async fn call(
    app: &ApiTestApp,
    token: &str,
    method: Method,
    path: &str,
    body: Option<Value>,
) -> ApiTestResponse {
    let headers = authenticated_json_headers(token);
    let path = format!("/api/v1/{path}");
    let answer = app.api_json(method, &path, body, headers).await;
    answer.assert_contract_status();
    answer
}

async fn sign_in(app: &ApiTestApp, token: &str, client_id: &str) -> ApiTestResponse {
    let body = json!({ "clientId": client_id, "userAgent": BROWSER });
    let path = "sessions/current/extension";
    call(app, token, Method::POST, path, Some(body)).await
}

async fn is_signed_in(app: &ApiTestApp, token: &str) -> bool {
    let me = call(app, token, Method::GET, "users/me", None).await;
    me.status == StatusCode::OK
}

fn token(answer: &ApiTestResponse) -> String {
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
    answer.body["token"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn the_app_signs_the_extension_in_with_a_session_of_its_own() {
    with_api_test_app("extension_session", |app| async move {
        seed_user(&app.pool, "alice", "alice", "alice@example.com").await;
        let desktop = app.issue_session("alice").await;

        let first = token(&sign_in(&app, &desktop.token, "chrome").await);
        let again = token(&sign_in(&app, &desktop.token, "chrome").await);
        let other = token(&sign_in(&app, &desktop.token, "firefox").await);

        assert!(!is_signed_in(&app, &first).await, "one browser has one Session");
        assert!(is_signed_in(&app, &again).await);
        assert!(is_signed_in(&app, &other).await);
        let devices = call(&app, &again, Method::GET, "sessions", None).await;
        let current: Vec<_> = devices.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|device| device["isCurrentSession"] == json!(true))
            .collect();
        assert_eq!(current.len(), 1, "{}", devices.body);
        assert_eq!(current[0]["platform"], "extension");
        assert_eq!(current[0]["browserName"], "Chrome");
        let days: i64 = query_scalar("SELECT round(extract(epoch FROM expires_at - created_at) / 86400)::bigint FROM session WHERE platform = 'extension' AND client_id = 'chrome'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(days, 7);
        let logged: i64 = query_scalar("SELECT COUNT(*) FROM audit_log WHERE user_id = 'alice' AND action = 'sign_in' AND user_agent = $1")
            .bind(BROWSER)
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(logged, 2, "once for each browser");

        // Its end is not the end of the app, nor the other way round.
        call(&app, &again, Method::DELETE, "sessions/current", None).await;
        assert!(is_signed_in(&app, &desktop.token).await);
        call(&app, &desktop.token, Method::DELETE, "sessions/current", None).await;
        assert!(is_signed_in(&app, &other).await);
    })
    .await;
}

#[tokio::test]
async fn only_the_app_signs_the_extension_in() {
    with_api_test_app("extension_session_caller", |app| async move {
        seed_user(&app.pool, "alice", "alice", "alice@example.com").await;
        for platform in ["web", "extension", "mobile"] {
            let session = app
                .state
                .sessions
                .issue_session_for_tests("alice", platform, Some(platform))
                .await;
            // The headers say "desktop", the Session does not.
            let refused = sign_in(&app, &session.token, "chrome").await;
            assert_eq!(refused.status, StatusCode::FORBIDDEN, "{platform}");
        }
        let desktop = app.issue_session("alice").await;
        let extension = token(&sign_in(&app, &desktop.token, "chrome").await);
        let refused = sign_in(&app, &extension, "firefox").await;
        assert_eq!(refused.status, StatusCode::FORBIDDEN);

        for (client_id, user_agent) in [
            (" ".to_owned(), String::new()),
            ("a".repeat(129), String::new()),
            ("chrome".to_owned(), "a".repeat(513)),
        ] {
            let body = json!({ "clientId": client_id, "userAgent": user_agent });
            let path = "sessions/current/extension";
            let refused = call(&app, &desktop.token, Method::POST, path, Some(body)).await;
            assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{}", refused.body);
        }
    })
    .await;
}

#[tokio::test]
async fn a_session_from_the_app_is_no_recent_sign_in() {
    with_api_test_app("extension_session_recent", |app| async move {
        seed_user(&app.pool, "alice", "alice", "alice@example.com").await;
        let desktop = app.issue_session("alice").await;
        let extension = token(&sign_in(&app, &desktop.token, "chrome").await);
        let body = json!({ "newEmail": "new@example.com" });
        let path = "users/me/email-change-codes";

        let as_app = call(&app, &desktop.token, Method::POST, path, Some(body.clone())).await;
        assert_eq!(as_app.status, StatusCode::OK, "{}", as_app.body);
        let refused = call(&app, &extension, Method::POST, path, Some(body.clone())).await;
        assert_eq!(
            refused.body["code"], "RECENT_SIGN_IN_REQUIRED",
            "{}",
            refused.body
        );
        let renewed = call(
            &app,
            &extension,
            Method::POST,
            "sessions/current/refresh",
            None,
        )
        .await;
        let renewed = renewed.body["token"].as_str().unwrap();
        let refused = call(&app, renewed, Method::POST, path, Some(body)).await;
        assert_eq!(
            refused.body["code"], "RECENT_SIGN_IN_REQUIRED",
            "{}",
            refused.body
        );
    })
    .await;
}

#[tokio::test]
async fn a_locked_account_and_an_ended_session_sign_no_extension_in() {
    with_api_test_app("extension_session_over", |app| async move {
        seed_user(&app.pool, "alice", "alice", "alice@example.com").await;
        seed_user(&app.pool, "bob", "bob", "bob@example.com").await;
        seed_team(&app.pool, "team", "Team", "alice", "organization").await;
        assign_user_to_team(&app.pool, "alice", "team", "owner").await;
        let desktop = app.issue_session("bob").await;
        query("INSERT INTO account_lock (user_id, team_id, locked_by_name) VALUES ('bob', 'team', 'alice')")
            .execute(&app.pool)
            .await
            .unwrap();
        let refused = sign_in(&app, &desktop.token, "chrome").await;
        assert_eq!(refused.body["code"], "ACCOUNT_LOCKED", "{}", refused.body);

        let desktop = app.issue_session("alice").await;
        call(&app, &desktop.token, Method::DELETE, "sessions/current", None).await;
        let refused = sign_in(&app, &desktop.token, "chrome").await;
        assert_eq!(refused.status, StatusCode::UNAUTHORIZED);
    })
    .await;
}

/// The app asks while an administrator removes the person, before and after their Sessions end.
#[tokio::test]
async fn whoever_is_removed_at_this_moment_keeps_no_session_of_the_extension() {
    for asks_first in [true, false] {
        with_api_test_app("extension_session_removed", |app| async move {
            for user in ["alice", "bob"] {
                seed_user(&app.pool, user, user, &format!("{user}@example.com")).await;
            }
            seed_team(&app.pool, "team", "Team", "alice", "organization").await;
            assign_user_to_team(&app.pool, "alice", "team", "owner").await;
            assign_user_to_team(&app.pool, "bob", "team", "member").await;
            let admin = app.issue_session("alice").await;
            let desktop = app.issue_session("bob").await;
            // Holds back whoever is first at the moment when it writes.
            let held = if asks_first {
                "BEFORE INSERT ON session FOR EACH ROW"
            } else {
                "AFTER DELETE ON session FOR EACH STATEMENT"
            };
            for statement in [
                "CREATE FUNCTION test_hold() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock(hashtext('test-hold')); RETURN NEW; END $$".to_owned(),
                format!("CREATE TRIGGER test_hold {held} EXECUTE FUNCTION test_hold()"),
            ] {
                query(sqlx::AssertSqlSafe(statement)).execute(&app.pool).await.unwrap();
            }
            let mut barrier = app.pool.begin().await.unwrap();
            query("SELECT pg_advisory_xact_lock(hashtext('test-hold'))")
                .execute(&mut *barrier)
                .await
                .unwrap();
            let remove = call(&app, &admin.token, Method::DELETE, "teams/team/members/bob", None);
            let ask = sign_in(&app, &desktop.token, "chrome");
            let (removed, _, ()) = tokio::join!(
                async {
                    wait_for_waiting(&app, i64::from(asks_first)).await;
                    remove.await
                },
                async {
                    wait_for_waiting(&app, i64::from(!asks_first)).await;
                    ask.await
                },
                async {
                    wait_for_waiting(&app, 2).await;
                    barrier.commit().await.unwrap();
                },
            );

            assert_eq!(removed.status, StatusCode::OK, "{}", removed.body);
            let left: i64 = query_scalar("SELECT COUNT(*) FROM session WHERE user_id = 'bob'")
                .fetch_one(&app.pool)
                .await
                .unwrap();
            assert_eq!(left, 0, "the app asks first: {asks_first}");
        })
        .await;
    }
}

/// Goes on after three seconds even when fewer wait, so that the assertions say what went wrong.
async fn wait_for_waiting(app: &ApiTestApp, number: i64) {
    for _ in 0..300 {
        let waiting: i64 = query_scalar("SELECT COUNT(*) FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        if waiting >= number {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
}
