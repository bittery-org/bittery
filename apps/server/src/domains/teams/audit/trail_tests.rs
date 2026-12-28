//! What stays in the log of a Team, through the routes that write it.
use std::sync::Arc;

use axum::http::{HeaderMap, HeaderValue, Method, StatusCode};
use serde_json::{json, Value};
use sqlx::{query, PgPool};

use crate::{
    db::events::hash_token,
    test_support::{
        assign_user_to_team, authenticated_json_headers, own_vault_key, seed_item, seed_team,
        seed_user, seed_vault, seed_vault_key, with_api_test_app, with_api_test_app_state,
        ApiTestApp, ApiTestResponse, RecordingObjectStorage,
    },
};

const TOKEN: &str = "RuntimeOwnsThisToken1234567890ab";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nfixture";

/// Alice owns the Team. Bob owns `shared`, which Carol is in too, and Alice only reads there. Dora is in a Team of
/// her own.
async fn seed(pool: &PgPool) {
    for (user, name) in [
        ("alice", "Alice"),
        ("bob", "Bob Example"),
        ("carol", "Carol Example"),
        ("dora", "Dora"),
    ] {
        seed_user(pool, user, name, &format!("{user}@example.com")).await;
    }
    seed_team(pool, "team", "Team", "alice", "organization").await;
    seed_team(pool, "doras", "Dora's Team", "dora", "personal").await;
    for (user, team, role) in [
        ("alice", "team", "owner"),
        ("bob", "team", "member"),
        ("carol", "team", "member"),
        ("dora", "doras", "owner"),
    ] {
        assign_user_to_team(pool, user, team, role).await;
    }
    seed_vault(pool, "shared", "Shared", "team", "bob", Some("team")).await;
    seed_vault_key(pool, "shared-bob", "shared", "bob", "wrapped", "owner").await;
    seed_vault_key(pool, "shared-carol", "shared", "carol", "wrapped", "member").await;
    seed_vault_key(
        pool,
        "shared-alice",
        "shared",
        "alice",
        "wrapped",
        "read-only",
    )
    .await;
    seed_item(pool, "router", "shared", "login", "data", "iv", "bob").await;
}

async fn send(
    app: &ApiTestApp,
    user: &str,
    method: Method,
    path: &str,
    body: Option<Value>,
) -> ApiTestResponse {
    let mut headers = authenticated_json_headers(&app.issue_session(user).await.token);
    let operation = format!("{:032x}", rand::random::<u128>());
    // An answer with a link in it is never kept.
    if !path.contains("invitations") {
        let operation = HeaderValue::from_str(&operation).unwrap();
        headers.insert("idempotency-key", operation);
    }
    if let Some(version) = body.as_ref().and_then(|body| body["ifMatch"].as_i64()) {
        let version = HeaderValue::from_str(&format!("\"{version}\"")).unwrap();
        headers.insert("if-match", version);
        headers.insert(
            "content-type",
            HeaderValue::from_static("application/merge-patch+json"),
        );
    }
    let body = body.map(|mut body| {
        body.as_object_mut().unwrap().remove("ifMatch");
        body
    });
    let answer = app
        .api_json_proved(method, &format!("/api/v1/{path}"), body, headers)
        .await;
    assert!(answer.status.is_success(), "{path}: {}", answer.body);
    assert_ne!(
        answer.body["result"]["status"], "rejected",
        "{path}: {}",
        answer.body
    );
    answer
}

async fn log(app: &ApiTestApp, reader: &str, filter: &str) -> Vec<Value> {
    let path = format!("audit-events?limit=100&{filter}");
    let answer = send(app, reader, Method::GET, &path, None).await;
    answer.body["events"].as_array().unwrap().clone()
}

fn told(events: &[Value]) -> Vec<String> {
    let mut told: Vec<String> = events
        .iter()
        .map(|event| {
            let text = |value: &Value| value.as_str().unwrap_or("nobody").to_owned();
            format!(
                "{}: {}",
                text(&event["actor"]["name"]),
                text(&event["action"])
            )
        })
        .collect();
    told.sort();
    told
}

fn new_item() -> Value {
    json!({ "category": "login", "encryptedData": "ZGF0YQ==", "encryptionIv": "aXY=", "encryptionAlgorithm": "AES-GCM-AAD-V1", "vaultKeyVersion": 1 })
}

