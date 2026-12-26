//! What one person, or somebody without an Account, cannot do to everybody else on the Server.
use std::time::Duration;

use axum::{
    body::Body,
    http::{HeaderMap, HeaderValue, Method, Request, StatusCode},
};
use futures_util::stream;
use serde_json::json;
use sqlx::{query, query_scalar, PgPool};
use tower::ServiceExt;

use crate::{
    db::events::{begin_sync_event_transaction, hash_token},
    test_support::*,
};

const TOKEN: &str = "RuntimeOwnsThisToken1234567890ab";

/// Alice owns the Team and both Vaults. Bob is a Member of the Team and of one Vault.
async fn seed(pool: &PgPool) {
    for user in ["alice", "bob"] {
        seed_user(pool, user, user, &format!("{user}@example.com")).await;
    }
    seed_team(pool, "team", "Team", "alice", "organization").await;
    assign_user_to_team(pool, "alice", "team", "owner").await;
    assign_user_to_team(pool, "bob", "team", "member").await;
    for vault in ["vault_shared", "vault_of_alice"] {
        seed_vault(pool, vault, vault, "team", "alice", Some("team")).await;
        seed_vault_key(
            pool,
            &format!("{vault}-alice"),
            vault,
            "alice",
            "wrapped",
            "owner",
        )
        .await;
    }
    seed_vault_key(
        pool,
        "vault_shared-bob",
        "vault_shared",
        "bob",
        "wrapped",
        "member",
    )
    .await;
    seed_item(
        pool,
        "item_shared_1",
        "vault_shared",
        "login",
        "data",
        "iv",
        "alice",
    )
    .await;
}

