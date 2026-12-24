//! Who lost access to a Vault, and since when an Item is in it, through the routes.
use axum::http::{Method, StatusCode};
use serde_json::{json, Value};
use sqlx::query;

use crate::{
    jobs::sql::cleanup_former_members,
    test_support::{
        assign_user_to_team, authenticated_json_headers, seed_item, seed_team, seed_user,
        seed_vault, seed_vault_key, with_api_test_app, ApiTestApp,
    },
};

const BOB: &str = "/api/v1/vaults/shared_vault/members/bob";
const HIDE: &str = "/api/v1/vaults/shared_vault/former-members/bob";

/// Alice owns the Team and the Vault, Adam manages the Vault too, Bob and Mia are only in it. Bob has
/// `other_vault` for himself.
async fn seed(app: &ApiTestApp) {
    for user in ["alice", "adam", "bob", "mia"] {
        seed_user(&app.pool, user, user, &format!("{user}@example.com")).await;
    }
    seed_team(&app.pool, "team", "Team", "alice", "organization").await;
    seed_vault(
        &app.pool,
        "shared_vault",
        "Shared",
        "team",
        "alice",
        Some("team"),
    )
    .await;
    seed_vault(&app.pool, "other_vault", "Other", "personal", "alice", None).await;
    seed_vault_key(&app.pool, "other", "other_vault", "alice", "key", "owner").await;
    for (user, team_role, role) in [
        ("alice", "owner", "owner"),
        ("adam", "member", "admin"),
        ("bob", "member", "member"),
        ("mia", "member", "member"),
    ] {
        assign_user_to_team(&app.pool, user, "team", team_role).await;
        seed_vault_key(&app.pool, user, "shared_vault", user, "key", role).await;
    }
}

