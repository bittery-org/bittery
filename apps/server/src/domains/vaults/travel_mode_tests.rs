//! What somebody is sent while Travel mode is on, through the routes.
use axum::http::{HeaderMap, Method, StatusCode};
use serde_json::{json, Value};
use sqlx::{query, query_scalar};

use crate::test_support::{
    assign_user_to_team, authenticated_json_headers, seed_item, seed_team, seed_user, seed_vault,
    seed_vault_key, with_api_test_app, ApiTestApp,
};

const ENABLE: &str = "/api/v1/travel-mode/enable";

/// Alice owns the Team and all three Vaults, and Bob is in all of them. Someone waits for each Vault,
/// each has an Item with a file and a link, and something has happened in each.
async fn seed(app: &ApiTestApp) -> HeaderMap {
    let pool = &app.pool;
    for user in ["alice", "bob", "carol"] {
        seed_user(pool, user, user, &format!("{user}@example.com")).await;
    }
    seed_team(pool, "team", "Team", "alice", "organization").await;
    for (user, role) in [("alice", "owner"), ("bob", "member"), ("carol", "member")] {
        assign_user_to_team(pool, user, "team", role).await;
    }
    query("INSERT INTO team_invitation (id, team_id, email, role, invited_by_id, token_hash, status, expires_at) VALUES ('invitation', 'team', 'dora@example.com', 'member', 'alice', 'hash', 'pending', now() + interval '1 day')")
        .execute(pool)
        .await
        .unwrap();
    for vault in ["passport_vault", "secret_vault_1", "secret_vault_2"] {
        let name = format!("Name of {vault}");
        seed_vault(pool, vault, &name, "team", "alice", Some("team")).await;
        for (user, role) in [("alice", "owner"), ("bob", "member")] {
            let id = format!("{vault}_{user}");
            seed_vault_key(pool, &id, vault, user, "wrapped", role).await;
        }
        let item = format!("{vault}_item");
        seed_item(pool, &item, vault, "login", "data", "iv", "alice").await;
        for statement in [
            "INSERT INTO item_attachment (id, item_id, vault_id, blob_vault_id, storage_key, encrypted_name, encrypted_content_type, encryption_iv, encrypted_content_type_iv, encryption_algorithm, encrypted_attachment_key, attachment_key_iv, attachment_key_algorithm, file_size, uploaded_by) VALUES ($1 || '_file', $1 || '_item', $1, $1, $1 || '_key', 'name', 'type', 'iv', 'iv', 'AES-GCM', 'key', 'iv', 'AES-GCM', 1, 'alice')",
            "INSERT INTO share_link (id, item_id, created_by_id, token_hash, status, encrypted_item_data, encryption_iv, expires_at) VALUES ($1 || '_link', $1 || '_item', 'alice', $1, 'active', 'data', 'iv', now() + interval '1 day')",
            "INSERT INTO share_link (id, item_id, created_by_id, token_hash, status, encrypted_item_data, encryption_iv, expires_at) VALUES ($1 || '_link_of_bob', $1 || '_item', 'bob', 'bob' || $1, 'active', 'data', 'iv', now() + interval '1 day')",
            "INSERT INTO share_access_log (id, share_link_id, success) VALUES ('opened_' || $1, $1 || '_link', true)",
            "INSERT INTO audit_log (id, user_id, action, entity_type, entity_id) VALUES ('vault_' || $1, 'bob', 'vault_updated', 'vault', $1)",
            "INSERT INTO audit_log (id, user_id, action, entity_type, entity_id, metadata) VALUES ('item_' || $1, 'bob', 'item_created', 'item', $1 || '_item', json_build_object('vaultId', $1))",
            "INSERT INTO audit_log (id, user_id, action, entity_type, entity_id) VALUES ('link_' || $1, 'bob', 'share_created', 'share_link', $1 || '_link')",
            "INSERT INTO audit_log (id, user_id, action, entity_type, entity_id, metadata) VALUES ('import_' || $1, 'bob', 'item_import_rejected', 'operation', 'operation', json_build_object('vaultId', $1))",
            "INSERT INTO operation_outcome (user_id, operation_id, operation_kind, request_fingerprint, result_status, applied_payload) VALUES ('alice', $1 || '_operation', 'import_items', decode(repeat('ab', 32), 'hex'), 'applied', jsonb_build_object('vaultId', $1, 'importedCount', 3))",
            "INSERT INTO operation_outcome (user_id, operation_id, operation_kind, request_fingerprint, result_status, entity_id, entity_version) VALUES ('alice', $1 || '_item_operation', 'update_item', decode(repeat('ab', 32), 'hex'), 'applied', $1 || '_item', 2)",
            "INSERT INTO operation_outcome (user_id, operation_id, operation_kind, request_fingerprint, result_status, applied_payload) VALUES ('alice', $1 || '_link_operation', 'create_share', decode(repeat('ab', 32), 'hex'), 'applied', jsonb_build_object('shareLinkId', $1 || '_link', 'baseShareUrl', 'https://example.com', 'expiresAt', '2030-01-01T00:00:00Z'))",
            "INSERT INTO vault_access_waiting (vault_id, user_id, role) VALUES ($1, 'carol', 'member')",
            "INSERT INTO team_invitation_vault (invitation_id, vault_id, role, requested_by_id) VALUES ('invitation', $1, 'member', 'alice')",
            "INSERT INTO sync_event (id, event_type, entity_id, entity_type, vault_id, user_id) VALUES ('created_' || $1, 'vault_created', $1, 'vault', $1, 'alice')",
            "INSERT INTO sync_event (id, event_type, entity_id, entity_type, vault_id, user_id) VALUES ('starred_' || $1, 'item_favorite_updated', $1 || '_item', 'item', $1, 'alice')",
        ] {
            query(statement).bind(vault).execute(pool).await.unwrap();
        }
    }
    authenticated_json_headers(&app.issue_session("alice").await.token)
}

