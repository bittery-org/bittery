//! Losing access, through the routes: leaving a Team, removal from a Team or a Vault.
use axum::http::{Method, StatusCode};
use serde_json::{json, Value};
use sqlx::{query, query_as, query_scalar, PgPool};

use crate::test_support::{
    assign_user_to_team, authenticated_json_headers, overtaken_by, seed_item, seed_team, seed_user,
    seed_vault, seed_vault_key, with_api_test_app, ApiTestApp, ApiTestResponse,
};

/// Alice owns the Team, Adam administers it, Bob and Carol are Members. Bob owns `shared`, where
/// Carol only reads, and `own`, where nobody else is. Adam is in neither of them.
async fn seed(pool: &PgPool) {
    for user in ["alice", "adam", "bob", "carol"] {
        seed_user(pool, user, user, &format!("{user}@example.com")).await;
    }
    seed_team(pool, "team", "Team", "alice", "family", "family", "active").await;
    for (user, role) in [
        ("alice", "owner"),
        ("adam", "admin"),
        ("bob", "member"),
        ("carol", "member"),
    ] {
        assign_user_to_team(pool, user, "team", role).await;
    }
    for (vault, user, role) in [
        ("shared", "bob", "owner"),
        ("shared", "carol", "read-only"),
        ("own", "bob", "owner"),
        ("managed", "alice", "owner"),
        ("managed", "adam", "admin"),
        ("managed", "bob", "member"),
        ("managed", "carol", "read-only"),
    ] {
        if role == "owner" {
            seed_vault(pool, vault, vault, "team", user, Some("team")).await;
            seed_item(
                pool,
                &format!("item-{vault}"),
                vault,
                "login",
                "data",
                "iv",
                user,
            )
            .await;
        }
        seed_vault_key(
            pool,
            &format!("{vault}-{user}"),
            vault,
            user,
            "wrapped",
            role,
        )
        .await;
    }
}

async fn send(app: &ApiTestApp, user: &str, method: Method, path: &str) -> ApiTestResponse {
    let session = app.issue_session(user).await;
    let headers = authenticated_json_headers(&session.token);
    let answer = app.api_json(method, path, None, headers).await;
    answer.assert_contract_status();
    answer
}

async fn remove_from_team(app: &ApiTestApp, actor: &str, user: &str) -> ApiTestResponse {
    let path = format!("/api/v1/teams/team/members/{user}");
    send(app, actor, Method::DELETE, &path).await
}

async fn remove_from_vault(app: &ApiTestApp, actor: &str, user: &str) -> ApiTestResponse {
    let path = format!("/api/v1/vaults/managed/members/{user}");
    send(app, actor, Method::DELETE, &path).await
}

/// Vault, Team, whether a new key is due, and its members with their roles.
async fn vaults(pool: &PgPool) -> Vec<(String, Option<String>, bool, String)> {
    query_as("SELECT v.id, v.team_id, v.key_rotation_due, string_agg(vk.user_id || ':' || vk.role, ' ' ORDER BY vk.user_id) FROM vault v JOIN vault_key vk ON vk.vault_id = v.id GROUP BY v.id ORDER BY v.id")
        .fetch_all(pool)
        .await
        .unwrap()
}

fn vault(
    id: &str,
    team: Option<&str>,
    due: bool,
    members: &str,
) -> (String, Option<String>, bool, String) {
    (
        id.to_owned(),
        team.map(str::to_owned),
        due,
        members.to_owned(),
    )
}

