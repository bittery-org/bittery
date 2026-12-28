//! Joining a Team with an Account that exists already, through the routes.
use std::future::Future;

use axum::http::{header::CONTENT_TYPE, HeaderMap, HeaderValue, Method, StatusCode};
use serde_json::{json, Value};
use sqlx::{query, query_as, query_scalar, PgPool};

use crate::{
    db::events::{begin_sync_event_transaction, hash_token},
    test_support::{
        assign_user_to_team, authenticated_json_headers, seed_item, seed_team, seed_user,
        seed_vault, seed_vault_key, wait_for_advisory_waiters, with_api_test_app,
        with_api_test_app_state, with_test_config, ApiTestApp, ApiTestResponse,
    },
};

/// Alice owns the Team and Adam administers it. Alice owns the Vault `managed`. Bob is alone in his
/// personal Team, where `own` is a personal Vault and `lonely` one that he shared with nobody.
pub(in crate::domains::teams) async fn seed(pool: &PgPool) {
    for user in ["alice", "adam", "bob"] {
        seed_user(pool, user, user, &format!("{user}@example.com")).await;
    }
    seed_team(pool, "team", "Team", "alice", "organization").await;
    seed_team(pool, "bobs", "bob's Team", "bob", "personal").await;
    for (user, team, role) in [
        ("alice", "team", "owner"),
        ("adam", "team", "admin"),
        ("bob", "bobs", "owner"),
    ] {
        assign_user_to_team(pool, user, team, role).await;
    }
    for (vault, kind, user, team) in [
        ("managed", "team", "alice", Some("team")),
        ("own", "personal", "bob", None),
        ("lonely", "team", "bob", Some("bobs")),
    ] {
        seed_vault(pool, vault, vault, kind, user, team).await;
        seed_vault_key(pool, vault, vault, user, "wrapped", "owner").await;
        let item = format!("item-{vault}");
        seed_item(pool, &item, vault, "login", "data", "iv", user).await;
    }
}

pub(in crate::domains::teams) async fn send(
    app: &ApiTestApp,
    user: &str,
    method: Method,
    path: &str,
    body: Option<Value>,
) -> ApiTestResponse {
    let session = app.issue_session(user).await;
    let headers = authenticated_json_headers(&session.token);
    let answer = app.api_json(method, path, body, headers).await;
    answer.assert_contract_status();
    answer
}

async fn invite(app: &ApiTestApp, inviter: &str, email: &str) -> ApiTestResponse {
    let path = "/api/v1/teams/team/invitations";
    let body = json!({ "email": email });
    send(app, inviter, Method::POST, path, Some(body)).await
}

async fn accept_link(
    app: &ApiTestApp,
    user: &str,
    invitation: &ApiTestResponse,
) -> ApiTestResponse {
    let path = "/api/v1/public/team-invitations/accept";
    let body = json!({ "token": invitation.invitation_token() });
    send(app, user, Method::POST, path, Some(body)).await
}

/// What somebody without an Account does with the link.
async fn with_link(app: &ApiTestApp, step: &str, invitation: &ApiTestResponse) -> ApiTestResponse {
    let path = format!("/api/v1/public/team-invitations/{step}");
    let body = json!({ "token": invitation.invitation_token() });
    let json = HeaderValue::from_static("application/json");
    let headers = HeaderMap::from_iter([(CONTENT_TYPE, json)]);
    let answer = app.api_json(Method::POST, &path, Some(body), headers).await;
    answer.assert_contract_status();
    answer
}

pub(in crate::domains::teams) fn by_id(invitation: &ApiTestResponse) -> String {
    let id = invitation.body["invitationId"].as_str().unwrap();
    format!("/api/v1/users/me/team-invitations/{id}/accept")
}

pub(in crate::domains::teams) async fn accept(
    app: &ApiTestApp,
    user: &str,
    path: &str,
) -> ApiTestResponse {
    send(app, user, Method::POST, path, None).await
}