async fn send(
    app: &ApiTestApp,
    user: &str,
    method: Method,
    path: &str,
    body: Option<Value>,
    extra: &[(&'static str, &str)],
) -> (StatusCode, Value) {
    let session = app.issue_session(user).await;
    let mut headers = authenticated_json_headers(&session.token);
    for (name, value) in extra {
        headers.insert(*name, value.parse().unwrap());
    }
    let answer = app.api_json(method, path, body, headers).await;
    answer.assert_contract_status();
    (answer.status, answer.body)
}

async fn bootstrap(app: &ApiTestApp, user: &str, phase: &str) -> Vec<Value> {
    let path = format!("/api/v1/sync/bootstrap?phase={phase}");
    let (_, page) = send(app, user, Method::GET, &path, None, &[]).await;
    page[phase].as_array().unwrap().clone()
}

/// The former members of the shared Vault, as this User reads them.
async fn former(app: &ApiTestApp, user: &str) -> Vec<Value> {
    let vaults = bootstrap(app, user, "vaults").await;
    let shared = vaults.iter().find(|vault| vault["id"] == "shared_vault");
    shared.unwrap()["formerMembers"].as_array().unwrap().clone()
}

async fn events(app: &ApiTestApp) -> usize {
    let (_, page) = send(app, "alice", Method::GET, "/api/v1/sync/changes", None, &[]).await;
    page["events"].as_array().unwrap().len()
}

#[tokio::test]
async fn whoever_manages_a_vault_sees_who_lost_access_however_it_ended() {
    let request = ("idempotency-key", "018f05c4-7b6a-4a89-9237-2e612fa96c12");
    let team = "/api/v1/teams/team/members/bob";
    for (actor, path, account_stays) in [
        ("adam", BOB, true),
        ("alice", team, true),
        ("bob", team, true),
        ("bob", "/api/v1/users/me", false),
    ] {
        with_api_test_app("former_members", |app| async move {
            seed(&app).await;
            assert!(former(&app, "alice").await.is_empty());
            let body = (!account_stays).then(|| json!({ "confirmEmail": "bob@example.com" }));

            let ended = send(&app, actor, Method::DELETE, path, body, &[request]).await;

            assert_eq!(ended.0, StatusCode::OK, "{path}: {}", ended.1);
            // A later name does not change what the others knew him by.
            query("UPDATE \"user\" SET name = 'Robert' WHERE id = 'bob'")
                .execute(&app.pool)
                .await
                .unwrap();
            let seen = former(&app, "alice").await;
            assert_eq!(seen.len(), 1, "{path}");
            assert_eq!(seen[0]["userId"], "bob");
            assert_eq!(seen[0]["name"], "bob");
            assert_eq!(former(&app, "adam").await, seen);
            assert!(former(&app, "mia").await.is_empty());
        })
        .await;
    }
}

#[tokio::test]
async fn somebody_who_joins_the_vault_again_is_taken_off() {
    with_api_test_app("former_member_returns", |app| async move {
        seed(&app).await;
        send(&app, "alice", Method::DELETE, BOB, None, &[]).await;
        assert_eq!(former(&app, "alice").await.len(), 1);

        let key = json!({ "role": "member", "encryptedVaultKey": "new", "vaultKeyVersion": 1 });
        let added = send(&app, "alice", Method::PUT, BOB, Some(key), &[]).await;
        assert_eq!(added.0, StatusCode::OK, "{}", added.1);
        assert!(former(&app, "alice").await.is_empty());

        // The same with the key of an Invitation.
        let team = "/api/v1/teams/team/members/bob";
        send(&app, "alice", Method::DELETE, team, None, &[]).await;
        assert_eq!(former(&app, "alice").await.len(), 1);
        let invitation = json!({
            "email": "bob@example.com",
            "pendingVaultKeys": [{ "vaultId": "shared_vault", "encryptedVaultKey": "new", "vaultKeyVersion": 1 }]
        });
        let path = "/api/v1/teams/team/invitations";
        let (_, invitation) = send(&app, "alice", Method::POST, path, Some(invitation), &[]).await;
        let id = invitation["invitationId"].as_str().unwrap();
        let path = format!("/api/v1/users/me/team-invitations/{id}/accept");
        let joined = send(&app, "bob", Method::POST, &path, None, &[]).await;
        assert_eq!(joined.0, StatusCode::OK, "{}", joined.1);
        assert!(former(&app, "alice").await.is_empty());
    })
    .await;
}

#[tokio::test]
async fn hiding_a_former_member_counts_for_everybody_who_manages_the_vault() {
    with_api_test_app("former_member_hidden", |app| async move {
        seed(&app).await;
        send(&app, "alice", Method::DELETE, BOB, None, &[]).await;
        for user in ["mia", "bob"] {
            let refused = send(&app, user, Method::DELETE, HIDE, None, &[]).await;
            assert_eq!(refused.0, StatusCode::FORBIDDEN, "{user}");
        }
        assert_eq!(former(&app, "alice").await.len(), 1);
        let before = events(&app).await;

        // Twice, because two people may press it.
        for _ in 0..2 {
            let hidden = send(&app, "adam", Method::DELETE, HIDE, None, &[]).await;
            assert_eq!(hidden.0, StatusCode::OK, "{}", hidden.1);
            assert!(former(&app, "alice").await.is_empty());
        }
        assert_eq!(events(&app).await, before + 1);
    })
    .await;
}

#[tokio::test]
async fn an_item_says_since_when_it_is_in_its_vault() {
    with_api_test_app("item_in_vault_since", |app| async move {
        seed(&app).await;
        seed_item(
            &app.pool,
            "seen_item",
            "shared_vault",
            "login",
            "a",
            "iv",
            "alice",
        )
        .await;
        seed_item(
            &app.pool,
            "moved_item",
            "other_vault",
            "login",
            "b",
            "iv",
            "alice",
        )
        .await;
        let since = async |id: &str| {
            let items = bootstrap(&app, "alice", "items").await;
            let item = items.iter().find(|item| item["id"] == id).unwrap();
            // Another Vault says nothing about when the Item was made.
            (
                item["inVaultSince"].as_str().unwrap().to_owned(),
                item["createdAt"].clone(),
            )
        };
        let made = since("moved_item").await;
        send(&app, "alice", Method::DELETE, BOB, None, &[]).await;
        let ended = former(&app, "alice").await[0]["accessEndedAt"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(since("seen_item").await.0 < ended);

        let body = json!({
            "sourceVaultId": "other_vault", "targetVaultId": "shared_vault",
            "targetVaultKeyVersion": 1, "encryptedData": "moved", "encryptionIv": "iv",
            "encryptionAlgorithm": "AES-GCM-AAD-V1", "attachments": []
        });
        let extra = [("idempotency-key", "move_item"), ("if-match", "\"1\"")];
        let path = "/api/v1/items/moved_item/moves";
        let moved = send(&app, "alice", Method::POST, path, Some(body), &extra).await;
        assert_eq!(moved.1["result"]["status"], "applied", "{}", moved.1);

        let after = since("moved_item").await;
        assert!(
            made.0 < ended && ended < after.0,
            "{made:?} {ended} {after:?}"
        );
        assert_eq!(after.1, made.1);
    })
    .await;
}

#[tokio::test]
async fn the_name_of_a_deleted_account_is_forgotten_after_a_year() {
    with_api_test_app("former_member_year", |app| async move {
        seed(&app).await;
        query("INSERT INTO vault_former_member (vault_id, user_id, name, access_ended_at) SELECT 'shared_vault', id, id, now() - make_interval(days => days) FROM (VALUES ('deleted_old', 366), ('deleted_new', 364), ('mia', 366)) AS former (id, days)")
            .execute(&app.pool)
            .await
            .unwrap();
        let before = events(&app).await;

        assert_eq!(cleanup_former_members(&app.pool).await.unwrap(), 1);

        let left = former(&app, "alice").await;
        let left: Vec<&Value> = left.iter().map(|member| &member["userId"]).collect();
        assert_eq!(left, ["deleted_new", "mia"]);
        assert_eq!(events(&app).await, before + 1);
    })
    .await;
}