/// Leaving and removal have the same effect, whatever Vaults the Member has.
#[tokio::test]
async fn a_departure_ends_all_access_at_once() {
    for actor in ["bob", "adam", "alice"] {
        with_api_test_app("departure_effect", |app| async move {
            seed(&app.pool).await;
            let bob = app.issue_session("bob").await;
            let before = authenticated_json_headers(&bob.token);

            let answer = remove_from_team(&app, actor, "bob").await;

            assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
            assert_eq!(answer.body, json!({ "sharedVaultIds": ["managed", "shared"] }));
            assert_eq!(
                vaults(&app.pool).await,
                [
                    vault("managed", Some("team"), true, "adam:admin alice:owner carol:read-only"),
                    vault("own", None, false, "bob:owner"),
                    vault("shared", Some("team"), true, "carol:owner"),
                ]
            );
            let ended = app
                .api_json(Method::GET, "/api/v1/vaults", None, before)
                .await;
            assert_eq!(ended.status, StatusCode::UNAUTHORIZED);
            // A new sign-in shows only what is Bob's own.
            let boot = send(&app, "bob", Method::GET, "/api/v1/sync/bootstrap?phase=items").await;
            let items = boot.body["items"].as_array().unwrap();
            assert_eq!(items.len(), 1, "{}", boot.body);
            assert_eq!(items[0]["id"], "item-own");
            for path in [
                "/api/v1/vaults/shared/items",
                "/api/v1/vaults/managed/members",
                "/api/v1/items/item-managed",
                "/api/v1/teams/team/members",
            ] {
                let refused = send(&app, "bob", Method::GET, path).await;
                assert_eq!(refused.status, StatusCode::FORBIDDEN, "{path}");
            }
            let team_type: String = query_scalar("SELECT t.type::text FROM team t JOIN \"user\" u ON u.team_id = t.id WHERE u.id = 'bob' AND u.role = 'owner'")
                .fetch_one(&app.pool)
                .await
                .unwrap();
            assert_eq!(team_type, "personal");
        })
        .await;
    }
}