/// The Team of a User and their Role in it.
async fn team_of(pool: &PgPool, user: &str) -> (String, String) {
    query_as("SELECT team_id, role::text FROM \"user\" WHERE id = $1")
        .bind(user)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// Vault, type, Team and its members with their Roles.
async fn vaults(pool: &PgPool) -> Vec<(String, String, Option<String>, String)> {
    query_as("SELECT v.id, v.type::text, v.team_id, string_agg(vk.user_id || ':' || vk.role, ' ' ORDER BY vk.user_id) FROM vault v JOIN vault_key vk ON vk.vault_id = v.id GROUP BY v.id ORDER BY v.id")
        .fetch_all(pool)
        .await
        .unwrap()
}

fn vault(
    id: &str,
    kind: &str,
    team: Option<&str>,
    members: &str,
) -> (String, String, Option<String>, String) {
    let team = team.map(str::to_owned);
    (id.to_owned(), kind.to_owned(), team, members.to_owned())
}

#[tokio::test]
async fn somebody_with_an_account_joins_and_keeps_their_own_vaults() {
    with_api_test_app("join_keeps_vaults", |app| async move {
        seed(&app.pool).await;
        query("UPDATE team SET image_key = 'teams/bobs/picture' WHERE id = 'bobs'")
            .execute(&app.pool)
            .await
            .unwrap();
        // Another device of Bob was here before he joined.
        let boot = "/api/v1/sync/bootstrap?phase=vaults";
        query("INSERT INTO sync_event (id, event_type, entity_id, entity_type, vault_id, user_id) VALUES ('sync_before', 'vault_created', 'own', 'vault', 'own', 'bob')")
            .execute(&app.pool)
            .await
            .unwrap();
        let before = send(&app, "bob", Method::GET, boot, None).await;
        let place = before.body["syncCursor"]["id"].as_str().unwrap();
        let invitation = invite(&app, "alice", "Bob@Example.com").await;
        assert_eq!(invitation.status, StatusCode::OK, "{}", invitation.body);

        let joined = accept_link(&app, "bob", &invitation).await;

        assert_eq!(joined.status, StatusCode::OK, "{}", joined.body);
        assert_eq!(joined.body, json!({ "teamId": "team", "teamName": "Team" }));
        assert_eq!(
            team_of(&app.pool, "bob").await,
            ("team".into(), "member".into())
        );
        assert_eq!(
            vaults(&app.pool).await,
            [
                vault("lonely", "personal", None, "bob:owner"),
                vault("managed", "team", Some("team"), "alice:owner"),
                vault("own", "personal", None, "bob:owner"),
            ]
        );
        // Of the personal Team only the picture is left, and that is due for deletion.
        let teams: Vec<String> = query_scalar("SELECT id FROM team")
            .fetch_all(&app.pool)
            .await
            .unwrap();
        assert_eq!(teams, ["team"]);
        let unused: Vec<String> = query_scalar("SELECT object_key FROM stored_object_cleanup")
            .fetch_all(&app.pool)
            .await
            .unwrap();
        assert_eq!(unused, ["teams/bobs/picture"]);

        let items = send(&app, "bob", Method::GET, "/api/v1/sync/bootstrap?phase=items", None).await;
        let mut items: Vec<&str> = items.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["id"].as_str().unwrap())
            .collect();
        items.sort_unstable();
        assert_eq!(items, ["item-lonely", "item-own"]);
        let changes = send(
            &app,
            "bob",
            Method::GET,
            &format!("/api/v1/sync/changes?sinceId={place}"),
            None,
        )
        .await;
        let mut changes: Vec<(&str, &str)> = changes.body["events"]
            .as_array()
            .unwrap_or_else(|| panic!("{}", changes.body))
            .iter()
            .map(|event| {
                (
                    event["type"].as_str().unwrap(),
                    event["entityId"].as_str().unwrap(),
                )
            })
            .collect();
        changes.sort_unstable();
        assert_eq!(changes, [("vault_updated", "lonely")]);
        let logged: Vec<(String, String)> =
            query_as("SELECT user_id, entity_id FROM audit_log WHERE action = 'team_member_joined'")
                .fetch_all(&app.pool)
                .await
                .unwrap();
        assert_eq!(logged, [("bob".to_owned(), "team".to_owned())]);
    })
    .await;
}

