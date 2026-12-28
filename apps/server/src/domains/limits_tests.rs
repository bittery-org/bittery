//! What one person, or somebody without an Account, cannot do to everybody else on the Server.
use std::time::Duration;

use axum::{
    body::Body,
    http::{HeaderMap, HeaderValue, Method, Request, StatusCode},
};
use futures_util::stream;
use serde_json::json;
use sqlx::{query, PgPool};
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
            app.api_json_proved(Method::PUT, path, Some(body), headers).await.status
        };
        let with = |field: &str, value: String| {
            let mut body = json!({
                "encryptedMasterKey": "key", "recoveryKeyHint": "R1-ABCDEF", "recoveryKeyProof": "ab".repeat(32)
            });
            body[field] = value.into();
            body
        };
        assert_eq!(ask(with("encryptedMasterKey", "k".repeat(1024))).await, StatusCode::OK);
        for field in ["encryptedMasterKey", "recoveryKeyHint"] {
            let refused = ask(with(field, "k".repeat(1025))).await;
            assert_eq!(refused, StatusCode::BAD_REQUEST, "{field}");
        }
        let path = "/api/v1/auth/login-attempts";
        for (size, status) in [(1024, StatusCode::CREATED), (1026, StatusCode::BAD_REQUEST)] {
            let body = json!({ "email": "nobody@example.com", "clientPublicKey": "a".repeat(size), "serverName": crate::test_support::TEST_SERVER_NAME });
            let headers = headers_of(&app, "bob", &[]).await;
            let answer = app.api_json(Method::POST, path, Some(body), headers).await;
            assert_eq!(answer.status, status, "{size}: {}", answer.body);
        }
    })
    .await;
}

async fn many_items(pool: &PgPool, vault: &str, count: i32, bytes: i32) {
    query("INSERT INTO item (id, vault_id, encrypted_data, encryption_iv, encrypted_by_user_id, encryption_version, last_modified_by) SELECT $1 || '-' || n, $1, repeat('a', $3), 'iv', 'alice', 1, 'alice' FROM generate_series(1, $2) AS n")
        .bind(vault)
        .bind(count)
        .bind(bytes)
        .execute(pool)
        .await
        .unwrap();
}

async fn fill_with(
    app: &ApiTestApp,
    path: &str,
    method: Method,
    body: serde_json::Value,
) -> String {
    let operation = format!("{:032x}", rand::random::<u128>());
    let more = [("idempotency-key", &*operation), ("if-match", "\"1\"")];
    let mut headers = headers_of(app, "alice", &more).await;
    if method == Method::PATCH {
        let merge = HeaderValue::from_static("application/merge-patch+json");
        headers.insert("content-type", merge);
    }
    let answer = app
        .api_json(method, &format!("/api/v1/{path}"), Some(body), headers)
        .await;
    assert_eq!(answer.status, StatusCode::OK, "{path}: {}", answer.body);
    let result = &answer.body["result"];
    result["code"].as_str().unwrap_or("applied").to_owned()
}

fn sealed(bytes: usize) -> serde_json::Value {
    json!({ "vaultKeyVersion": 1, "category": "login", "encryptedData": "a".repeat(bytes), "encryptionIv": "aXY=", "encryptionAlgorithm": "AES-GCM-AAD-V1" })
}

/// A full Vault still gives everything back, and takes something again once there is room.
#[tokio::test]
async fn a_vault_has_room_for_so_many_items() {
    with_api_test_app("items_of_a_vault", |app| async move {
        seed(&app.pool).await;
        many_items(&app.pool, "vault_of_alice", 19_999, 10).await;
        let add = async |id: &str| {
            let path = format!("vaults/vault_of_alice/items/{id}");
            fill_with(&app, &path, Method::PUT, sealed(10)).await
        };
        assert_eq!(add("item_the_last").await, "applied");
        assert_eq!(add("item_one_more").await, "limit_reached");
        let mut imported = sealed(10);
        imported["itemId"] = "item_imported".into();
        imported.as_object_mut().unwrap().remove("vaultKeyVersion");
        let import = json!({ "vaultKeyVersion": 1, "items": [imported] });
        let path = "vaults/vault_of_alice/item-imports";
        assert_eq!(fill_with(&app, path, Method::POST, import).await, "limit_reached");
        let moved = json!({
            "sourceVaultId": "vault_shared", "targetVaultId": "vault_of_alice", "targetVaultKeyVersion": 1,
            "encryptedData": "bW92ZWQ=", "encryptionIv": "aXY=", "encryptionAlgorithm": "AES-GCM-AAD-V1",
            "attachments": []
        });
        let path = "items/item_shared_1/moves";
        assert_eq!(fill_with(&app, path, Method::POST, moved).await, "limit_reached");

        let edit = json!({ "vaultId": "vault_of_alice", "vaultKeyVersion": 1, "encryptedData": "bmV3", "encryptionIv": "aXY=", "encryptionAlgorithm": "AES-GCM-AAD-V1" });
        assert_eq!(fill_with(&app, "items/item_the_last", Method::PATCH, edit).await, "applied");
        query("DELETE FROM item WHERE id = 'vault_of_alice-1'").execute(&app.pool).await.unwrap();
        assert_eq!(add("item_one_more_again").await, "applied");
    })
    .await;
}