#[tokio::test]
async fn only_the_right_people_end_a_team_membership() {
    with_api_test_app("departure_roles", |app| async move {
        seed(&app.pool).await;
        let before = vaults(&app.pool).await;
        for (actor, user, expected) in [
            ("bob", "carol", StatusCode::FORBIDDEN),
            ("adam", "alice", StatusCode::FORBIDDEN),
            ("alice", "alice", StatusCode::FORBIDDEN),
            ("alice", "nobody", StatusCode::NOT_FOUND),
        ] {
            let answer = remove_from_team(&app, actor, user).await;
            assert_eq!(answer.status, expected, "{actor} removes {user}");
        }
        query("UPDATE team SET billing_status = 'past_due'")
            .execute(&app.pool)
            .await
            .unwrap();
        assert_eq!(vaults(&app.pool).await, before);
        // Nobody has to stay because somebody else did not pay.
        let left = remove_from_team(&app, "bob", "bob").await;
        assert_eq!(left.status, StatusCode::OK);
        let personal: String = query_scalar("SELECT team_id FROM \"user\" WHERE id = 'bob'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        let path = format!("/api/v1/teams/{personal}/members/bob");
        let own = send(&app, "bob", Method::DELETE, &path).await;
        assert_eq!(own.status, StatusCode::BAD_REQUEST);
    })
    .await;
}

#[tokio::test]
async fn a_removal_from_a_vault_ends_access_to_that_vault() {
    with_api_test_app("vault_member_removal", |app| async move {
        seed(&app.pool).await;
        for (actor, user, expected) in [
            ("bob", "carol", StatusCode::FORBIDDEN),
            ("adam", "alice", StatusCode::FORBIDDEN),
            ("adam", "adam", StatusCode::BAD_REQUEST),
            ("alice", "nobody", StatusCode::NOT_FOUND),
        ] {
            let answer = remove_from_vault(&app, actor, user).await;
            assert_eq!(answer.status, expected, "{actor} removes {user}");
        }

        let answer = remove_from_vault(&app, "adam", "bob").await;

        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        assert_eq!(
            vaults(&app.pool).await[0],
            vault(
                "managed",
                Some("team"),
                true,
                "adam:admin alice:owner carol:read-only"
            ),
        );
        let refused = send(&app, "bob", Method::GET, "/api/v1/vaults/managed/items").await;
        assert_eq!(refused.status, StatusCode::FORBIDDEN);
        let changes = send(&app, "bob", Method::GET, "/api/v1/sync/changes").await;
        let types: Vec<&Value> = changes.body["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|event| &event["type"])
            .collect();
        assert_eq!(types, ["vault_access_revoked"]);
        let boot = send(
            &app,
            "carol",
            Method::GET,
            "/api/v1/sync/bootstrap?phase=vaults",
        )
        .await;
        let due: Vec<(&Value, &Value)> = boot.body["vaults"]
            .as_array()
            .unwrap()
            .iter()
            .map(|vault| (&vault["id"], &vault["keyRotationDue"]))
            .collect();
        assert_eq!(
            due,
            [
                (&json!("managed"), &json!(true)),
                (&json!("shared"), &json!(false))
            ]
        );
        assert_eq!(boot.body["vaults"][0]["keyVersion"], 1);
    })
    .await;
}

/// Each change commits while the request already waits for its turn.
#[tokio::test]
async fn a_removal_uses_the_roles_and_vaults_at_its_turn() {
    for (path, change, expected) in [
        (
            "/api/v1/teams/team/members/bob",
            "UPDATE \"user\" SET role = 'member' WHERE id = 'adam'",
            StatusCode::FORBIDDEN,
        ),
        (
            "/api/v1/vaults/managed/members/bob",
            "UPDATE vault_key SET role = 'member' WHERE user_id = 'adam'",
            StatusCode::FORBIDDEN,
        ),
        // Bob shares his Vault right before he is removed. It must stay with Alice.
        (
            "/api/v1/teams/team/members/bob",
            "INSERT INTO vault_key (id, vault_id, user_id, encrypted_vault_key, role) VALUES ('late', 'own', 'alice', 'wrapped', 'member')",
            StatusCode::OK,
        ),
    ] {
        with_api_test_app("departure_order", |app| async move {
            seed(&app.pool).await;

            let answer =
                overtaken_by(&app.pool, change, send(&app, "adam", Method::DELETE, path)).await;

            assert_eq!(answer.status, expected, "{path} after {change}");
            if expected == StatusCode::OK {
                assert_eq!(
                    vaults(&app.pool).await[1],
                    vault("own", Some("team"), true, "alice:owner")
                );
            }
        })
        .await;
    }
}

#[tokio::test]
async fn a_departed_admin_leaves_no_open_invitation_behind() {
    with_api_test_app("departure_invitations", |app| async move {
        seed(&app.pool).await;
        for (id, inviter, status) in [
            ("from-adam", "adam", "pending"),
            ("used", "adam", "accepted"),
            ("from-alice", "alice", "pending"),
        ] {
            query("INSERT INTO team_invitation (id, team_id, email, role, invited_by_id, token_hash, status, expires_at) VALUES ($1, 'team', $1 || '@example.com', 'admin', $2, $1, $3::invitation_status, now() + interval '7 days')")
                .bind(id)
                .bind(inviter)
                .bind(status)
                .execute(&app.pool)
                .await
                .unwrap();
        }

        let answer = remove_from_team(&app, "alice", "adam").await;

        assert_eq!(answer.status, StatusCode::OK);
        let left: Vec<String> = query_scalar("SELECT id FROM team_invitation ORDER BY id")
            .fetch_all(&app.pool)
            .await
            .unwrap();
        assert_eq!(left, ["from-alice", "used"]);
    })
    .await;
}

/// An admin who is just being removed must not get an Invitation through behind the removal.
#[tokio::test]
async fn an_invitation_uses_the_role_at_its_turn() {
    with_api_test_app("invitation_order", |app| async move {
        seed(&app.pool).await;
        let session = app.issue_session("adam").await;
        let request = app.api_json(
            Method::POST,
            "/api/v1/teams/team/invitations",
            Some(json!({ "email": "second@example.com", "role": "admin" })),
            authenticated_json_headers(&session.token),
        );

        let answer = overtaken_by(
            &app.pool,
            "UPDATE \"user\" SET role = 'member' WHERE id = 'adam'",
            request,
        )
        .await;

        assert_eq!(answer.status, StatusCode::FORBIDDEN, "{}", answer.body);
    })
    .await;
}

#[tokio::test]
async fn nobody_can_be_invited_as_a_second_team_owner() {
    with_api_test_app("invitation_owner_role", |app| async move {
        seed(&app.pool).await;
        for inviter in ["adam", "alice"] {
            let session = app.issue_session(inviter).await;
            let answer = app
                .api_json(
                    Method::POST,
                    "/api/v1/teams/team/invitations",
                    Some(json!({ "email": "second@example.com", "role": "owner" })),
                    authenticated_json_headers(&session.token),
                )
                .await;
            answer.assert_contract_status();
            assert_eq!(answer.status, StatusCode::BAD_REQUEST, "{}", answer.body);
        }
    })
    .await;
}

async fn send_json(
    app: &ApiTestApp,
    user: &str,
    method: Method,
    path: &str,
    body: Value,
) -> ApiTestResponse {
    let session = app.issue_session(user).await;
    let headers = authenticated_json_headers(&session.token);
    let answer = app.api_json(method, path, Some(body), headers).await;
    answer.assert_contract_status();
    answer
}

async fn invite(pool: &PgPool, id: &str, inviter: &str, status: &str, keys: Option<&str>) {
    query("INSERT INTO team_invitation (id, team_id, email, role, invited_by_id, token_hash, status, pending_vault_keys, expires_at) VALUES ($1, 'team', $1 || '@example.com', 'admin', $2, $1, $3::invitation_status, $4, now() + interval '7 days')")
        .bind(id)
        .bind(inviter)
        .bind(status)
        .bind(keys)
        .execute(pool)
        .await
        .unwrap();
}

/// Taking access away works without a paid plan. Giving more access does not.
#[tokio::test]
async fn an_unpaid_plan_stops_nobody_from_taking_access_away() {
    with_api_test_app("departure_unpaid", |app| async move {
        seed(&app.pool).await;
        seed_user(&app.pool, "dave", "dave", "dave@example.com").await;
        assign_user_to_team(&app.pool, "dave", "team", "member").await;
        invite(&app.pool, "open", "alice", "pending", None).await;
        query("UPDATE team SET billing_status = 'past_due'")
            .execute(&app.pool)
            .await
            .unwrap();
        let members = "/api/v1/vaults/managed/members";
        let role = |role: &str| json!({ "role": role });
        for (method, path, body, expected) in [
            (
                Method::PATCH,
                format!("{members}/adam"),
                Some(role("member")),
                StatusCode::OK,
            ),
            (
                Method::PATCH,
                format!("{members}/adam"),
                Some(role("admin")),
                StatusCode::FORBIDDEN,
            ),
            (
                Method::PATCH,
                format!("{members}/carol"),
                Some(role("member")),
                StatusCode::FORBIDDEN,
            ),
            (
                Method::PUT,
                format!("{members}/dave"),
                Some(json!({ "role": "member", "encryptedVaultKey": "wrapped", "vaultKeyVersion": 1 })),
                StatusCode::FORBIDDEN,
            ),
            (
                Method::GET,
                "/api/v1/vaults/managed/available-team-members".into(),
                None,
                StatusCode::FORBIDDEN,
            ),
            (
                Method::DELETE,
                format!("{members}/carol"),
                None,
                StatusCode::OK,
            ),
            (
                Method::GET,
                "/api/v1/teams/team/invitations".into(),
                None,
                StatusCode::OK,
            ),
            (
                Method::POST,
                "/api/v1/teams/team/invitations/open/resend".into(),
                None,
                StatusCode::FORBIDDEN,
            ),
            (
                Method::DELETE,
                "/api/v1/teams/team/invitations/open".into(),
                None,
                StatusCode::OK,
            ),
            (
                Method::DELETE,
                "/api/v1/teams/team/members/bob".into(),
                None,
                StatusCode::OK,
            ),
        ] {
            let answer = match body {
                Some(body) => send_json(&app, "alice", method.clone(), &path, body).await,
                None => send(&app, "alice", method.clone(), &path).await,
            };
            assert_eq!(answer.status, expected, "{method} {path}: {}", answer.body);
        }
        assert_eq!(
            vaults(&app.pool).await[0],
            vault("managed", Some("team"), true, "adam:member alice:owner")
        );
    })
    .await;
}

#[tokio::test]
async fn a_handover_is_in_the_audit_log() {
    with_api_test_app("departure_handover", |app| async move {
        seed(&app.pool).await;

        remove_from_team(&app, "alice", "bob").await;

        let entries: Vec<(String, String, Value)> = query_as(
            "SELECT user_id, entity_id, metadata::jsonb FROM audit_log WHERE action = 'vault_ownership_transferred'",
        )
        .fetch_all(&app.pool)
        .await
        .unwrap();
        // Bob owned only this one of the Vaults that others keep using.
        assert_eq!(
            entries,
            [(
                "alice".to_owned(),
                "shared".to_owned(),
                json!({ "previousOwnerId": "bob", "newOwnerId": "carol" })
            )]
        );
    })
    .await;
}

/// Whoever resends an Invitation answers for it, so it goes when they go.
#[tokio::test]
async fn a_resent_invitation_belongs_to_the_person_who_resent_it() {
    with_api_test_app("departure_resend", |app| async move {
        seed(&app.pool).await;
        for (id, status, expected) in [
            ("open", "pending", StatusCode::OK),
            ("old", "expired", StatusCode::OK),
            ("used", "accepted", StatusCode::NOT_FOUND),
            ("refused", "declined", StatusCode::NOT_FOUND),
        ] {
            invite(&app.pool, id, "alice", status, None).await;
            let path = format!("/api/v1/teams/team/invitations/{id}/resend");
            let answer = send(&app, "adam", Method::POST, &path).await;
            assert_eq!(answer.status, expected, "{status}: {}", answer.body);
        }

        remove_from_team(&app, "alice", "adam").await;

        let left: Vec<(String, String)> =
            query_as("SELECT id, status::text FROM team_invitation ORDER BY id")
                .fetch_all(&app.pool)
                .await
                .unwrap();
        let entry = |id: &str, status: &str| (id.to_owned(), status.to_owned());
        assert_eq!(
            left,
            [entry("refused", "declined"), entry("used", "accepted")]
        );
    })
    .await;
}

/// The Vaults of an Invitation are given by its sender.
#[tokio::test]
async fn an_invitation_to_a_vault_is_resent_only_by_its_managers() {
    with_api_test_app("departure_resend_vaults", |app| async move {
        seed(&app.pool).await;
        let keys = |vault: &str| {
            format!(r#"[{{"vaultId":"{vault}","encryptedVaultKey":"key","vaultKeyVersion":1}}]"#)
        };
        invite(
            &app.pool,
            "both",
            "alice",
            "pending",
            Some(&keys("managed")),
        )
        .await;
        invite(&app.pool, "bobs", "bob", "pending", Some(&keys("shared"))).await;
        for (id, expected) in [("both", StatusCode::OK), ("bobs", StatusCode::FORBIDDEN)] {
            let path = format!("/api/v1/teams/team/invitations/{id}/resend");
            let answer = send(&app, "adam", Method::POST, &path).await;
            assert_eq!(answer.status, expected, "{id}: {}", answer.body);
        }
    })
    .await;
}