async fn headers_of(app: &ApiTestApp, user: &str, more: &[(&'static str, &str)]) -> HeaderMap {
    let mut headers = authenticated_json_headers(&app.issue_session(user).await.token);
    for (name, value) in more {
        headers.insert(*name, HeaderValue::from_str(value).unwrap());
    }
    headers
}

#[tokio::test]
async fn writes_that_wait_for_their_turn_leave_connections_for_everybody_else() {
    with_api_test_app("waiting_writes", |app| async move {
        seed(&app.pool).await;
        let alice = headers_of(&app, "alice", &[]).await;
        let slow = begin_sync_event_transaction(&app.pool).await.unwrap();
        let mut waiting = Vec::new();
        // The pool has five connections, and the slow write has one of them.
        for number in 0..4 {
            let key = format!("star-{number}");
            let headers = headers_of(&app, "bob", &[("idempotency-key", &key)]).await;
            let app = app.clone();
            waiting.push(tokio::spawn(async move {
                let star = Some(json!({ "favorite": true }));
                let path = "/api/v1/items/item_shared_1/favorite";
                app.api_json(Method::PATCH, path, star, headers)
                    .await
                    .status
            }));
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
        let read = app
            .api_json(Method::GET, "/api/v1/users/me", None, alice)
            .await;
        slow.commit().await.unwrap();
        for write in waiting {
            assert_eq!(write.await.unwrap(), StatusCode::OK);
        }
        assert_eq!(read.status, StatusCode::OK, "{}", read.body);
    })
    .await;
}

#[tokio::test]
async fn a_person_who_sends_much_at_once_waits_for_themselves() {
    with_api_test_app("requests_at_once", |app| async move {
        seed(&app.pool).await;
        let alice = headers_of(&app, "alice", &[]).await;
        let bob = headers_of(&app, "bob", &[]).await;
        let endless = |number: usize| {
            let (app, mut headers) = (app.clone(), bob.clone());
            headers.insert("idempotency-key", HeaderValue::from(number));
            headers.insert(
                "content-type",
                HeaderValue::from_static("application/merge-patch+json"),
            );
            let body = Body::from_stream(stream::pending::<Result<Vec<u8>, std::io::Error>>());
            let mut request = Request::patch("/api/v1/items/item_shared_1/favorite")
                .body(body)
                .unwrap();
            *request.headers_mut() = headers;
            create_test_router(app.state.clone()).oneshot(request)
        };
        let endless: Vec<_> = (0..3).map(|number| tokio::spawn(endless(number))).collect();
        tokio::time::sleep(Duration::from_millis(500)).await;

        let path = "/api/v1/users/me";
        let read = app.api_json(Method::GET, path, None, alice).await;
        assert_eq!(read.status, StatusCode::OK, "{}", read.body);
        let mut fourth = std::pin::pin!(app.api_json(Method::GET, path, None, bob));
        let waiting = tokio::time::timeout(Duration::from_millis(500), &mut fourth).await;
        assert!(waiting.is_err(), "the fourth request should wait");
        for request in endless {
            request.abort();
        }
        assert_eq!(fourth.await.status, StatusCode::OK);
    })
    .await;
}

#[tokio::test]
async fn a_link_ends_when_its_item_moves_to_where_its_maker_is_not() {
    with_api_test_app("link_and_move", |app| async move {
        seed(&app.pool).await;
        let share = json!({
            "tokenHash": hash_token(TOKEN), "accessMode": "anyone", "expiresIn": "30days",
            "encryptedItemData": "c2VhbGVk", "encryptionIv": "aXY="
        });
        let bob = headers_of(&app, "bob", &[("idempotency-key", "share")]).await;
        let path = "/api/v1/items/item_shared_1/share-links";
        let made = app.api_json(Method::POST, path, Some(share), bob).await;
        assert_eq!(made.body["result"]["status"], "applied", "{}", made.body);
        let to_alice = json!({
            "sourceVaultId": "vault_shared", "targetVaultId": "vault_of_alice", "targetVaultKeyVersion": 1,
            "encryptedData": "bW92ZWQ=", "encryptionIv": "aXY=", "encryptionAlgorithm": "AES-GCM-AAD-V1",
            "attachments": []
        });
        let alice = headers_of(&app, "alice", &[("idempotency-key", "move"), ("if-match", "\"1\"")]).await;
        let path = "/api/v1/items/item_shared_1/moves";
        let moved = app.api_json(Method::POST, path, Some(to_alice), alice.clone()).await;
        assert_eq!(moved.body["result"]["status"], "applied", "{}", moved.body);
        let path = "/api/v1/teams/team/members/bob";
        let removed = app.api_json(Method::DELETE, path, None, alice).await;
        assert_eq!(removed.status, StatusCode::OK);

        let path = format!("/api/v1/public/share-links/{TOKEN}/accesses");
        let opened = app.api_json(Method::POST, &path, None, HeaderMap::new()).await;
        assert_eq!(opened.status, StatusCode::BAD_REQUEST, "{}", opened.body);
    })
    .await;
}

#[tokio::test]
async fn an_address_that_is_refused_uses_up_no_recovery_of_somebody_else() {
    let config = |state| with_test_config(state, &[("TRUST_PROXY_MODE", "forwarded")]);
    with_api_test_app_state("recovery_limits", config, |app| async move {
        seed(&app.pool).await;
        let ask = async |from: &str, email: &str| {
            let mut headers = HeaderMap::new();
            headers.insert("content-type", HeaderValue::from_static("application/json"));
            headers.insert("x-forwarded-for", HeaderValue::from_str(from).unwrap());
            let path = "/api/v1/auth/recovery-verifications";
            let body = Some(json!({ "email": email }));
            app.api_json(Method::POST, path, body, headers).await.status
        };
        for _ in 0..5 {
            assert_eq!(
                ask("203.0.113.7", "nobody@example.com").await,
                StatusCode::ACCEPTED
            );
        }
        for _ in 0..5 {
            assert_eq!(
                ask("203.0.113.7", "alice@example.com").await,
                StatusCode::TOO_MANY_REQUESTS
            );
        }
        assert_eq!(
            ask("198.51.100.9", "alice@example.com").await,
            StatusCode::ACCEPTED
        );
    })
    .await;
}

#[tokio::test]
async fn a_client_id_that_is_too_long_reaches_nobody() {
    with_api_test_app("client_id_length", |app| async move {
        seed(&app.pool).await;
        let long = "x".repeat(8_000);
        let more = [
            ("idempotency-key", "star"),
            ("bittery-client-id", long.as_str()),
        ];
        let bob = headers_of(&app, "bob", &more).await;
        let path = "/api/v1/items/item_shared_1/favorite";
        let star = Some(json!({ "favorite": true }));
        app.api_json(Method::PATCH, path, star, bob).await;
        let longest: i32 =
            query_scalar("SELECT coalesce(max(octet_length(client_id)), 0) FROM sync_event")
                .fetch_one(&app.pool)
                .await
                .unwrap();
        assert!(longest <= 128, "{longest}");
    })
    .await;
}

#[tokio::test]
async fn whoever_is_not_in_the_vault_does_not_hear_what_became_of_an_item() {
    with_api_test_app("item_state", |app| async move {
        seed(&app.pool).await;
        query("DELETE FROM vault_key WHERE user_id = 'bob'")
            .execute(&app.pool)
            .await
            .unwrap();
        for (method, what) in [(Method::POST, "restore"), (Method::DELETE, "permanent")] {
            let more = [("idempotency-key", what), ("if-match", "\"1\"")];
            let bob = headers_of(&app, "bob", &more).await;
            let path = format!("/api/v1/items/item_shared_1/{what}");
            let answer = app.api_json(method, &path, None, bob).await;
            assert_eq!(
                answer.body["result"]["code"], "vault_access_denied",
                "{what}"
            );
        }
        query("UPDATE item SET deleted_at = now()")
            .execute(&app.pool)
            .await
            .unwrap();
        let path = "/api/v1/items/item_shared_1/moves";
        for (number, source) in ["vault_shared", "vault_of_alice"].into_iter().enumerate() {
            let mut bob = headers_of(&app, "bob", &[("if-match", "\"1\"")]).await;
            bob.insert("idempotency-key", HeaderValue::from(number));
            let moved = json!({
                "sourceVaultId": source, "targetVaultId": "vault_of_bob", "targetVaultKeyVersion": 1,
                "encryptedData": "bW92ZWQ=", "encryptionIv": "aXY=", "encryptionAlgorithm": "AES-GCM-AAD-V1",
                "attachments": []
            });
            let answer = app.api_json(Method::POST, path, Some(moved), bob).await;
            assert_eq!(answer.body["result"]["code"], "vault_access_denied", "{source}");
        }
    })
    .await;
}

#[tokio::test]
async fn strangers_cannot_send_a_large_body() {
    with_api_test_app("stranger_body", |app| async move {
        // Without the secret of the address, which the router of the tests adds.
        let router = crate::create_app(app.state.clone(), crate::EdgeHttpConfig::default());
        for path in ["email-verifications", "email-accesses"] {
            let request = Request::post(format!("/api/v1/public/share-links/{TOKEN}/{path}"))
                .header("content-type", "application/json")
                .body(Body::from("a".repeat(1_000_000)))
                .unwrap();
            let answer = router.clone().oneshot(request).await.unwrap();
            assert_eq!(answer.status(), StatusCode::PAYLOAD_TOO_LARGE, "{path}");
        }
    })
    .await;
}

#[tokio::test]
async fn the_keys_of_a_person_have_a_size() {
    with_api_test_app("key_sizes", |app| async move {
        seed(&app.pool).await;
        let ask = async |body| {
            let headers = headers_of(&app, "bob", &[]).await;
            let path = "/api/v1/users/me/recovery-key";
            app.api_json(Method::PUT, path, Some(body), headers).await.status
        };
        let with = |field: &str, value: String| {
            let mut body = json!({
                "encryptedMasterKey": "key", "recoveryKeyHint": "R1-ABCDEF", "recoveryKeyProof": "ab".repeat(32)
            });
            body[field] = value.into();
            body
        };
        assert_eq!(ask(with("encryptedMasterKey", "k".repeat(16 * 1024))).await, StatusCode::OK);
        for field in ["encryptedMasterKey", "recoveryKeyHint"] {
            let refused = ask(with(field, "k".repeat(16 * 1024 + 1))).await;
            assert_eq!(refused, StatusCode::BAD_REQUEST, "{field}");
        }
        let path = "/api/v1/auth/login-attempts";
        for (size, status) in [(1024, StatusCode::CREATED), (1026, StatusCode::BAD_REQUEST)] {
            let body = json!({ "email": "nobody@example.com", "clientPublicKey": "a".repeat(size) });
            let headers = headers_of(&app, "bob", &[]).await;
            let answer = app.api_json(Method::POST, path, Some(body), headers).await;
            assert_eq!(answer.status, status, "{size}: {}", answer.body);
        }
    })
    .await;
}