/// A device that was offline sends its work after the User joined on another one.
#[tokio::test]
async fn work_that_waited_for_an_own_vault_is_accepted_after_joining() {
    with_api_test_app("join_pending_work", |app| async move {
        seed(&app.pool).await;
        let invitation = invite(&app, "alice", "bob@example.com").await;
        let joined = accept(&app, "bob", &by_id(&invitation)).await;
        assert_eq!(joined.status, StatusCode::OK, "{}", joined.body);
        let session = app.issue_session("bob").await;
        for (number, own) in ["own", "lonely"].into_iter().enumerate() {
            let mut headers = authenticated_json_headers(&session.token);
            let operation = HeaderValue::from_str(&format!("waited-{number}")).unwrap();
            headers.insert("idempotency-key", operation);

            let answer = app
                .api_json(
                    Method::PUT,
                    &format!("/api/v1/vaults/{own}/items/waited_item_{number}"),
                    Some(json!({
                        "category": "login", "vaultKeyVersion": 1, "encryptedData": "sealed",
                        "encryptionIv": "iv", "encryptionAlgorithm": "AES-GCM-AAD-V1"
                    })),
                    headers,
                )
                .await;

            assert_eq!(
                answer.body["result"]["status"], "applied",
                "{own}: {}",
                answer.body
            );
        }
    })
    .await;
}

/// Runs both requests so that the first one gets its turn first.
pub(in crate::domains::teams) async fn in_turn(
    pool: &PgPool,
    first: impl Future<Output = ApiTestResponse>,
    second: impl Future<Output = ApiTestResponse>,
) -> (ApiTestResponse, ApiTestResponse) {
    let ahead = begin_sync_event_transaction(pool).await.unwrap();
    let second = async {
        wait_for_advisory_waiters(pool, 1).await;
        second.await
    };
    let open = async {
        wait_for_advisory_waiters(pool, 2).await;
        ahead.commit().await.unwrap();
    };
    let (first, second, ()) = tokio::join!(first, second, open);
    (first, second)
}

#[tokio::test]
async fn two_invitations_accepted_at_once_lead_into_one_team() {
    with_api_test_app("join_two_at_once", |app| async move {
        seed(&app.pool).await;
        seed_user(&app.pool, "olga", "olga", "olga@example.com").await;
        seed_team(&app.pool, "other", "Other", "olga", "organization").await;
        assign_user_to_team(&app.pool, "olga", "other", "owner").await;
        let first = invite(&app, "alice", "bob@example.com").await;
        let second = send(
            &app,
            "olga",
            Method::POST,
            "/api/v1/teams/other/invitations",
            Some(json!({ "email": "bob@example.com" })),
        )
        .await;

        let (joined, refused) = in_turn(
            &app.pool,
            accept(&app, "bob", &by_id(&first)),
            accept(&app, "bob", &by_id(&second)),
        )
        .await;

        assert_eq!(joined.status, StatusCode::OK, "{}", joined.body);
        assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{}", refused.body);
        assert_eq!(team_of(&app.pool, "bob").await.0, "team");
        // The other one stays open for the time after the Team.
        let open: Vec<String> =
            query_scalar("SELECT team_id FROM team_invitation WHERE status = 'pending'")
                .fetch_all(&app.pool)
                .await
                .unwrap();
        assert_eq!(open, ["other"]);
    })
    .await;
}

