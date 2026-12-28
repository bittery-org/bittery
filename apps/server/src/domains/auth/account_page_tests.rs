//! The name, the dates and the kit check of an Account, through the routes.
use axum::http::{Method, StatusCode};
use serde_json::{json, Value};
use sqlx::query;

use super::tests::{build_seeded_auth_account_fixture, credential_change};
use crate::test_support::{
    authenticated_json_headers, overtaken_by, seed_user, seed_vault, seed_vault_key,
    with_api_test_app, with_api_test_app_state, with_test_config, ApiTestApp, ApiTestResponse,
};

async fn send(
    app: &ApiTestApp,
    user: &str,
    method: Method,
    path: &str,
    body: Option<Value>,
) -> ApiTestResponse {
    let session = app.issue_session(user).await;
    let mut headers = authenticated_json_headers(&session.token);
    if method == Method::PATCH {
        headers.insert(
            "content-type",
            "application/merge-patch+json".parse().unwrap(),
        );
    }
    let path = format!("/api/v1/{path}");
    let answer = app.api_json_proved(method, &path, body, headers).await;
    answer.assert_contract_status();
    answer
}

async fn me(app: &ApiTestApp, user: &str) -> Value {
    send(app, user, Method::GET, "users/me", None).await.body
}

async fn rename(app: &ApiTestApp, user: &str, body: Value) -> StatusCode {
    let answer = send(app, user, Method::PATCH, "users/me", Some(body)).await;
    answer.status
}

#[tokio::test]
async fn somebody_changes_only_their_own_name_and_the_people_in_their_vaults_hear_of_it() {
    let limits = |state| with_test_config(state, &[("RATE_LIMIT_ACCOUNT_MUTATION", "100")]);
    with_api_test_app_state("change_name", limits, |app| async move {
        seed_user(&app.pool, "alice", "Alice", "alice@example.com").await;
        seed_user(&app.pool, "bob", "Bob", "bob@example.com").await;
        for (vault, members) in [("shared", vec!["alice", "bob"]), ("own", vec!["alice"])] {
            seed_vault(&app.pool, vault, vault, "personal", "alice", None).await;
            for user in members {
                let id = format!("{vault}-{user}");
                seed_vault_key(&app.pool, &id, vault, user, "key", "member").await;
            }
        }

        let longest = "ü".repeat(100);
        for name in ["Karla Kolumna", &longest] {
            let padded = json!({ "name": format!("  {name} ") });
            assert_eq!(rename(&app, "alice", padded).await, StatusCode::OK);
            assert_eq!(me(&app, "alice").await["name"], json!(name));
        }
        for refused in [
            json!({ "name": " " }),
            json!({ "name": "x".repeat(101) }),
            json!({ "name": "Karla\u{7}" }),
        ] {
            assert_eq!(
                rename(&app, "alice", refused).await,
                StatusCode::BAD_REQUEST
            );
        }
        let of_somebody_else = json!({ "name": "Karla", "id": "bob" });
        assert_eq!(
            rename(&app, "alice", of_somebody_else).await,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(me(&app, "alice").await["name"], json!(longest));
        assert_eq!(me(&app, "bob").await["name"], json!("Bob"));

        let heard = send(&app, "bob", Method::GET, "sync/changes", None).await;
        let vaults: Vec<&Value> = heard.body["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|event| &event["entityId"])
            .collect();
        assert_eq!(vaults, ["shared", "shared"]);
    })
    .await;
}

/// Each change says which dates it leaves behind: the master password, the Recovery Key and the check.
#[tokio::test]
async fn the_dates_follow_the_credentials() {
    for (change, new_password, has_recovery_key) in [
        ("password-changes", true, false),
        ("email-changes", false, false),
        ("secret-key-rotations", false, false),
        ("recovery", true, true),
        ("recovery-key", false, true),
    ] {
        with_api_test_app("credential_dates", |app| async move {
            let fixture = build_seeded_auth_account_fixture(&app.pool, "dates").await;
            let user = &fixture.user_id;
            query("UPDATE \"user\" SET password_changed_at = '2020-01-01Z', recovery_key_created_at = '2020-01-01Z' WHERE id = $1")
                .bind(user)
                .execute(&app.pool)
                .await
                .unwrap();
            let checked = send(&app, user, Method::PUT, "users/me/kit-check", None).await;
            assert_eq!(checked.status, StatusCode::OK);
            let before = me(&app, user).await;
            assert_eq!(before["passwordChangedAt"], json!("2020-01-01T00:00:00Z"));
            assert_eq!(before["recoveryKeyCreatedAt"], json!("2020-01-01T00:00:00Z"));
            assert!(before["kitCheckedAt"].is_string());

            let answer = if change == "recovery-key" {
                let body = json!({ "encryptedMasterKey": "sealed", "recoveryKeyHint": "R1", "recoveryKeyProof": "ab".repeat(32) });
                send(&app, user, Method::PUT, "users/me/recovery-key", Some(body)).await
            } else {
                let (path, body, headers) = credential_change(&app, &fixture, change).await;
                app.api_json(Method::POST, &path, Some(body), headers).await
            };
            assert_eq!(answer.status, StatusCode::OK, "{change}: {}", answer.body);

            let after = me(&app, user).await;
            let is_new = |date: &str| after[date].is_string() && after[date] != before[date];
            assert_eq!(is_new("passwordChangedAt"), new_password, "{change}");
            assert_eq!(is_new("recoveryKeyCreatedAt"), has_recovery_key, "{change}");
            assert_eq!(after["hasRecoveryKey"], json!(has_recovery_key), "{change}");
            assert!(after.get("kitCheckedAt").is_none(), "{change}");
        })
        .await;
    }
}

/// A new Secret Key ends the other Sessions. A check of the old one that is still on its way does not
/// count for the new one.
#[tokio::test]
async fn a_kit_check_that_waited_behind_a_new_key_does_not_count() {
    with_api_test_app("kit_check_overtaken", |app| async move {
        seed_user(&app.pool, "alice", "Alice", "alice@example.com").await;

        let answer = overtaken_by(
            &app.pool,
            "DELETE FROM session",
            send(&app, "alice", Method::PUT, "users/me/kit-check", None),
        )
        .await;

        assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
        assert!(me(&app, "alice").await.get("kitCheckedAt").is_none());
    })
    .await;
}
