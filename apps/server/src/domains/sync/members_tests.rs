//! Who is in a Vault, as every Member reads it with the next Sync.
use axum::http::{Method, StatusCode};
use serde_json::{json, Value};
use sqlx::query;

use crate::test_support::{
    assign_user_to_team, authenticated_json_headers, seed_team, seed_user, seed_vault,
    seed_vault_key, with_api_test_app_state, with_test_config, ApiTestApp, ApiTestResponse,
};

const BOOTSTRAP: &str = "/api/v1/sync/bootstrap?phase=vaults";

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
    let answer = app.api_json(method, path, body, headers).await;
    answer.assert_contract_status();
    assert_eq!(answer.status, StatusCode::OK, "{path}: {}", answer.body);
    answer
}

/// The members of the only Vault that this User is in, as `name <email> role`.
async fn members(app: &ApiTestApp, user: &str) -> Vec<String> {
    let page = send(app, user, Method::GET, BOOTSTRAP, None).await;
    let field = |member: &Value, name: &str| member[name].as_str().unwrap().to_owned();
    page.body["vaults"][0]["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|member| {
            let [name, email, role] = ["name", "email", "role"].map(|key| field(member, key));
            format!("{name} <{email}> {role}")
        })
        .collect()
}

#[tokio::test]
async fn every_member_hears_who_comes_and_goes_and_who_changed() {
    // Without mail, changing an email address needs no code.
    let without_mail =
        |state| with_test_config(state, &[("BITTERY_ENABLE_DEV_AUTH_STUBS", "false")]);
    with_api_test_app_state("vault_members_sync", without_mail, |app| async move {
        for user in ["alice", "mia", "rita"] {
            seed_user(&app.pool, user, user, &format!("{user}@example.com")).await;
        }
        seed_team(&app.pool, "team", "Team", "alice", "organization").await;
        seed_vault(&app.pool, "shared_vault", "Shared", "team", "alice", Some("team")).await;
        for (user, role) in [("alice", "owner"), ("mia", "member"), ("rita", "member")] {
            assign_user_to_team(&app.pool, user, "team", role).await;
        }
        for (user, role) in [("alice", "owner"), ("rita", "read-only")] {
            seed_vault_key(&app.pool, user, "shared_vault", user, "key", role).await;
        }
        query("INSERT INTO sync_event (id, event_type, entity_id, entity_type, vault_id, user_id, version) VALUES ('sync_before', 'vault_created', 'shared_vault', 'vault', 'shared_vault', 'alice', 1)")
            .execute(&app.pool)
            .await
            .unwrap();
        let start = "/api/v1/sync/bootstrap?phase=vaults";
        let start = send(&app, "rita", Method::GET, start, None).await;
        let mut cursor = start.body["syncCursor"]["id"].as_str().unwrap().to_owned();

        let mia = "/api/v1/vaults/shared_vault/members/mia";
        let key = json!({ "role": "member", "encryptedVaultKey": "for-mia", "vaultKeyVersion": 1 });
        let email = json!({
            "newEmail": "karla@example.com",
            "srpSalt": "aa", "srpVerifier": "bb", "encryptedPrivateKey": "private",
            "encryptedVaultKeys": [],
            "kdfParams": { "schemaVersion": 1, "algorithm": "pbkdf2-sha256", "iterations": 600000 }
        });
        for (actor, method, path, body, expected) in [
            ("alice", Method::PUT, mia, Some(key), Some("mia <mia@example.com> member")),
            (
                "alice",
                Method::PATCH,
                mia,
                Some(json!({ "role": "admin" })),
                Some("mia <mia@example.com> admin"),
            ),
            (
                "mia",
                Method::PATCH,
                "/api/v1/users/me",
                Some(json!({ "name": "Karla" })),
                Some("Karla <mia@example.com> admin"),
            ),
            (
                "mia",
                Method::POST,
                "/api/v1/users/me/email-changes",
                Some(email),
                Some("Karla <karla@example.com> admin"),
            ),
            ("mia", Method::DELETE, "/api/v1/teams/team/members/mia", None, None),
        ] {
            send(&app, actor, method, path, body).await;

            // Rita may only read, and hears of it all the same.
            let changes = format!("/api/v1/sync/changes?sinceId={cursor}");
            let changes = send(&app, "rita", Method::GET, &changes, None).await;
            let events = changes.body["events"].as_array().unwrap();
            assert_eq!(events.len(), 1, "{path}: {}", changes.body);
            assert_eq!(events[0]["vaultId"], "shared_vault");
            assert_ne!(events[0]["entityType"], "item");
            cursor = changes.body["cursor"]["id"].as_str().unwrap().to_owned();
            let mut everybody = vec![
                "alice <alice@example.com> owner".to_owned(),
                "rita <rita@example.com> read-only".to_owned(),
            ];
            everybody.extend(expected.map(str::to_owned));
            assert_eq!(members(&app, "rita").await, everybody, "{path}");
        }
    })
    .await;
}

/// A company in which everybody is in every Vault still gets all of it in one answer.
#[tokio::test]
async fn sixty_vaults_with_twenty_people_fit_into_one_page() {
    with_api_test_app_state("vault_members_size", |state| state, |app| async move {
        for statement in [
            "INSERT INTO \"user\" (id, name, email, srp_salt, srp_verifier, public_key, encrypted_private_key, kdf_algorithm, kdf_iterations, kdf_schema_version) SELECT 'user_' || lpad(n::text, 27, '0'), 'Person Number ' || n, 'person.number.' || n || '@company.example.com', 's', 'v', 'p', 'k', 'pbkdf2-sha256', 600000, 1 FROM generate_series(1, 20) n",
            "INSERT INTO vault (id, name, type, created_by_id) SELECT 'vault_' || lpad(n::text, 26, '0'), 'Customer ' || n, 'team', (SELECT min(id) FROM \"user\") FROM generate_series(1, 60) n",
            "INSERT INTO vault_key (id, vault_id, user_id, encrypted_vault_key, role) SELECT v.id || u.id, v.id, u.id, repeat('k', 700), 'member' FROM vault v CROSS JOIN \"user\" u",
        ] {
            query(statement).execute(&app.pool).await.unwrap();
        }

        let page = send(
            &app,
            &format!("user_{:0>27}", 1),
            Method::GET,
            BOOTSTRAP,
            None,
        )
        .await;

        assert_eq!(page.body["hasMore"], json!(false));
        let vaults = page.body["vaults"].as_array().unwrap();
        assert_eq!(vaults.len(), 60);
        assert!(vaults
            .iter()
            .all(|vault| vault["members"].as_array().unwrap().len() == 20));
        assert!(page.body_bytes < 300_000, "{} bytes", page.body_bytes);
    })
    .await;
}