fn edit(version: i32) -> Value {
    json!({ "ifMatch": version, "vaultId": "shared", "vaultKeyVersion": 1, "encryptedData": "bmV3", "encryptionIv": "aXY=", "encryptionAlgorithm": "AES-GCM-AAD-V1" })
}

async fn open_link(app: &ApiTestApp, token: &str) {
    let path = format!("/api/v1/public/share-links/{token}/accesses");
    let opened = app.api_json(Method::POST, &path, None, HeaderMap::new());
    let opened = opened.await;
    assert_eq!(opened.status, StatusCode::OK, "{}", opened.body);
}

async fn make_link(app: &ApiTestApp, user: &str, item: &str, token: &str) {
    let link = json!({
        "tokenHash": hash_token(token), "accessMode": "anyone", "expiresIn": "30days",
        "encryptedItemData": "c2VhbGVk", "encryptionIv": "aXY="
    });
    let path = format!("items/{item}/share-links");
    send(app, user, Method::POST, &path, Some(link)).await;
}

#[tokio::test]
async fn what_somebody_did_stays_in_the_log_after_they_leave_or_delete_their_account() {
    with_api_test_app("audit_trail_left", |app| async move {
        seed(&app.pool).await;
        send(&app, "bob", Method::PUT, "vaults/shared/items/item_of_bob", Some(new_item())).await;
        make_link(&app, "bob", "router", TOKEN).await;
        open_link(&app, TOKEN).await;
        send(&app, "bob", Method::DELETE, "teams/team/members/bob", None).await;
        // What Bob does afterwards belongs to a Team of his own.
        let kit = json!({ "encryptedMasterKey": "key", "recoveryKeyHint": "R1-ABCDEF", "recoveryKeyProof": "ab".repeat(32) });
        send(&app, "bob", Method::PUT, "users/me/recovery-key", Some(kit)).await;

        send(&app, "carol", Method::PUT, "vaults/shared/items/item_of_carol", Some(new_item())).await;
        make_link(&app, "carol", "router", "TheOtherLinkHasThisToken12345678").await;
        open_link(&app, "TheOtherLinkHasThisToken12345678").await;
        send(&app, "alice", Method::PUT, "vaults/vault_of_alice", Some(json!({ "name": "Own", "vaultType": "personal", "encryptedVaultKey": own_vault_key("vault_of_alice", "alice", 1), "icon": "lock" }))).await;
        let mut headers = authenticated_json_headers(&app.issue_session("carol").await.token);
        let request = "3f2504e0-4f89-41d3-9a0c-0305e82c3301";
        headers.insert("idempotency-key", HeaderValue::from_static(request));
        let gone = json!({ "confirmEmail": "carol@example.com" });
        let gone = app.api_json_proved(Method::DELETE, "/api/v1/users/me", Some(gone), headers).await;
        assert_eq!(gone.status, StatusCode::OK, "{}", gone.body);

        let events = log(&app, "alice", "").await;

        assert_eq!(
            told(&events),
            [
                "Bob Example: item_created",
                "Bob Example: share_created",
                "Bob Example: team_member_removed",
                "Bob Example: vault_ownership_transferred",
                "Carol Example: account_deleted",
                "Carol Example: item_created",
                "Carol Example: share_created",
                "Carol Example: vault_ownership_transferred",
                "nobody: share_access_success",
                "nobody: share_access_success",
            ]
        );
        assert_eq!(told(&log(&app, "alice", "actorUserId=bob").await).len(), 4 + 1);
        // The address is not the business of the Team any more.
        assert!(!json!(events).to_string().contains("bob@example.com"));
        assert_eq!(told(&log(&app, "bob", "").await), ["Bob Example: recovery_key_setup"]);
    })
    .await;
}

#[tokio::test]
async fn whoever_is_removed_is_named_in_the_log() {
    with_api_test_app("audit_trail_removed", |app| async move {
        seed(&app.pool).await;
        send(
            &app,
            "alice",
            Method::DELETE,
            "teams/team/members/bob",
            None,
        )
        .await;
        let events = log(&app, "alice", "actionGroup=team").await;
        assert_eq!(told(&events), ["Alice: team_member_removed"]);
        assert_eq!(events[0]["metadata"]["name"], "Bob Example");
    })
    .await;
}

