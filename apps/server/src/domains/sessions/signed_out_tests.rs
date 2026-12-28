//! What a device hears whose Session is over, through the routes.
use axum::http::{Method, StatusCode};
use serde_json::json;
use sqlx::query;

use crate::{
    db::events::hash_token,
    domains::sessions::service::VerifiedSession,
    jobs::sql::cleanup_expired_sessions,
    test_support::{
        assign_user_to_team, authenticated_json_headers, seed_team, seed_user, with_api_test_app,
        ApiTestApp,
    },
};

async fn seed(app: &ApiTestApp) {
    for user in ["alice", "bob", "carol"] {
        seed_user(&app.pool, user, user, &format!("{user}@example.com")).await;
    }
    seed_team(&app.pool, "team", "Team", "alice", "organization").await;
    for (user, role) in [("alice", "owner"), ("bob", "member"), ("carol", "member")] {
        assign_user_to_team(&app.pool, user, "team", role).await;
    }
}

async fn delete(app: &ApiTestApp, session: &VerifiedSession, path: &str) {
    let headers = authenticated_json_headers(&session.token);
    let answer = app
        .api_json(Method::DELETE, &format!("/api/v1/{path}"), None, headers)
        .await;
    assert_eq!(answer.status, StatusCode::OK, "{path}: {}", answer.body);
}

/// The same for everything it can ask for.
async fn hears(app: &ApiTestApp, token: &str) -> String {
    let mut codes = Vec::new();
    for (method, path) in [
        (Method::GET, "sync/events"),
        (Method::GET, "sync/changes"),
        (Method::POST, "sessions/current/refresh"),
    ] {
        let path = format!("/api/v1/{path}");
        let headers = authenticated_json_headers(token);
        let answer = app.api_json(method, &path, None, headers).await;
        answer.assert_contract_status();
        assert_eq!(answer.status, StatusCode::UNAUTHORIZED, "{path}");
        codes.push(answer.body["code"].as_str().unwrap().to_owned());
    }
    codes.dedup();
    assert_eq!(codes.len(), 1);
    codes.remove(0)
}

#[tokio::test]
async fn a_device_that_somebody_signed_out_hears_it_until_its_session_would_have_expired() {
    with_api_test_app("signed_out_device", |app| async move {
        seed(&app).await;
        let here = app.issue_session("alice").await;
        let lost = app.issue_session("alice").await;
        let renewing = app.issue_session("alice").await;
        let signs_out = app.issue_session("alice").await;
        let expired = app.issue_session("alice").await;
        let sessions = &app.state.sessions;
        // The list of devices on the other one is older than this.
        let renewed = sessions.refresh_session(&renewing).await.unwrap();
        query("UPDATE session SET expires_at = now() WHERE id = $1")
            .bind(&expired.session_id)
            .execute(&app.pool)
            .await
            .unwrap();

        delete(&app, &here, &format!("sessions/{}", lost.session_id)).await;
        delete(&app, &here, &format!("sessions/{}", renewing.session_id)).await;
        delete(&app, &signs_out, "sessions/current").await;

        assert_eq!(hears(&app, &lost.token).await, "DEVICE_SIGNED_OUT");
        assert_eq!(hears(&app, &renewed.token).await, "DEVICE_SIGNED_OUT");
        assert_eq!(hears(&app, &renewing.token).await, "DEVICE_SIGNED_OUT");
        assert_eq!(hears(&app, &signs_out.token).await, "UNAUTHORIZED");
        assert_eq!(hears(&app, &expired.token).await, "UNAUTHORIZED");
        assert_eq!(hears(&app, "a token of nobody").await, "UNAUTHORIZED");

        query("UPDATE ended_session SET expires_at = now()")
            .execute(&app.pool)
            .await
            .unwrap();
        assert_eq!(hears(&app, &lost.token).await, "UNAUTHORIZED");
        cleanup_expired_sessions(&app.pool).await.unwrap();
        let left: i64 = sqlx::query_scalar("SELECT count(*) FROM ended_session")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(left, 0);
    })
    .await;
}

async fn renew(app: &ApiTestApp, token: &str) -> (StatusCode, String) {
    let headers = authenticated_json_headers(token);
    let path = "/api/v1/sessions/current/refresh";
    let answer = app.api_json(Method::POST, path, None, headers).await;
    answer.assert_contract_status();
    let token = answer.body["token"].as_str().unwrap_or_default();
    (answer.status, token.to_owned())
}

/// So that a Session can be renewed again.
async fn a_minute_passes(app: &ApiTestApp) {
    query("UPDATE session SET replaced_token_expires_at = now()")
        .execute(&app.pool)
        .await
        .unwrap();
}