async fn get(app: &ApiTestApp, headers: &HeaderMap, path: &str) -> (StatusCode, Value) {
    let answer = app.api_json(Method::GET, path, None, headers.clone()).await;
    answer.assert_contract_status();
    (answer.status, answer.body)
}

async fn enable(app: &ApiTestApp, headers: &HeaderMap, staying: &[&str]) -> StatusCode {
    let body = json!({ "stayingVaultIds": staying });
    let answer = app
        .api_json(Method::POST, ENABLE, Some(body), headers.clone())
        .await;
    answer.assert_contract_status();
    answer.status
}

#[tokio::test]
async fn nothing_that_is_sent_names_a_vault_that_does_not_stay() {
    with_api_test_app("travel_mode_answers", |app| async move {
        let headers = seed(&app).await;
        let lists = [
            "/api/v1/users/me/vault-keys",
            "/api/v1/vaults",
            "/api/v1/sync/bootstrap?phase=vaults",
            "/api/v1/sync/bootstrap?phase=items",
            "/api/v1/sync/changes",
            "/api/v1/share-links",
            "/api/v1/teams/team/vaults",
            "/api/v1/teams/team/members",
            "/api/v1/teams/team/invitations",
            "/api/v1/teams/team/members/bob/access",
            "/api/v1/audit-events",
        ];
        for path in lists {
            let (status, body) = get(&app, &headers, path).await;
            assert_eq!(status, StatusCode::OK, "{path}: {body}");
            assert!(body.to_string().contains("secret_vault_1"), "{path}");
        }

        assert_eq!(
            enable(&app, &headers, &["passport_vault"]).await,
            StatusCode::OK
        );
        // Somebody shares another one during the journey.
        seed_vault(
            &app.pool,
            "secret_vault_3",
            "Name of secret_vault_3",
            "team",
            "bob",
            Some("team"),
        )
        .await;
        seed_vault_key(
            &app.pool,
            "late",
            "secret_vault_3",
            "alice",
            "wrapped",
            "admin",
        )
        .await;

        for path in lists {
            let (status, body) = get(&app, &headers, path).await;
            assert_eq!(status, StatusCode::OK, "{path}: {body}");
            assert!(!body.to_string().contains("secret_vault"), "{path}: {body}");
            assert!(body.to_string().contains("passport_vault"), "{path}");
        }
        for path in [
            "/api/v1/vaults/VAULT",
            "/api/v1/vaults/VAULT/items",
            "/api/v1/vaults/VAULT/members",
            "/api/v1/items/VAULT_item",
            "/api/v1/items/VAULT_item/authority",
            "/api/v1/items/VAULT_item/attachments",
            "/api/v1/items/VAULT_item/share-links",
            "/api/v1/share-links/VAULT_link/access-logs",
            "/api/v1/operations/VAULT_operation",
            "/api/v1/operations/VAULT_item_operation",
            "/api/v1/operations/VAULT_link_operation",
        ] {
            let stays = get(&app, &headers, &path.replace("VAULT", "passport_vault")).await;
            assert_eq!(stays.0, StatusCode::OK, "{path}: {}", stays.1);
            let goes = get(&app, &headers, &path.replace("VAULT", "secret_vault_1")).await;
            assert!(goes.0.is_client_error(), "{path}: {}", goes.1);
            assert!(!goes.1.to_string().contains("Name of"), "{path}");
        }
        // Somebody who changes what they see does not take away what they do not see.
        let path = "/api/v1/teams/team/invitations/invitation/vaults";
        let answer = app
            .api_json(
                Method::PUT,
                path,
                Some(json!({ "vaults": [] })),
                headers.clone(),
            )
            .await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        let left: i64 = query_scalar("SELECT count(*) FROM team_invitation_vault")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(left, 2);
        // Bob travels nowhere.
        let bob = authenticated_json_headers(&app.issue_session("bob").await.token);
        let (_, all) = get(&app, &bob, "/api/v1/vaults").await;
        assert_eq!(all["items"].as_array().unwrap().len(), 3);
        let path = "/api/v1/teams/team/members/bob";
        let removed = app.api_json(Method::DELETE, path, None, headers).await;
        assert_eq!(
            removed.body,
            json!({ "sharedVaultIds": ["passport_vault"] })
        );
    })
    .await;
}

