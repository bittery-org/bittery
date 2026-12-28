//! Replacing the key of one Vault, through its routes.
use axum::http::{Method, StatusCode};
use serde_json::{json, Value};
use sqlx::{query, query_as, query_scalar, PgPool};

use crate::http::limits::ITEM_CIPHERTEXT_BYTES;
use bittery_crypto_core::{VaultKeyWrapContext, WrappedVaultKeyData};

use crate::test_support::{
    assign_user_to_team, authenticated_json_headers, overtaken_by, own_vault_key, seed_item,
    seed_team, seed_user, seed_vault, seed_vault_key, vault_key_for_member, with_api_test_app,
    with_api_test_app_state, with_test_config, ApiTestApp, ApiTestResponse,
};

/// Alice owns the Team and its Vault. Each of the others is named after their role in the Vault.
async fn seed(pool: &PgPool) {
    for user in ["alice", "admin", "member", "reader", "outsider"] {
        seed_user(pool, user, user, &format!("{user}@example.com")).await;
    }
    seed_team(pool, "team", "Team", "alice", "organization").await;
    assign_user_to_team(pool, "alice", "team", "owner").await;
    seed_vault(pool, "vault", "Vault", "team", "alice", Some("team")).await;
    for (user, role) in [
        ("alice", "owner"),
        ("admin", "admin"),
        ("member", "member"),
        ("reader", "read-only"),
    ] {
        assign_user_to_team(
            pool,
            user,
            "team",
            if user == "alice" { "owner" } else { "member" },
        )
        .await;
        seed_vault_key(pool, &format!("key-{user}"), "vault", user, "old-key", role).await;
    }
    seed_item(
        pool, "item", "vault", "login", "old-data", "old-iv", "member",
    )
    .await;
    // A Move brought the file here from another Vault.
    query("INSERT INTO item_attachment (id, item_id, vault_id, blob_vault_id, storage_key, encrypted_attachment_key, attachment_key_iv, attachment_key_algorithm, envelope_version, encrypted_name, encrypted_content_type, encryption_iv, encrypted_content_type_iv, encryption_algorithm, file_size, uploaded_by) VALUES ('file', 'item', 'vault', 'first-vault', 'attachments/file', 'old-file-key', 'old-iv', 'AES-GCM-AAD-V1', 3, 'name', 'type', 'iv', 'iv', 'AES-GCM-AAD-V1', 1, 'member')")
        .execute(pool)
        .await
        .unwrap();
}

/// Sends each request in a Session of its own, as a Device that was away would.
async fn send(
    app: &ApiTestApp,
    user: &str,
    method: Method,
    path: &str,
    body: Option<Value>,
) -> ApiTestResponse {
    let session = app.issue_session(user).await;
    let answer = app
        .api_json(
            method,
            path,
            body,
            authenticated_json_headers(&session.token),
        )
        .await;
    answer.assert_contract_status();
    answer
}

async fn create(app: &ApiTestApp, user: &str) -> ApiTestResponse {
    send(
        app,
        user,
        Method::POST,
        "/api/v1/vaults/vault/key-rotation-plans",
        None,
    )
    .await
}

async fn read(app: &ApiTestApp, user: &str, plan: &str, kind: &str) -> ApiTestResponse {
    let path = format!("/api/v1/vault-key-rotation-plans/{plan}/preparation/{kind}");
    send(app, user, Method::GET, &path, None).await
}

async fn stage(
    app: &ApiTestApp,
    user: &str,
    plan: &str,
    kind: &str,
    outputs: Value,
) -> ApiTestResponse {
    let path = format!("/api/v1/vault-key-rotation-plans/{plan}/staged/{kind}");
    let body = json!({ "outputs": outputs });
    send(app, user, Method::PUT, &path, Some(body)).await
}

async fn finalize(app: &ApiTestApp, user: &str, plan: &str) -> ApiTestResponse {
    let path = format!("/api/v1/vault-key-rotation-plans/{plan}/finalize");
    send(app, user, Method::POST, &path, None).await
}

fn output(id: &str, payload: Value) -> Value {
    json!([{ "id": id, "payload": payload.to_string() }])
}