/// Whoever has a lost device may renew its Session as often as they like.
#[tokio::test]
async fn a_device_is_signed_out_however_often_it_has_renewed_its_session() {
    with_api_test_app("signed_out_renewed", |app| async move {
        seed(&app).await;
        let here = app.issue_session("alice").await;
        let lost = app.issue_session("alice").await;
        let devices = async || {
            let headers = authenticated_json_headers(&here.token);
            let path = "/api/v1/sessions";
            let answer = app.api_json(Method::GET, path, None, headers).await;
            let devices = answer.body["items"].as_array().unwrap().clone();
            let other = devices.iter().find(|it| it["isCurrentSession"] == false);
            other.unwrap()["id"].as_str().unwrap().to_owned()
        };
        let listed = devices().await;
        let mut token = lost.token.clone();
        for _ in 0..3 {
            let (status, next) = renew(&app, &token).await;
            assert_eq!(status, StatusCode::OK);
            token = next;
            a_minute_passes(&app).await;
        }
        assert_eq!(devices().await, listed);
        assert_ne!(listed, hash_token(&token));
        assert_ne!(listed, hash_token(&lost.token));

        delete(&app, &here, &format!("sessions/{listed}")).await;

        assert_eq!(hears(&app, &token).await, "DEVICE_SIGNED_OUT");
        let headers = authenticated_json_headers(&here.token);
        for unknown in [&*listed, "somebody_elses_session"] {
            let path = format!("/api/v1/sessions/{unknown}");
            let nothing = app.api_json(Method::DELETE, &path, None, headers.clone());
            assert_eq!(nothing.await.status, StatusCode::NOT_FOUND, "{unknown}");
        }
    })
    .await;
}

#[tokio::test]
async fn a_session_is_not_renewed_twice_within_a_minute() {
    with_api_test_app("session_renewed_twice", |app| async move {
        seed(&app).await;
        let first = app.issue_session("alice").await.token;
        let (_, lost_reply) = renew(&app, &first).await;
        let too_soon = StatusCode::TOO_MANY_REQUESTS;
        assert_eq!(renew(&app, &lost_reply).await.0, too_soon);

        // Whoever did not get the reply has only the replaced token, and asks again with that one.
        let (status, second) = renew(&app, &first).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(renew(&app, &second).await.0, too_soon);

        a_minute_passes(&app).await;
        assert_eq!(renew(&app, &second).await.0, StatusCode::OK);
        assert_eq!(renew(&app, &first).await.0, StatusCode::UNAUTHORIZED);
    })
    .await;
}

#[tokio::test]
async fn a_removal_from_the_team_is_said_and_leaving_is_not() {
    with_api_test_app("signed_out_team", |app| async move {
        seed(&app).await;
        let alice = app.issue_session("alice").await;
        let [bob, carol] = [
            app.issue_session("bob").await,
            app.issue_session("carol").await,
        ];

        delete(&app, &alice, "teams/team/members/bob").await;
        delete(&app, &carol, "teams/team/members/carol").await;

        assert_eq!(hears(&app, &bob.token).await, "REMOVED_FROM_TEAM");
        assert_eq!(hears(&app, &carol.token).await, "UNAUTHORIZED");
    })
    .await;
}

#[tokio::test]
async fn every_device_hears_that_the_account_was_deleted() {
    with_api_test_app("signed_out_deleted", |app| async move {
        seed(&app).await;
        seed_user(&app.pool, "dora", "dora", "dora@example.com").await;
        let here = app.issue_session("dora").await;
        let away = app.issue_session("dora").await;
        let bob = app.issue_session("bob").await;

        let mut headers = authenticated_json_headers(&here.token);
        let request = "018f05c4-7b6a-4a89-9237-2e612fa96e01";
        headers.insert("idempotency-key", request.parse().unwrap());
        let confirmed = Some(json!({ "confirmEmail": "dora@example.com" }));
        let answer = app
            .api_json_proved(Method::DELETE, "/api/v1/users/me", confirmed, headers)
            .await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);

        for token in [&here.token, &away.token] {
            assert_eq!(hears(&app, token).await, "ACCOUNT_DELETED");
        }
        let bobs = authenticated_json_headers(&bob.token);
        let bobs = app.api_json_proved(Method::GET, "/api/v1/sync/changes", None, bobs);
        assert_eq!(bobs.await.status, StatusCode::OK);
        let kept: Vec<String> =
            sqlx::query_scalar("SELECT row_to_json(ended_session)::text FROM ended_session")
                .fetch_all(&app.pool)
                .await
                .unwrap();
        assert_eq!(kept.len(), 2);
        assert!(!kept.concat().contains("dora"), "{kept:?}");
    })
    .await;
}