/// Otherwise somebody could rewrite the log by taking another name.
#[tokio::test]
async fn an_entry_keeps_the_name_that_somebody_had() {
    with_api_test_app("audit_trail_names", |app| async move {
        seed(&app.pool).await;
        let carol = "teams/team/members/carol";
        send(&app, "alice", Method::DELETE, carol, None).await;
        query("UPDATE \"user\" SET name = 'Bob Example' WHERE id = 'alice'")
            .execute(&app.pool)
            .await
            .unwrap();
        let events = log(&app, "alice", "actionGroup=team").await;
        assert_eq!(told(&events), ["Alice: team_member_removed"]);
    })
    .await;
}

/// Neither the address nor the later name of somebody who has left is the business of the Team.
#[tokio::test]
async fn the_log_has_no_address_and_no_later_name_of_whoever_has_left() {
    let without_mail = |state| {
        crate::test_support::with_test_config(state, &[("BITTERY_ENABLE_DEV_AUTH_STUBS", "false")])
    };
    with_api_test_app_state("audit_trail_left", without_mail, |app| async move {
        seed(&app.pool).await;
        make_link(&app, "bob", "router", TOKEN).await;
        open_link(&app, TOKEN).await;
        let changed = json!({
            "newEmail": "private-bob@example.com", "srpSalt": "aa", "srpVerifier": "bb",
            "encryptedPrivateKey": "private", "encryptedVaultKeys": [],
            "kdfParams": crate::test_support::current_kdf_params()
        });
        let path = "users/me/email-changes";
        send(&app, "bob", Method::POST, path, Some(changed)).await;
        let bob = "teams/team/members/bob";
        send(&app, "alice", Method::DELETE, bob, None).await;
        query("UPDATE \"user\" SET name = 'Later Name' WHERE id = 'bob'")
            .execute(&app.pool)
            .await
            .unwrap();
        let events = json!(log(&app, "alice", "").await).to_string();
        assert!(!events.contains("private-bob@example.com"), "{events}");
        assert!(!events.contains("Later Name"), "{events}");
        assert!(
            events.contains("\"createdByName\":\"Bob Example\""),
            "{events}"
        );
    })
    .await;
}

/// A Vault can come into the Team with links that were opened before.
#[tokio::test]
async fn what_happened_before_a_vault_came_into_the_team_stays_hidden() {
    with_api_test_app("audit_trail_before", |app| async move {
        seed(&app.pool).await;
        seed_vault(&app.pool, "doras_vault", "Dora", "personal", "dora", None).await;
        seed_vault_key(&app.pool, "dora", "doras_vault", "dora", "wrapped", "owner").await;
        seed_item(
            &app.pool,
            "diary",
            "doras_vault",
            "login",
            "data",
            "iv",
            "dora",
        )
        .await;
        make_link(&app, "dora", "diary", TOKEN).await;
        open_link(&app, TOKEN).await;
        let invited = json!({ "email": "dora@example.com" });
        let invited = send(
            &app,
            "alice",
            Method::POST,
            "teams/team/invitations",
            Some(invited),
        )
        .await;
        let link = json!({ "token": invited.invitation_token() });
        send(
            &app,
            "dora",
            Method::POST,
            "public/team-invitations/accept",
            Some(link),
        )
        .await;
        let shared = json!({ "targetType": "team" });
        send(
            &app,
            "dora",
            Method::POST,
            "vaults/doras_vault/type-conversions",
            Some(shared),
        )
        .await;
        assert_eq!(
            told(&log(&app, "alice", "actorUserId=dora").await),
            ["Dora: team_member_joined", "Dora: vault_updated"]
        );

        open_link(&app, TOKEN).await;

        assert_eq!(log(&app, "alice", "actionGroup=share").await.len(), 1);
    })
    .await;
}