/// Goes through the contract, so that a new route or a new kind of ID cannot be forgotten.
#[tokio::test]
async fn every_route_refuses_what_belongs_to_a_vault_that_does_not_stay() {
    // What the path of a route can name, and whose Vault that is.
    let of_a_vault = [
        ("vaultId", "VAULT"),
        ("itemId", "VAULT_item"),
        ("attachmentId", "VAULT_file"),
        ("linkId", "VAULT_link"),
        ("planId", "VAULT_plan"),
        ("operationId", "VAULT_operation"),
    ];
    let of_no_vault = [
        "attemptId",
        "invitationId",
        "kind",
        "sessionId",
        "teamId",
        "token",
        "userId",
    ];
    with_api_test_app("travel_mode_routes", |app| async move {
        let headers = seed(&app).await;
        for vault in ["passport_vault", "secret_vault_1"] {
            query("INSERT INTO vault_key_rotation_plan (id, vault_id, initiator_user_id, expected_key_version, idle_expires_at, absolute_expires_at) VALUES ($1 || '_plan', $1, 'alice', 1, now() + interval '1 hour', now() + interval '1 hour')")
                .bind(vault)
                .execute(&app.pool)
                .await
                .unwrap();
        }
        enable(&app, &headers, &["passport_vault"]).await;
        let contract: Value = serde_json::from_str(&crate::openapi_json()).unwrap();
        let mut refused = 0;
        for (path, operations) in contract["paths"].as_object().unwrap() {
            let names: Vec<_> = path
                .split('/')
                .filter_map(|part| part.strip_prefix('{')?.strip_suffix('}'))
                .collect();
            for name in &names {
                let is_known = of_no_vault.contains(name) || of_a_vault.iter().any(|(it, _)| it == name);
                assert!(is_known, "{path}: decide what {name} is during a journey");
            }
            let is_of_a_vault = |name: &&str| of_a_vault.iter().any(|(it, _)| it == name);
            if !names.iter().any(is_of_a_vault) {
                continue;
            }
            let fill = |vault: &str| {
                let path = of_a_vault.iter().fold(path.clone(), |path, (name, id)| {
                    path.replace(&format!("{{{name}}}"), &id.replace("VAULT", vault))
                });
                path.replace("{userId}", "bob").replace("{kind}", "item")
            };
            for (method, operation) in operations.as_object().unwrap() {
                let Ok(method) = method.to_uppercase().parse::<Method>() else {
                    continue;
                };
                let ask = async |vault: &str| {
                    let path = fill(vault);
                    app.api_json(method.clone(), &path, Some(json!({})), headers.clone()).await
                };
                let outcome = "#/components/schemas/OperationOutcome";
                let answer = &operation["responses"]["200"]["content"]["application/json"];
                let takes_queued_work = answer["schema"]["$ref"] == outcome && method != Method::GET;
                let home = ask("secret_vault_1").await;
                let is_refused = [
                    (StatusCode::FORBIDDEN, "Access denied to this vault"),
                    (StatusCode::NOT_FOUND, "Not found"),
                ]
                .contains(&(home.status, home.body["detail"].as_str().unwrap_or_default()));
                assert_eq!(is_refused, !takes_queued_work, "{method} {path}: {}", home.body);
                refused += usize::from(is_refused);
            }
        }
        assert!(refused > 20, "{refused}");
        let (status, _) = get(
            &app,
            &headers,
            "/api/v1/vault-key-rotation-plans/passport_vault_plan/preparation/item",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    })
    .await;
}

#[tokio::test]
async fn only_the_master_password_brings_a_vault_back() {
    with_api_test_app("travel_mode_twice", |app| async move {
        let headers = seed(&app).await;
        assert_eq!(
            enable(&app, &headers, &["nobodys_vault"]).await,
            StatusCode::BAD_REQUEST
        );
        assert_eq!(enable(&app, &headers, &[]).await, StatusCode::OK);
        assert_eq!(
            enable(&app, &headers, &["passport_vault", "secret_vault_1"]).await,
            StatusCode::CONFLICT
        );
        let (_, travel) = get(&app, &headers, "/api/v1/travel-mode").await;
        assert_eq!(travel["enabled"], json!(true));
        assert_eq!(travel["stayingVaultIds"], json!([]));
    })
    .await;
}

/// What a device has accepted for another Vault still arrives.
#[tokio::test]
async fn a_vault_created_on_the_way_stays_and_waiting_work_arrives() {
    with_api_test_app("travel_mode_work", |app| async move {
        let headers = seed(&app).await;
        enable(&app, &headers, &["passport_vault"]).await;
        let send = async |method, path: &str, body: Value| {
            let mut headers = headers.clone();
            let operation_id = format!("operation-{method}");
            headers.insert("idempotency-key", operation_id.parse().unwrap());
            let answer = app.api_json(method, path, Some(body), headers).await;
            answer.assert_contract_status();
            assert_eq!(
                answer.body["result"]["status"], "applied",
                "{}",
                answer.body
            );
        };

        send(
            Method::PUT,
            "/api/v1/vaults/made_on_the_way",
            json!({ "name": "New", "vaultType": "personal", "encryptedVaultKey": "wrapped", "icon": "lock" }),
        )
        .await;
        send(
            Method::POST,
            "/api/v1/vaults/secret_vault_1/deletions",
            json!({ "items": 1, "trashed": 0 }),
        )
        .await;

        let (_, travel) = get(&app, &headers, "/api/v1/travel-mode").await;
        assert_eq!(
            travel["stayingVaultIds"],
            json!(["passport_vault", "made_on_the_way"])
        );
        let (_, seen) = get(&app, &headers, "/api/v1/vaults").await;
        assert_eq!(seen["items"].as_array().unwrap().len(), 2);
        let (_, changes) = get(&app, &headers, "/api/v1/sync/changes").await;
        assert!(changes.to_string().contains("made_on_the_way"));
        // A star outlives a deleted Vault. It names the ID of the Item then, and no Vault.
        for event in changes["events"].as_array().unwrap() {
            let is_a_star = event["type"] == "item_favorite_updated";
            let names_it = event.to_string().contains("secret_vault");
            assert!(!names_it || is_a_star && event["vaultId"].is_null(), "{event}");
        }
    })
    .await;
}