#[tokio::test]
async fn an_invitation_accepted_twice_at_once_counts_once() {
    with_api_test_app("join_twice", |app| async move {
        seed(&app.pool).await;
        let invitation = invite(&app, "alice", "bob@example.com").await;

        let (joined, repeated) = in_turn(
            &app.pool,
            accept_link(&app, "bob", &invitation),
            accept(&app, "bob", &by_id(&invitation)),
        )
        .await;

        assert_eq!(joined.status, StatusCode::OK, "{}", joined.body);
        assert_eq!(repeated.status, StatusCode::NOT_FOUND, "{}", repeated.body);
        assert_eq!(team_of(&app.pool, "bob").await.0, "team");
    })
    .await;
}

#[tokio::test]
async fn accepting_and_the_removal_of_the_inviter_follow_each_other() {
    for removal_first in [true, false] {
        with_api_test_app("join_inviter_removed", |app| async move {
            seed(&app.pool).await;
            let before = vaults(&app.pool).await;
            let invitation = invite(&app, "adam", "bob@example.com").await;
            let path = by_id(&invitation);
            let accept = accept(&app, "bob", &path);
            let removal = send(
                &app,
                "alice",
                Method::DELETE,
                "/api/v1/teams/team/members/adam",
                None,
            );

            let (accepted, removed) = if removal_first {
                let (removed, accepted) = in_turn(&app.pool, removal, accept).await;
                (accepted, removed)
            } else {
                in_turn(&app.pool, accept, removal).await
            };

            assert_eq!(removed.status, StatusCode::OK, "{}", removed.body);
            assert_eq!(team_of(&app.pool, "adam").await.1, "owner");
            if removal_first {
                assert_eq!(accepted.status, StatusCode::NOT_FOUND, "{}", accepted.body);
                assert_eq!(team_of(&app.pool, "bob").await.0, "bobs");
                assert_eq!(vaults(&app.pool).await, before);
            } else {
                assert_eq!(accepted.status, StatusCode::OK, "{}", accepted.body);
                assert_eq!(team_of(&app.pool, "bob").await.0, "team");
            }
        })
        .await;
    }
}

#[tokio::test]
async fn an_invitation_is_either_withdrawn_or_accepted() {
    for withdrawn_first in [true, false] {
        with_api_test_app("join_withdrawn", |app| async move {
            seed(&app.pool).await;
            let invitation = invite(&app, "alice", "bob@example.com").await;
            let id = invitation.body["invitationId"].as_str().unwrap();
            let withdraw = format!("/api/v1/teams/team/invitations/{id}");
            let withdraw = send(&app, "alice", Method::DELETE, &withdraw, None);
            let path = by_id(&invitation);
            let accept = accept(&app, "bob", &path);

            let (first, second) = if withdrawn_first {
                in_turn(&app.pool, withdraw, accept).await
            } else {
                in_turn(&app.pool, accept, withdraw).await
            };

            assert_eq!(first.status, StatusCode::OK, "{}", first.body);
            assert_eq!(second.status, StatusCode::NOT_FOUND, "{}", second.body);
            let team = if withdrawn_first { "bobs" } else { "team" };
            assert_eq!(team_of(&app.pool, "bob").await.0, team);
        })
        .await;
    }
}