fn item_output() -> Value {
    json!({ "encryptedData": "new-data", "encryptionIv": "new-iv", "encryptionAlgorithm": "AES-GCM-AAD-V1" })
}

fn file_output(envelope_version: i32) -> Value {
    json!({ "encryptedAttachmentKey": "new-file-key", "attachmentKeyIv": "new-iv", "attachmentKeyAlgorithm": "AES-GCM-AAD-V1", "envelopeVersion": envelope_version })
}

/// The new key for this person, as `user` wraps it.
fn new_key(id: &str, user: &str) -> String {
    match id == user {
        // A plan replaces version 1.
        true => own_vault_key("vault", id, 2),
        false => vault_key_for_member(id),
    }
}

/// A plan of this User with every output uploaded.
async fn staged_plan(app: &ApiTestApp, user: &str) -> String {
    let created = create(app, user).await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.body);
    let plan = created.body["id"].as_str().unwrap().to_owned();
    let members = read(app, user, &plan, "member").await;
    for member in members.body["records"].as_array().unwrap() {
        let id = member["id"].as_str().unwrap();
        let key = json!({ "encryptedVaultKey": new_key(id, user) });
        let stored = stage(app, user, &plan, "member", output(id, key)).await;
        assert_eq!(stored.status, StatusCode::NO_CONTENT, "{}", stored.body);
    }
    for (kind, id, payload) in [
        ("item", "item", item_output()),
        ("attachment", "file", file_output(3)),
    ] {
        let stored = stage(app, user, &plan, kind, output(id, payload)).await;
        assert_eq!(stored.status, StatusCode::NO_CONTENT, "{}", stored.body);
    }
    plan
}