#[tokio::test]
async fn the_items_of_a_vault_and_of_its_owner_have_a_size() {
    with_api_test_app("size_of_items", |app| async move {
        seed(&app.pool).await;
        const MEGABYTE: i32 = 1024 * 1024;
        many_items(&app.pool, "vault_of_alice", 199, MEGABYTE).await;
        let add = async |vault: &str, id: &str, bytes: usize| {
            let path = format!("vaults/{vault}/items/{id}");
            fill_with(&app, &path, Method::PUT, sealed(bytes)).await
        };
        for small in ["item_small", "item_small_too"] {
            assert_eq!(add("vault_of_alice", small, 1000).await, "applied");
        }
        let whole = MEGABYTE as usize;
        assert_eq!(add("vault_of_alice", "item_large", whole).await, "limit_reached");
        let grown = json!({ "vaultId": "vault_of_alice", "vaultKeyVersion": 1, "encryptedData": "a".repeat(whole), "encryptionIv": "aXY=", "encryptionAlgorithm": "AES-GCM-AAD-V1" });
        assert_eq!(fill_with(&app, "items/item_small", Method::PATCH, grown).await, "limit_reached");
        assert_eq!(add("vault_shared", "item_large", whole).await, "applied");

        // Everything in the Vaults that somebody owns counts together.
        for number in 1..=5 {
            let vault = format!("vault_more_{number}");
            seed_vault(&app.pool, &vault, &vault, "personal", "alice", None).await;
            seed_vault_key(&app.pool, &vault, &vault, "alice", "wrapped", "owner").await;
            many_items(&app.pool, &vault, 165, MEGABYTE).await;
        }
        assert_eq!(add("vault_more_1", "item_other", whole).await, "limit_reached");
    })
    .await;
}

#[tokio::test]
async fn a_person_can_own_so_many_vaults() {
    with_api_test_app("vaults_of_a_person", |app| async move {
        seed(&app.pool).await;
        query("WITH made AS (INSERT INTO vault (id, name, type, created_by_id) SELECT 'made-' || n, 'n', 'personal', 'alice' FROM generate_series(1, 997) AS n RETURNING id) INSERT INTO vault_key (id, vault_id, user_id, encrypted_vault_key, role) SELECT id, id, 'alice', 'wrapped', 'owner' FROM made")
            .execute(&app.pool)
            .await
            .unwrap();
        for (vault, expected) in [("vault_last", "applied"), ("vault_too_many", "limit_reached")] {
            let body = json!({ "name": "One", "vaultType": "personal", "encryptedVaultKey": own_vault_key(vault, "alice", 1), "icon": "lock" });
            let path = format!("vaults/{vault}");
            assert_eq!(fill_with(&app, &path, Method::PUT, body).await, expected);
        }
    })
    .await;
}

/// Each imported Item is one change. Asking again for something that is decided costs nothing.
#[tokio::test]
async fn a_person_can_change_so_much_in_an_hour() {
    with_api_test_app("changes_of_an_hour", |app| async move {
        seed(&app.pool).await;
        let star = async |user: &str, operation: &str| {
            let headers = headers_of(&app, user, &[("idempotency-key", operation)]).await;
            let path = "/api/v1/items/item_shared_1/favorite";
            let body = json!({ "favorite": true });
            app.api_json(Method::PATCH, path, Some(body), headers).await
        };
        assert_eq!(star("alice", "first").await.status, StatusCode::OK);
        query("INSERT INTO operation_outcome (user_id, operation_id, operation_kind, request_fingerprint, result_status, applied_payload, resolved_at) SELECT 'alice', 'import-' || n, 'import_items', decode(repeat('ab', 32), 'hex'), 'applied', jsonb_build_object('vaultId', 'vault_shared', 'importedCount', 200), now() - interval '10 minutes' FROM generate_series(1, 100) AS n")
            .execute(&app.pool)
            .await
            .unwrap();

        let refused = star("alice", "too-much").await;

        assert_eq!(refused.status, StatusCode::TOO_MANY_REQUESTS, "{}", refused.body);
        assert_eq!(refused.body["code"], "RATE_LIMITED");
        let again_in: u32 = refused.headers["retry-after"].to_str().unwrap().parse().unwrap();
        assert!((2_900..=3_000).contains(&again_in), "{again_in}");
        assert_eq!(star("alice", "first").await.status, StatusCode::OK);
        assert_eq!(star("bob", "first").await.status, StatusCode::OK);
    })
    .await;
}

/// Neither rule can be broken by a mistake in the code.
#[tokio::test]
async fn the_database_keeps_one_owner_and_one_key_for_each_person() {
    with_api_test_app("vault_rules", |app| async move {
        seed(&app.pool).await;
        for broken in [
            "INSERT INTO vault_key (id, vault_id, user_id, encrypted_vault_key, role) VALUES ('second', 'vault_shared', 'bob', 'wrapped', 'admin')",
            "UPDATE vault_key SET role = 'owner' WHERE id = 'vault_shared-bob'",
            "UPDATE vault SET team_id = NULL WHERE id = 'vault_shared'",
            "UPDATE vault SET type = 'personal' WHERE id = 'vault_shared'",
        ] {
            assert!(query(broken).execute(&app.pool).await.is_err(), "{broken}");
        }
    })
    .await;
}