#[tokio::test]
async fn a_team_has_to_be_left_before_joining_another_one() {
    with_api_test_app("join_leave_first", |app| async move {
        seed(&app.pool).await;
        seed_user(&app.pool, "olga", "olga", "olga@example.com").await;
        seed_user(&app.pool, "mia", "mia", "mia@example.com").await;
        seed_team(&app.pool, "other", "Other", "olga", "organization").await;
        assign_user_to_team(&app.pool, "olga", "other", "owner").await;
        assign_user_to_team(&app.pool, "mia", "other", "member").await;

        // Nobody learns from an Invitation whether an address has an Account, or is in another Team.
        let invitation = invite(&app, "alice", "mia@example.com").await;
        let unknown = invite(&app, "alice", "nobody@example.com").await;
        let fields = |answer: &ApiTestResponse| {
            let body = answer.body.as_object().unwrap();
            (answer.status, body.keys().cloned().collect::<Vec<_>>())
        };
        let known = invite(&app, "alice", "bob@example.com").await;
        assert_eq!(fields(&invitation), fields(&unknown));
        assert_eq!(fields(&known), fields(&unknown));

        let refused = accept_link(&app, "mia", &invitation).await;
        assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{}", refused.body);
        assert_eq!(refused.body["detail"], "You already belong to a team");
        assert_eq!(team_of(&app.pool, "mia").await.0, "other");

        let left = send(
            &app,
            "mia",
            Method::DELETE,
            "/api/v1/teams/other/members/mia",
            None,
        )
        .await;
        assert_eq!(left.status, StatusCode::OK, "{}", left.body);
        let joined = accept_link(&app, "mia", &invitation).await;
        assert_eq!(joined.status, StatusCode::OK, "{}", joined.body);
        assert_eq!(team_of(&app.pool, "mia").await.0, "team");

        let again = invite(&app, "alice", "mia@example.com").await;
        assert_eq!(again.status, StatusCode::BAD_REQUEST, "{}", again.body);
    })
    .await;
}

/// A Server without mail confirms no address. Whoever changed theirs there joins with the link.
#[tokio::test]
async fn an_unconfirmed_address_joins_with_the_link_of_the_invitation() {
    let without_mail =
        |state| with_test_config(state, &[("BITTERY_ENABLE_DEV_AUTH_STUBS", "false")]);
    with_api_test_app_state("join_unproven_address", without_mail, |app| async move {
        seed(&app.pool).await;
        let invitation = invite(&app, "alice", "new@example.com").await;
        let changed = send(
            &app,
            "bob",
            Method::POST,
            "/api/v1/users/me/email-changes",
            Some(json!({
                "newEmail": "new@example.com",
                "srpSalt": "aa", "srpVerifier": "bb", "encryptedPrivateKey": "private",
                "encryptedVaultKeys": [],
                "kdfParams": { "schemaVersion": 1, "algorithm": "pbkdf2-sha256", "iterations": 600000 }
            })),
        )
        .await;
        assert_eq!(changed.status, StatusCode::OK, "{}", changed.body);

        let list = "/api/v1/users/me/team-invitations";
        let listed = send(&app, "bob", Method::GET, list, None).await;
        assert_eq!(listed.body["items"], json!([]));
        let refused = accept(&app, "bob", &by_id(&invitation)).await;
        assert_eq!(refused.status, StatusCode::NOT_FOUND, "{}", refused.body);
        assert_eq!(team_of(&app.pool, "bob").await.0, "bobs");

        let joined = accept_link(&app, "bob", &invitation).await;
        assert_eq!(joined.status, StatusCode::OK, "{}", joined.body);
        assert_eq!(team_of(&app.pool, "bob").await.0, "team");
    })
    .await;
}