#[tokio::test]
async fn the_log_has_every_change_of_an_item_its_files_and_the_team() {
    let size = bittery_crypto_core::attachment_blob::sealed_attachment_length(4).unwrap();
    let storage = Arc::new(RecordingObjectStorage::succeeding_with_object_size(
        size.try_into().unwrap(),
    ));
    with_api_test_app_state(
        "audit_trail_everything",
        |state| state.with_object_storage(storage),
        |app| async move {
            seed(&app.pool).await;
            send(&app, "bob", Method::PATCH, "items/router", Some(edit(1))).await;
            send(&app, "bob", Method::PATCH, "items/router", Some(edit(2))).await;
            send(&app, "carol", Method::PATCH, "items/router", Some(edit(3))).await;

            let upload = json!({ "vaultId": "shared", "vaultKeyVersion": 1, "contentType": "application/octet-stream", "fileSize": 4 });
            let grant = send(&app, "bob", Method::POST, "items/router/attachment-uploads", Some(upload)).await.body;
            let file = json!({
                "vaultId": "shared", "vaultKeyVersion": 1, "attachmentId": grant["attachmentId"], "storageKey": grant["key"], "fileSize": 4,
                "encryptedAttachmentKey": "key", "attachmentKeyIv": "iv", "attachmentKeyAlgorithm": "AES-GCM-AAD-V1", "envelopeVersion": 1,
                "encryptedName": "name", "encryptionIv": "iv", "encryptionAlgorithm": "AES-GCM-AAD-V1",
                "encryptedContentType": "type", "encryptedContentTypeIv": "iv"
            });
            send(&app, "bob", Method::POST, "items/router/attachments", Some(file)).await;
            let path = format!("attachments/{}", grant["attachmentId"].as_str().unwrap());
            let name = json!({ "vaultId": "shared", "vaultKeyVersion": 1, "encryptedName": "other", "encryptionIv": "iv", "encryptionAlgorithm": "AES-GCM-AAD-V1" });
            send(&app, "bob", Method::PATCH, &path, Some(name)).await;
            // Whoever may change an Item may delete its files, also those of others.
            send(&app, "carol", Method::DELETE, &path, None).await;

            assert_eq!(
                told(&log(&app, "alice", "actionGroup=item").await),
                [
                    "Bob Example: item_file_added",
                    "Bob Example: item_file_renamed",
                    "Bob Example: item_updated",
                    "Carol Example: item_file_deleted",
                    "Carol Example: item_updated",
                ]
            );

            let invited = json!({ "email": "New@example.com" });
            let invited = send(&app, "alice", Method::POST, "teams/team/invitations", Some(invited)).await;
            let invitation = format!("teams/team/invitations/{}", invited.body["invitationId"].as_str().unwrap());
            send(&app, "alice", Method::POST, &format!("{invitation}/resend"), None).await;
            send(&app, "alice", Method::DELETE, &invitation, None).await;
            send(&app, "alice", Method::PATCH, "teams/team", Some(json!({ "name": "New name" }))).await;
            let headers = authenticated_json_headers(&app.issue_session("alice").await.token);
            let picture = app.api_bytes(Method::PUT, "/api/v1/teams/team/image", PNG.to_vec(), headers).await;
            assert_eq!(picture.status, StatusCode::OK, "{}", picture.body);
            send(&app, "alice", Method::DELETE, "teams/team/image", None).await;

            let team = log(&app, "alice", "actionGroup=team").await;
            assert_eq!(
                told(&team),
                [
                    "Alice: team_invitation_cancelled",
                    "Alice: team_invitation_resent",
                    "Alice: team_invitation_sent",
                    "Alice: team_picture_changed",
                    "Alice: team_picture_changed",
                    "Alice: team_renamed",
                ]
            );
            for event in &team {
                let details = &event["metadata"];
                match event["action"].as_str().unwrap() {
                    "team_renamed" => assert_eq!(details["name"], "New name"),
                    "team_picture_changed" => {}
                    _ => assert_eq!(details["email"], "new@example.com"),
                }
            }

            for open in [false, false, true] {
                send(&app, "alice", Method::PUT, "door/share-links", Some(json!({ "open": open }))).await;
            }
            assert_eq!(
                told(&log(&app, "alice", "actionGroup=share").await),
                ["Alice: share_links_closed", "Alice: share_links_opened"]
            );
        },
    )
    .await;
}

/// One entry stands for an hour of edits, and the next hour has its own.
#[tokio::test]
async fn edits_of_an_item_are_one_entry_for_an_hour() {
    with_api_test_app("audit_trail_edits", |app| async move {
        seed(&app.pool).await;
        for version in 1..4 {
            send(
                &app,
                "bob",
                Method::PATCH,
                "items/router",
                Some(edit(version)),
            )
            .await;
        }
        assert_eq!(log(&app, "alice", "actionGroup=item").await.len(), 1);
        query("UPDATE audit_log SET created_at = created_at - interval '61 minutes'")
            .execute(&app.pool)
            .await
            .unwrap();
        send(&app, "bob", Method::PATCH, "items/router", Some(edit(4))).await;
        assert_eq!(log(&app, "alice", "actionGroup=item").await.len(), 2);
    })
    .await;
}