async fn key_state(pool: &PgPool) -> (i32, bool) {
    query_as("SELECT key_version, key_rotation_due FROM vault WHERE id = 'vault'")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Everything a rotation may touch.
async fn vault_content(pool: &PgPool) -> Vec<String> {
    query_scalar("SELECT user_id || ':' || encrypted_vault_key FROM vault_key WHERE vault_id = 'vault' UNION ALL SELECT id || ':' || encrypted_data || ':' || version FROM item UNION ALL SELECT id || ':' || encrypted_attachment_key || ':' || envelope_version || ':' || blob_vault_id FROM item_attachment ORDER BY 1")
        .fetch_all(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn an_owner_or_admin_replaces_the_key_and_leaves_every_content_version_alone() {
    for user in ["alice", "admin"] {
        with_api_test_app("rotation_replaces_key", |app| async move {
            seed(&app.pool).await;
            query("UPDATE vault SET key_rotation_due = true")
                .execute(&app.pool)
                .await
                .unwrap();
            let created = create(&app, user).await;
            assert_eq!(created.body["expectedKeyVersion"], 1);
            assert_eq!(created.body["encryptedVaultKey"], "old-key");
            let plan = staged_plan(&app, user).await;

            let done = finalize(&app, user, &plan).await;

            assert_eq!(done.status, StatusCode::OK, "{}", done.body);
            assert_eq!(done.body, json!({ "vaultId": "vault", "keyVersion": 2 }));
            assert_eq!(key_state(&app.pool).await, (2, false));
            assert_eq!(
                vault_content(&app.pool).await,
                [
                    format!("admin:{}", new_key("admin", user)),
                    format!("alice:{}", new_key("alice", user)),
                    "file:new-file-key:3:first-vault".into(),
                    "item:new-data:1".into(),
                    format!("member:{}", new_key("member", user)),
                    format!("reader:{}", new_key("reader", user)),
                ]
            );
            // Whoever replaced the key has to be able to open it.
            let own: String = query_scalar("SELECT encrypted_vault_key FROM vault_key WHERE vault_id = 'vault' AND user_id = $1")
                .bind(user)
                .fetch_one(&app.pool)
                .await
                .unwrap();
            let own: WrappedVaultKeyData = serde_json::from_str(&own).unwrap();
            assert_eq!(own.context, VaultKeyWrapContext::new("vault", user, 2));
            let events: i64 = query_scalar(
                "SELECT COUNT(*) FROM sync_event WHERE event_type = 'vault_key_rotated' AND vault_id = 'vault'",
            )
            .fetch_one(&app.pool)
            .await
            .unwrap();
            assert_eq!(events, 1);
        })
        .await;
    }
}

#[tokio::test]
async fn a_member_without_management_rights_gets_no_step_of_a_plan() {
    with_api_test_app("rotation_roles", |app| async move {
        seed(&app.pool).await;
        let before = vault_content(&app.pool).await;
        let plan = staged_plan(&app, "alice").await;
        for user in ["member", "reader", "outsider"] {
            assert_eq!(create(&app, user).await.status, StatusCode::FORBIDDEN);
        }
        // Somebody else's plan does not exist for them, whatever their role is.
        for user in ["admin", "member", "reader", "outsider"] {
            for answer in [
                read(&app, user, &plan, "item").await,
                stage(&app, user, &plan, "item", output("item", item_output())).await,
                finalize(&app, user, &plan).await,
            ] {
                assert_eq!(answer.status, StatusCode::NOT_FOUND, "{}", answer.body);
            }
        }
        assert_eq!(vault_content(&app.pool).await, before);
        assert_eq!(key_state(&app.pool).await.0, 1);
    })
    .await;
}

#[tokio::test]
async fn losing_the_role_ends_an_open_plan() {
    for change in [
        "UPDATE vault_key SET role = 'member' WHERE user_id = 'admin'",
        "UPDATE vault_key SET role = 'read-only' WHERE user_id = 'admin'",
        "DELETE FROM vault_key WHERE user_id = 'admin'",
    ] {
        with_api_test_app("rotation_role_lost", |app| async move {
            seed(&app.pool).await;
            let plan = staged_plan(&app, "admin").await;
            query(change).execute(&app.pool).await.unwrap();
            let before = vault_content(&app.pool).await;

            for answer in [
                read(&app, "admin", &plan, "item").await,
                stage(&app, "admin", &plan, "item", output("item", item_output())).await,
                finalize(&app, "admin", &plan).await,
            ] {
                assert_eq!(answer.status, StatusCode::FORBIDDEN, "{}", answer.body);
            }
            assert_eq!(vault_content(&app.pool).await, before);
        })
        .await;
    }
}

/// Each change commits while the finalization already waits for its turn.
#[tokio::test]
async fn a_write_ahead_of_the_finalization_makes_the_plan_stale() {
    for change in [
        "UPDATE item SET version = version + 1",
        "INSERT INTO item (id, vault_id, category, encrypted_data, encryption_iv, encryption_algorithm, encryption_version, encrypted_by_user_id, last_modified_by) SELECT 'late', vault_id, category, encrypted_data, encryption_iv, encryption_algorithm, encryption_version, encrypted_by_user_id, last_modified_by FROM item",
        "DELETE FROM item",
        "DELETE FROM item_attachment",
        "UPDATE item_attachment SET envelope_version = 4",
        "UPDATE vault SET key_version = 2",
        "INSERT INTO vault_key (id, vault_id, user_id, encrypted_vault_key, role) VALUES ('late', 'vault', 'outsider', 'old-key', 'member')",
        "WITH gone AS (DELETE FROM vault_key WHERE user_id = 'member') UPDATE vault SET key_rotation_due = true",
        "UPDATE vault_key SET role = 'read-only' WHERE user_id = 'member'",
        // Alice changed her password. Her new wrapped key must not be replaced by one under the old.
        "UPDATE vault_key SET encrypted_vault_key = 'rewrapped' WHERE user_id = 'alice'",
    ] {
        with_api_test_app("rotation_stale", |app| async move {
            seed(&app.pool).await;
            query("UPDATE vault SET key_rotation_due = true")
                .execute(&app.pool)
                .await
                .unwrap();
            let plan = staged_plan(&app, "alice").await;

            let answer = overtaken_by(&app.pool, change, finalize(&app, "alice", &plan)).await;

            assert_eq!(answer.status, StatusCode::CONFLICT, "{change}: {}", answer.body);
            let content = vault_content(&app.pool).await.join(" ");
            assert!(!content.contains("new-"), "{change}: {content}");
            assert!(key_state(&app.pool).await.1, "{change}: the Vault stays due");
            // The plan is used up. A client starts over with a new one.
            let again = finalize(&app, "alice", &plan).await;
            assert_eq!(again.status, StatusCode::NOT_FOUND);
        })
        .await;
    }
}

#[tokio::test]
async fn finalizing_again_returns_the_stored_result() {
    with_api_test_app("rotation_repeat", |app| async move {
        seed(&app.pool).await;
        let plan = staged_plan(&app, "alice").await;
        let first = finalize(&app, "alice", &plan).await;
        let next = staged_plan(&app, "alice").await;
        finalize(&app, "alice", &next).await;

        let again = finalize(&app, "alice", &plan).await;

        assert_eq!(again.status, StatusCode::OK);
        assert_eq!(again.body, first.body);
        assert_eq!(key_state(&app.pool).await.0, 3);
        let rest: i64 = query_scalar("SELECT COUNT(*) FROM vault_key_rotation_plan_record")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(rest, 0, "no copy of the old ciphertext stays behind");
        let late = stage(&app, "alice", &plan, "item", output("item", item_output())).await;
        assert_eq!(late.status, StatusCode::CONFLICT);
    })
    .await;
}

#[tokio::test]
async fn an_item_of_the_largest_allowed_size_can_be_rotated() {
    with_api_test_app("rotation_largest_item", |app| async move {
        seed(&app.pool).await;
        let largest = "x".repeat(ITEM_CIPHERTEXT_BYTES as usize);
        seed_item(&app.pool, "large", "vault", "login", &largest, "iv", "alice").await;
        let plan = staged_plan(&app, "alice").await;
        let mut seen = Vec::new();
        let mut cursor = String::new();
        loop {
            let page = read(&app, "alice", &plan, &format!("item?cursor={cursor}")).await;
            assert_eq!(page.status, StatusCode::OK, "{}", page.body["code"]);
            for record in page.body["records"].as_array().unwrap() {
                seen.push(record["id"].as_str().unwrap().to_owned());
            }
            match page.body["nextCursor"].as_str() {
                Some(next) => cursor = next.to_owned(),
                None => break,
            }
        }
        assert_eq!(seen, ["item", "large"]);
        let unfinished = finalize(&app, "alice", &plan).await;
        assert_eq!(unfinished.status, StatusCode::BAD_REQUEST);
        let sealed = json!({ "encryptedData": "y".repeat(largest.len()), "encryptionIv": "iv", "encryptionAlgorithm": "AES-GCM-AAD-V1" });

        let stored = stage(&app, "alice", &plan, "item", output("large", sealed)).await;

        assert_eq!(stored.status, StatusCode::NO_CONTENT, "{}", stored.body);
        assert_eq!(finalize(&app, "alice", &plan).await.status, StatusCode::OK);
        let too_large = json!({ "encryptedData": "y".repeat(largest.len() + 1), "encryptionIv": "iv", "encryptionAlgorithm": "a" });
        let next = create(&app, "alice").await;
        let next = next.body["id"].as_str().unwrap();
        let refused = stage(&app, "alice", next, "item", output("large", too_large)).await;
        assert_eq!(refused.status, StatusCode::BAD_REQUEST);
    })
    .await;
}

/// Any Member with write access can store text that is no ciphertext. It must not block a new key.
#[tokio::test]
async fn an_item_nobody_can_open_passes_through_unchanged() {
    with_api_test_app("rotation_damaged_item", |app| async move {
        seed(&app.pool).await;
        let damaged = "-".repeat(ITEM_CIPHERTEXT_BYTES as usize);
        seed_item(&app.pool, "large", "vault", "login", &damaged, "iv", "member").await;
        let plan = staged_plan(&app, "alice").await;
        let page = read(&app, "alice", &plan, "item?cursor=item").await;
        let record = &page.body["records"][0];
        let input: Value = serde_json::from_str(record["payload"].as_str().unwrap()).unwrap();
        let same = json!({ "encryptedData": input["encryptedData"], "encryptionIv": "iv", "encryptionAlgorithm": "a" });

        let stored = stage(&app, "alice", &plan, "item", output("large", same)).await;

        assert_eq!(stored.status, StatusCode::NO_CONTENT, "{}", stored.body);
        assert_eq!(finalize(&app, "alice", &plan).await.status, StatusCode::OK);
        let kept: bool = query_scalar("SELECT encrypted_data = $1 FROM item WHERE id = 'large'")
            .bind(&damaged)
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert!(kept);
    })
    .await;
}

#[tokio::test]
async fn outputs_must_fit_the_plan() {
    with_api_test_app("rotation_outputs", |app| async move {
        seed(&app.pool).await;
        let plan = staged_plan(&app, "alice").await;
        let repeated = stage(&app, "alice", &plan, "item", output("item", item_output())).await;
        assert_eq!(repeated.status, StatusCode::NO_CONTENT);
        let mut other = item_output();
        other["encryptedData"] = json!("other");
        for (kind, outputs, expected) in [
            ("item", output("item", other), StatusCode::CONFLICT),
            (
                "item",
                output("foreign", item_output()),
                StatusCode::BAD_REQUEST,
            ),
            ("item", output("item", json!({})), StatusCode::BAD_REQUEST),
            (
                "member",
                output("alice", json!({ "encryptedVaultKey": " " })),
                StatusCode::BAD_REQUEST,
            ),
            // Each in the form of the other.
            (
                "member",
                output(
                    "alice",
                    json!({ "encryptedVaultKey": vault_key_for_member("alice") }),
                ),
                StatusCode::BAD_REQUEST,
            ),
            (
                "member",
                output(
                    "member",
                    json!({ "encryptedVaultKey": own_vault_key("vault", "member", 2) }),
                ),
                StatusCode::BAD_REQUEST,
            ),
            // A file key wrapped for the next envelope version could never be opened.
            (
                "attachment",
                output("file", file_output(4)),
                StatusCode::BAD_REQUEST,
            ),
            ("item", json!([]), StatusCode::BAD_REQUEST),
        ] {
            let answer = stage(&app, "alice", &plan, kind, outputs).await;
            assert_eq!(answer.status, expected, "{kind}: {}", answer.body);
        }
    })
    .await;
}

/// A rotation sends content that nobody can open back as it is. What fits no plan is not stored.
#[tokio::test]
async fn content_that_would_block_a_rotation_is_not_stored() {
    let long = "x".repeat(65);
    for (field, value) in [
        ("encryptedData", ""),
        ("encryptionIv", ""),
        ("encryptionIv", long.as_str()),
        ("encryptionAlgorithm", ""),
        ("encryptionAlgorithm", long.as_str()),
    ] {
        with_api_test_app("rotation_unfit_content", |app| async move {
            seed(&app.pool).await;
            let before = vault_content(&app.pool).await;
            let mut sealed = json!({ "encryptedData": "data", "encryptionIv": "iv", "encryptionAlgorithm": "a" });
            sealed[field] = json!(value);
            let mut created = sealed.clone();
            created["category"] = json!("login");
            let mut imported = created.clone();
            imported["itemId"] = json!("item_imported");
            created["vaultKeyVersion"] = json!(1);
            let mut updated = sealed.clone();
            updated["vaultId"] = json!("vault");
            updated["vaultKeyVersion"] = json!(1);
            let mut moved = sealed;
            moved["sourceVaultId"] = json!("vault");
            moved["targetVaultId"] = json!("vault");
            moved["targetVaultKeyVersion"] = json!(1);
            moved["attachments"] = json!([]);
            for (method, path, body) in [
                (Method::PUT, "/api/v1/vaults/vault/items/item_created", created),
                (Method::PATCH, "/api/v1/items/item", updated),
                (
                    Method::POST,
                    "/api/v1/vaults/vault/item-imports",
                    json!({ "vaultKeyVersion": 1, "items": [imported] }),
                ),
                (Method::POST, "/api/v1/items/item/moves", moved),
            ] {
                let session = app.issue_session("member").await;
                let mut headers = authenticated_json_headers(&session.token);
                headers.insert("idempotency-key", path.parse().unwrap());
                headers.insert("if-match", "\"1\"".parse().unwrap());
                let answer = app.api_json(method, path, Some(body), headers).await;
                assert_eq!(
                    answer.body["result"],
                    json!({ "status": "rejected", "code": "invalid_ciphertext" }),
                    "{path} with {field}: {}",
                    answer.body
                );
            }
            assert_eq!(vault_content(&app.pool).await, before);
        })
        .await;
    }
}

#[tokio::test]
async fn an_item_id_that_no_client_would_choose_is_refused() {
    with_api_test_app("rotation_item_ids", |app| async move {
        seed(&app.pool).await;
        let mut sealed = json!({ "category": "login", "encryptedData": "data", "encryptionIv": "iv", "encryptionAlgorithm": "a" });
        let mut imported = sealed.clone();
        imported["itemId"] = json!("a b");
        sealed["vaultKeyVersion"] = json!(1);
        for (method, path, body) in [
            (Method::PUT, "/api/v1/vaults/vault/items/a%20b", sealed),
            (
                Method::POST,
                "/api/v1/vaults/vault/item-imports",
                json!({ "vaultKeyVersion": 1, "items": [imported] }),
            ),
        ] {
            let session = app.issue_session("member").await;
            let mut headers = authenticated_json_headers(&session.token);
            headers.insert("idempotency-key", "op".parse().unwrap());
            let answer = app.api_json(method, path, Some(body), headers).await;
            assert_eq!(answer.status, StatusCode::BAD_REQUEST, "{path}: {}", answer.body);
        }
    })
    .await;
}

/// Core goes on behind the last ID of a page, so the order has to be the one of the bytes.
#[tokio::test]
async fn items_come_in_byte_order() {
    with_api_test_app("rotation_item_order", |app| async move {
        seed(&app.pool).await;
        for id in ["B", "a", "C", "_"] {
            seed_item(&app.pool, id, "vault", "login", "old-data", "iv", "member").await;
        }
        let plan = staged_plan(&app, "alice").await;
        let mut seen = Vec::new();
        let mut query = String::from("item?limit=2");
        loop {
            let page = read(&app, "alice", &plan, &query).await;
            for record in page.body["records"].as_array().unwrap() {
                seen.push(record["id"].as_str().unwrap().to_owned());
            }
            match page.body["nextCursor"].as_str() {
                Some(next) => query = format!("item?limit=2&cursor={next}"),
                None => break,
            }
        }
        assert_eq!(seen, ["B", "C", "_", "a", "item"]);
        for id in ["B", "a", "C", "_"] {
            let stored = stage(&app, "alice", &plan, "item", output(id, item_output())).await;
            assert_eq!(stored.status, StatusCode::NO_CONTENT, "{}", stored.body);
        }
        assert_eq!(finalize(&app, "alice", &plan).await.status, StatusCode::OK);
    })
    .await;
}

#[tokio::test]
async fn a_new_plan_replaces_the_open_one_of_the_same_user_and_vault() {
    with_api_test_app("rotation_one_plan", |app| async move {
        seed(&app.pool).await;
        seed_vault(&app.pool, "second", "Second", "personal", "alice", None).await;
        seed_vault_key(&app.pool, "second-key", "second", "alice", "key", "owner").await;
        let done = staged_plan(&app, "alice").await;
        finalize(&app, "alice", &done).await;
        let elsewhere = send(
            &app,
            "alice",
            Method::POST,
            "/api/v1/vaults/second/key-rotation-plans",
            None,
        )
        .await;
        let of_admin = create(&app, "admin").await;
        let first = create(&app, "alice").await;

        let second = create(&app, "alice").await;

        let mut left: Vec<String> = query_scalar("SELECT id FROM vault_key_rotation_plan")
            .fetch_all(&app.pool)
            .await
            .unwrap();
        left.sort();
        let id = |answer: &ApiTestResponse| answer.body["id"].as_str().unwrap().to_owned();
        let mut expected = vec![done, id(&elsewhere), id(&of_admin), id(&second)];
        expected.sort();
        assert_eq!(left, expected);
        let stale = read(&app, "alice", &id(&first), "item").await;
        assert_eq!(stale.status, StatusCode::NOT_FOUND);
    })
    .await;
}

/// Copying a large Vault takes long. It must not hold up every other write on the Server.
#[tokio::test]
async fn creating_a_plan_does_not_wait_for_other_writes() {
    with_api_test_app("rotation_plan_order", |app| async move {
        seed(&app.pool).await;
        let ahead = crate::db::events::begin_sync_event_transaction(&app.pool)
            .await
            .unwrap();
        let created =
            tokio::time::timeout(std::time::Duration::from_secs(5), create(&app, "alice"))
                .await
                .expect("a plan needs no turn");
        assert_eq!(created.status, StatusCode::OK, "{}", created.body);
        drop(ahead);
    })
    .await;
}

#[tokio::test]
async fn plans_are_limited_for_each_user() {
    with_api_test_app_state(
        "rotation_plan_limit",
        |state| with_test_config(state, &[("RATE_LIMIT_KEY_ROTATION", "2")]),
        |app| async move {
            seed(&app.pool).await;
            for expected in [
                StatusCode::OK,
                StatusCode::OK,
                StatusCode::TOO_MANY_REQUESTS,
            ] {
                assert_eq!(create(&app, "alice").await.status, expected);
            }
            assert_eq!(create(&app, "admin").await.status, StatusCode::OK);
        },
    )
    .await;
}

#[tokio::test]
async fn a_page_of_outputs_is_stored_as_a_whole_or_not_at_all() {
    with_api_test_app("rotation_page_as_a_whole", |app| async move {
        seed(&app.pool).await;
        let created = create(&app, "alice").await;
        let plan = created.body["id"].as_str().unwrap().to_owned();
        let page = |member: &str, admin: &str| {
            let key = |key: &str| json!({ "encryptedVaultKey": vault_key_for_member(key) }).to_string();
            json!([
                { "id": "member", "payload": key(member) },
                { "id": "admin", "payload": key(admin) },
            ])
        };
        let mut with_a_stranger = page("one", "one");
        with_a_stranger[1]["id"] = "nobody".into();
        for (outputs, status) in [
            (with_a_stranger, StatusCode::BAD_REQUEST),
            (page("one", "one"), StatusCode::NO_CONTENT),
            // Sent again after a lost answer.
            (page("one", "one"), StatusCode::NO_CONTENT),
            (page("one", "two"), StatusCode::CONFLICT),
        ] {
            let stored = stage(&app, "alice", &plan, "member", outputs).await;
            assert_eq!(stored.status, status, "{}", stored.body);
        }
        let stored: Vec<(String, String)> = query_as("SELECT entity_id, output::jsonb->>'encryptedVaultKey' FROM vault_key_rotation_plan_record WHERE output IS NOT NULL ORDER BY entity_id")
            .fetch_all(&app.pool)
            .await
            .unwrap();
        let one = |id: &str| (id.to_owned(), vault_key_for_member("one"));
        assert_eq!(stored, [one("admin"), one("member")]);
    })
    .await;
}

/// Otherwise a new key could bring any size into a Vault, however full it is.
#[tokio::test]
async fn a_new_key_makes_no_item_larger() {
    with_api_test_app("rotation_size", |app| async move {
        seed(&app.pool).await;
        let plan = staged_plan(&app, "alice").await;
        let (id, stored): (String, String) =
            sqlx::query_as("SELECT id, encrypted_data FROM item WHERE vault_id = 'vault' LIMIT 1")
                .fetch_one(&app.pool)
                .await
                .unwrap();
        let sealed = |data: String| {
            json!({ "encryptedData": data, "encryptionIv": "new-iv", "encryptionAlgorithm": "AES-GCM-AAD-V1" })
        };
        query("UPDATE vault_key_rotation_plan_record SET output = NULL WHERE plan_id = $1 AND entity_id = $2")
            .bind(&plan)
            .bind(&id)
            .execute(&app.pool)
            .await
            .unwrap();
        for (length, status) in [
            (stored.len() + 1, StatusCode::BAD_REQUEST),
            (stored.len(), StatusCode::NO_CONTENT),
        ] {
            let page = output(&id, sealed("z".repeat(length)));
            let answer = stage(&app, "alice", &plan, "item", page).await;
            assert_eq!(answer.status, status, "{}", answer.body);
        }
    })
    .await;
}