#[tokio::test]
async fn a_team_sees_what_a_member_does_from_joining_on() {
    with_api_test_app("join_history", |app| async move {
        seed(&app.pool).await;
        let act = async |moment: &str| {
            query("INSERT INTO audit_log (id, user_id, team_id, action, entity_type, entity_id, ip_address) VALUES ($1, 'bob', (SELECT team_id FROM \"user\" WHERE id = 'bob'), 'item_created', 'item', $1, '203.0.113.7')")
                .bind(moment)
                .execute(&app.pool)
                .await
                .unwrap();
            query("INSERT INTO share_link (id, item_id, created_by_id, token_hash, status, access_mode, encrypted_item_data, encryption_iv, expires_at) VALUES ($1, 'item-managed', 'bob', $2, 'active', 'anyone', 'data', 'iv', now() + interval '1 day')")
                .bind(moment)
                .bind(hash_token(moment))
                .execute(&app.pool)
                .await
                .unwrap();
        };
        let opened = async |link: &str| {
            query("INSERT INTO share_access_log (id, share_link_id, success, accessed_at) VALUES ($1, $1, true, now())")
                .bind(link)
                .execute(&app.pool)
                .await
                .unwrap();
        };
        act("alone").await;
        let invitation = invite(&app, "alice", "bob@example.com").await;
        let joined = accept(&app, "bob", &by_id(&invitation)).await;
        assert_eq!(joined.status, StatusCode::OK, "{}", joined.body);
        act("together").await;
        opened("alone").await;
        opened("together").await;

        let log = send(
            &app,
            "alice",
            Method::GET,
            "/api/v1/audit-events?actorUserId=bob",
            None,
        )
        .await;
        let mut seen: Vec<&str> = log.body["events"]
            .as_array()
            .unwrap_or_else(|| panic!("{}", log.body))
            .iter()
            .filter(|event| event["action"] != "team_member_joined")
            .map(|event| event["entity"]["id"].as_str().unwrap())
            .collect();
        seen.dedup();
        assert_eq!(seen, ["together"], "{}", log.body);
        let access = send(
            &app,
            "alice",
            Method::GET,
            "/api/v1/teams/team/members/bob/access",
            None,
        )
        .await;
        assert_eq!(access.body["shareLinks"].as_array().unwrap().len(), 1);
        assert_eq!(access.body["shareLinks"][0]["id"], "together");

        // Bob had his Account long before he joined.
        query("UPDATE \"user\" SET created_at = '2020-01-01' WHERE id = 'bob'")
            .execute(&app.pool)
            .await
            .unwrap();
        let members = send(
            &app,
            "alice",
            Method::GET,
            "/api/v1/teams/team/members",
            None,
        )
        .await;
        let bob = members.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|member| member["userId"] == "bob")
            .unwrap();
        assert!(!bob["joinedAt"].as_str().unwrap().starts_with("2020"));
    })
    .await;
}

/// The link is the permission to say no, too. The Team sees it until somebody removes it or asks again.
#[tokio::test]
async fn somebody_without_an_account_declines_with_the_link() {
    with_api_test_app("decline_with_link", |app| async move {
        seed(&app.pool).await;
        let listed = async || {
            let path = "/api/v1/teams/team/invitations";
            let list = send(&app, "alice", Method::GET, path, None).await;
            let list = list.body["items"].as_array().unwrap().iter();
            list.map(|each| each["status"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        let invitation = invite(&app, "alice", "new@example.com").await;

        // Someone from outside does not wait for the work of the whole Server, and repeating is no error.
        let busy = begin_sync_event_transaction(&app.pool).await.unwrap();
        for _ in 0..2 {
            let declined = with_link(&app, "decline", &invitation).await;
            assert_eq!(declined.status, StatusCode::OK, "{}", declined.body);
        }
        drop(busy);
        let page = with_link(&app, "details", &invitation).await;
        assert_eq!(page.body["status"], "declined");
        let too_late = accept_link(&app, "bob", &invitation).await;
        assert_eq!(too_late.status, StatusCode::NOT_FOUND);
        assert_eq!(listed().await, ["declined"]);

        let again = invite(&app, "alice", "new@example.com").await;
        assert_eq!(listed().await, ["pending"]);
        with_link(&app, "decline", &again).await;
        let id = again.body["invitationId"].as_str().unwrap();
        let path = format!("/api/v1/teams/team/invitations/{id}");
        let removed = send(&app, "alice", Method::DELETE, &path, None).await;
        assert_eq!(removed.status, StatusCode::OK);
        assert!(listed().await.is_empty());

        // Whoever has joined leaves the Team, and does not decline any more.
        let joined = invite(&app, "alice", "bob@example.com").await;
        assert_eq!(
            accept_link(&app, "bob", &joined).await.status,
            StatusCode::OK
        );
        let refused = with_link(&app, "decline", &joined).await;
        assert_eq!(refused.status, StatusCode::NOT_FOUND);
        assert_eq!(team_of(&app.pool, "bob").await.0, "team");
    })
    .await;
}
