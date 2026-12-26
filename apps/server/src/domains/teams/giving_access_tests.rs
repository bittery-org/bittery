//! Vaults that an Invitation asks for, and the Team role, through the routes.
use axum::http::{Method, StatusCode};
use serde_json::{json, Value};
use sqlx::{query, query_scalar, PgPool};

use crate::{
    domains::teams::invitations::joining_tests::{accept, by_id, in_turn, seed, send},
    jobs::sql::cleanup_expired_invitations,
    test_support::{
        assign_user_to_team, authenticated_json_headers, overtaken_by, seed_team, seed_user,
        seed_vault, seed_vault_key, vault_key_for_member, with_api_test_app, ApiTestApp,
        ApiTestResponse,
    },
};

const INVITATIONS: &str = "/api/v1/teams/team/invitations";

/// Adam manages the Vault `adams`, and Mia is a Member of the Team who is in no Vault.
async fn seed_team_of_three(pool: &PgPool) {
    seed(pool).await;
    seed_vault(pool, "adams", "adams", "team", "adam", Some("team")).await;
    seed_vault_key(pool, "adams", "adams", "adam", "wrapped", "owner").await;
    seed_user(pool, "mia", "mia", "mia@example.com").await;
    assign_user_to_team(pool, "mia", "team", "member").await;
}

async fn invite(app: &ApiTestApp, user: &str, vaults: Value) -> ApiTestResponse {
    let body = json!({ "email": "bob@example.com", "requestedVaults": vaults });
    send(app, user, Method::POST, INVITATIONS, Some(body)).await
}

/// What `field` of the first entry that matches says to this User.
async fn seen(app: &ApiTestApp, user: &str, list: &str, id: (&str, &str), field: &str) -> Value {
    let page = send(app, user, Method::GET, list, None).await;
    let entries = page.body["items"].as_array().unwrap();
    let entry = entries.iter().find(|entry| entry[id.0] == json!(id.1));
    entry.unwrap_or_else(|| panic!("{}", page.body))[field].clone()
}

fn vault(id: &str, role: &str) -> Value {
    json!({ "vaultId": id, "name": id, "role": role })
}

fn wish(id: &str, role: &str) -> Value {
    json!({ "vaultId": id, "role": role })
}

#[tokio::test]
async fn an_invitation_asks_for_vaults_that_then_wait_for_their_managers() {
    with_api_test_app("requested_vaults", |app| async move {
        seed_team_of_three(&app.pool).await;
        seed_user(&app.pool, "olga", "olga", "olga@example.com").await;
        seed_team(&app.pool, "other", "Other", "olga", "organization").await;
        assign_user_to_team(&app.pool, "olga", "other", "owner").await;

        for not_allowed in ["adams", "own", "lonely", "missing"] {
            let refused = invite(&app, "alice", json!([wish(not_allowed, "member")])).await;
            assert_eq!(refused.status, StatusCode::FORBIDDEN, "{not_allowed}");
        }
        let owner = invite(&app, "alice", json!([wish("managed", "owner")])).await;
        assert_eq!(owner.status, StatusCode::BAD_REQUEST);
        let invitation = invite(&app, "alice", json!([wish("managed", "read-only")])).await;
        assert_eq!(invitation.status, StatusCode::OK, "{}", invitation.body);
        let id = invitation.body["invitationId"].as_str().unwrap();
        let token = invitation.invitation_token();

        // Everybody with the link can read this page, so it names no Vault.
        let page = app
            .api_json(
                Method::POST,
                "/api/v1/public/team-invitations/details",
                Some(json!({ "token": token })),
                authenticated_json_headers("none"),
            )
            .await;
        assert_eq!(page.status, StatusCode::OK);
        assert!(!page.body.to_string().contains("managed"), "{}", page.body);

        let set = async |user: &str, team: &str, vaults: Value| {
            let path = format!("/api/v1/teams/{team}/invitations/{id}/vaults");
            let body = json!({ "vaults": vaults });
            send(&app, user, Method::PUT, &path, Some(body)).await.status
        };
        // Each manager sees and changes only the wishes for their own Vaults.
        let adams = json!([wish("adams", "admin")]);
        assert_eq!(set("adam", "team", adams).await, StatusCode::OK);
        let managed = json!([wish("managed", "member")]);
        assert_eq!(set("alice", "team", managed.clone()).await, StatusCode::OK);
        for (user, team, status) in [
            ("adam", "team", StatusCode::FORBIDDEN),
            ("mia", "team", StatusCode::NOT_FOUND),
            ("olga", "team", StatusCode::NOT_FOUND),
            ("olga", "other", StatusCode::NOT_FOUND),
        ] {
            assert_eq!(set(user, team, managed.clone()).await, status, "{user}");
        }
        let entry = ("id", id);
        for (user, vaults) in [
            ("alice", json!([vault("managed", "member")])),
            ("adam", json!([vault("adams", "admin")])),
        ] {
            let requested = seen(&app, user, INVITATIONS, entry, "requestedVaults").await;
            assert_eq!(requested, vaults, "{user}");
        }

        let joined = accept(&app, "bob", &by_id(&invitation)).await;

        assert_eq!(joined.status, StatusCode::OK, "{}", joined.body);
        assert_eq!(set("alice", "team", json!([])).await, StatusCode::NOT_FOUND);
        let shared: i64 = query_scalar("SELECT count(*) FROM vault_key WHERE user_id = 'bob' AND vault_id IN ('managed', 'adams')")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(shared, 0);
        let members = "/api/v1/teams/team/members";
        let bob = ("userId", "bob");
        for (user, vaults) in [
            ("alice", json!([vault("managed", "member")])),
            ("adam", json!([vault("adams", "admin")])),
            ("mia", json!([])),
            ("bob", json!([])),
        ] {
            let waiting = seen(&app, user, members, bob, "waitingVaults").await;
            assert_eq!(waiting, vaults, "{user}");
        }

        // Bob knows how many Vaults he waits for and whom to ask, and no name of a Vault.
        let team = async |user: &str| {
            let team = send(&app, user, Method::GET, "/api/v1/teams/team", None).await;
            assert!(!team.body.to_string().contains("managed"), "{}", team.body);
            (team.body["waitingVaultCount"].clone(), team.body["invitedBy"].clone())
        };
        assert_eq!(team("bob").await, (json!(2), json!("alice")));
        assert_eq!(team("alice").await, (json!(0), Value::Null));

        // The same list has the key that Alice wraps the Vault key for.
        let public_key = seen(&app, "alice", members, bob, "publicKey").await;
        assert_eq!(public_key, "public-key");
        let key = json!({ "role": "member", "encryptedVaultKey": vault_key_for_member("for-bob"), "vaultKeyVersion": 1 });
        let path = "/api/v1/vaults/managed/members/bob";
        let added = send(&app, "alice", Method::PUT, path, Some(key)).await;
        assert_eq!(added.status, StatusCode::OK, "{}", added.body);
        let waiting = seen(&app, "alice", members, bob, "waitingVaults").await;
        assert_eq!(waiting, json!([]));
        assert_eq!(team("bob").await.0, 1);

        // Once more, with another role: the answer has a code of its own, and nothing changes.
        let key = json!({ "role": "admin", "encryptedVaultKey": vault_key_for_member("again"), "vaultKeyVersion": 1 });
        let again = send(&app, "alice", Method::PUT, path, Some(key)).await;
        assert_eq!(again.status, StatusCode::CONFLICT);
        assert_eq!(again.body["code"], "ALREADY_VAULT_MEMBER");
        assert_eq!(again.body["retryable"], false);
        let held: (String, String) = sqlx::query_as("SELECT role::text, encrypted_vault_key FROM vault_key WHERE user_id = 'bob' AND vault_id = 'managed'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(held, ("member".into(), vault_key_for_member("for-bob")));
    })
    .await;
}

/// The person joins all the same. Only the wish ends together with the right to make it.
#[tokio::test]
async fn a_wish_ends_if_whoever_made_it_lost_the_vault_before_somebody_joined() {
    with_api_test_app("requested_vaults_lost", |app| async move {
        seed_team_of_three(&app.pool).await;
        let invitation = invite(&app, "alice", json!([wish("managed", "member")])).await;
        let path = by_id(&invitation);

        let joined = overtaken_by(
            &app.pool,
            "UPDATE vault_key SET role = 'member' WHERE vault_id = 'managed'",
            accept(&app, "bob", &path),
        )
        .await;

        assert_eq!(joined.status, StatusCode::OK, "{}", joined.body);
        let waiting: i64 = query_scalar("SELECT count(*) FROM vault_access_waiting")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(waiting, 0);
    })
    .await;
}

async fn change_role(app: &ApiTestApp, actor: &str, user: &str, role: &str) -> ApiTestResponse {
    let session = app.issue_session(actor).await;
    let mut headers = authenticated_json_headers(&session.token);
    headers.insert(
        "content-type",
        "application/merge-patch+json".parse().unwrap(),
    );
    let path = format!("/api/v1/teams/team/members/{user}");
    let body = Some(json!({ "role": role }));
    let answer = app.api_json(Method::PATCH, &path, body, headers).await;
    answer.assert_contract_status();
    answer
}

async fn roles(pool: &PgPool) -> String {
    query_scalar("SELECT string_agg(id || ':' || role, ' ' ORDER BY id) FROM \"user\" WHERE team_id = 'team'")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn an_owner_or_admin_changes_the_team_role_of_others_but_not_the_owners() {
    with_api_test_app("team_role", |app| async move {
        seed_team_of_three(&app.pool).await;
        let before = roles(&app.pool).await;
        for (actor, user, role, status) in [
            ("mia", "mia", "admin", StatusCode::FORBIDDEN),
            ("mia", "adam", "member", StatusCode::FORBIDDEN),
            ("mia", "nobody", "admin", StatusCode::FORBIDDEN),
            ("bob", "mia", "admin", StatusCode::FORBIDDEN),
            ("adam", "adam", "member", StatusCode::BAD_REQUEST),
            ("alice", "alice", "member", StatusCode::BAD_REQUEST),
            ("adam", "alice", "member", StatusCode::FORBIDDEN),
            ("adam", "mia", "owner", StatusCode::BAD_REQUEST),
            ("alice", "adam", "owner", StatusCode::BAD_REQUEST),
            ("adam", "bob", "admin", StatusCode::NOT_FOUND),
        ] {
            let refused = change_role(&app, actor, user, role).await;
            assert_eq!(refused.status, status, "{actor} {user} {role}");
        }
        assert_eq!(roles(&app.pool).await, before);

        let made_admin = change_role(&app, "adam", "mia", "admin").await;
        assert_eq!(made_admin.status, StatusCode::OK, "{}", made_admin.body);
        assert_eq!(
            roles(&app.pool).await,
            "adam:admin alice:owner mia:admin"
        );
        let invitation = invite(&app, "mia", json!([])).await;
        assert_eq!(invitation.status, StatusCode::OK, "{}", invitation.body);
        let made_member = change_role(&app, "alice", "mia", "member").await;
        assert_eq!(made_member.status, StatusCode::OK, "{}", made_member.body);
        assert_eq!(roles(&app.pool).await, before);
        // Nobody joins through somebody who may not invite any more.
        let joined = accept(&app, "bob", &by_id(&invitation)).await;
        assert_eq!(joined.status, StatusCode::NOT_FOUND, "{}", joined.body);
        let logged: Vec<String> = query_scalar("SELECT user_id || '>' || entity_id FROM audit_log WHERE action = 'team_member_role_changed' ORDER BY created_at")
            .fetch_all(&app.pool)
            .await
            .unwrap();
        assert_eq!(logged, ["adam>mia", "alice>mia"]);
    })
    .await;
}

#[tokio::test]
async fn of_two_admins_who_demote_each_other_one_stays_admin() {
    with_api_test_app("team_role_race", |app| async move {
        seed_team_of_three(&app.pool).await;
        query("UPDATE \"user\" SET role = 'admin' WHERE id = 'mia'")
            .execute(&app.pool)
            .await
            .unwrap();

        let (first, second) = in_turn(
            &app.pool,
            change_role(&app, "adam", "mia", "member"),
            change_role(&app, "mia", "adam", "member"),
        )
        .await;

        assert_eq!(first.status, StatusCode::OK, "{}", first.body);
        assert_eq!(second.status, StatusCode::FORBIDDEN, "{}", second.body);
        assert_eq!(roles(&app.pool).await, "adam:admin alice:owner mia:member");
    })
    .await;
}

#[tokio::test]
async fn only_who_manages_the_team_finds_its_invitations() {
    with_api_test_app("invitation_of_another_team", |app| async move {
        seed_team_of_three(&app.pool).await;
        seed_user(&app.pool, "olga", "olga", "olga@example.com").await;
        seed_team(&app.pool, "other", "Other", "olga", "organization").await;
        assign_user_to_team(&app.pool, "olga", "other", "owner").await;
        let invitation = invite(&app, "alice", json!([])).await;
        let id = invitation.body["invitationId"].as_str().unwrap();

        for (user, team) in [("olga", "other"), ("olga", "team"), ("mia", "team")] {
            for id in [id, "missing"] {
                let path = format!("/api/v1/teams/{team}/invitations/{id}");
                let withdrawn = send(&app, user, Method::DELETE, &path, None).await;
                assert_eq!(withdrawn.status, StatusCode::NOT_FOUND, "{user} {path}");
                let path = format!("{path}/resend");
                let resent = send(&app, user, Method::POST, &path, None).await;
                assert_eq!(resent.status, StatusCode::NOT_FOUND, "{user} {path}");
            }
        }
        let path = format!("{INVITATIONS}/{id}");
        let withdrawn = send(&app, "adam", Method::DELETE, &path, None).await;
        assert_eq!(withdrawn.status, StatusCode::OK, "{}", withdrawn.body);
    })
    .await;
}

#[tokio::test]
async fn whoever_manages_a_waiting_vault_lets_it_go() {
    with_api_test_app("dismiss_waiting", |app| async move {
        seed_team_of_three(&app.pool).await;
        let invitation = invite(&app, "alice", json!([wish("managed", "member")])).await;
        accept(&app, "bob", &by_id(&invitation)).await;
        let dismiss = async |user: &str, vault: &str| {
            let path = format!("/api/v1/vaults/{vault}/waiting-members/bob");
            send(&app, user, Method::DELETE, &path, None).await.status
        };
        let waiting = async || {
            let members = "/api/v1/teams/team/members";
            seen(&app, "alice", members, ("userId", "bob"), "waitingVaults").await
        };

        for (user, vault) in [
            ("adam", "managed"),
            ("bob", "managed"),
            ("alice", "adams"),
            ("alice", "missing"),
        ] {
            assert_eq!(
                dismiss(user, vault).await,
                StatusCode::FORBIDDEN,
                "{user} {vault}"
            );
        }
        assert_eq!(waiting().await, json!([vault("managed", "member")]));

        assert_eq!(dismiss("alice", "managed").await, StatusCode::OK);
        assert_eq!(waiting().await, json!([]));
    })
    .await;
}

/// How many wishes the Server keeps for Invitations.
async fn kept(pool: &PgPool) -> i64 {
    query_scalar("SELECT count(*) FROM team_invitation_vault")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn an_answered_invitation_keeps_no_wishes() {
    for answer in ["accept", "decline"] {
        with_api_test_app("answered_invitation", |app| async move {
            seed_team_of_three(&app.pool).await;
            let invitation = invite(&app, "alice", json!([wish("managed", "read-only")])).await;
            assert_eq!(kept(&app.pool).await, 1);

            let path = by_id(&invitation).replace("/accept", &format!("/{answer}"));
            let answered = accept(&app, "bob", &path).await;

            assert_eq!(answered.status, StatusCode::OK, "{}", answered.body);
            assert_eq!(kept(&app.pool).await, 0, "{answer}");
        })
        .await;
    }
}

#[tokio::test]
async fn an_expired_invitation_is_sent_again_as_it_was_for_thirty_days() {
    with_api_test_app("expired_invitation", |app| async move {
        seed_team_of_three(&app.pool).await;
        let invitation = invite(&app, "alice", json!([wish("managed", "read-only")])).await;
        let id = invitation.body["invitationId"].as_str().unwrap();
        let resend = format!("{INVITATIONS}/{id}/resend");
        let expire = async |days: i32| {
            query("UPDATE team_invitation SET expires_at = now() - make_interval(days => $1)")
                .bind(days)
                .execute(&app.pool)
                .await
                .unwrap();
            cleanup_expired_invitations(&app.pool).await.unwrap()
        };

        assert_eq!(expire(29).await, 0);
        assert_eq!(kept(&app.pool).await, 1);
        let resent = send(&app, "alice", Method::POST, &resend, None).await;
        assert_eq!(resent.status, StatusCode::OK, "{}", resent.body);
        assert_eq!(cleanup_expired_invitations(&app.pool).await.unwrap(), 0);

        assert_eq!(expire(31).await, 1);
        assert_eq!(kept(&app.pool).await, 0);
        let gone = send(&app, "alice", Method::POST, &resend, None).await;
        assert_eq!(gone.status, StatusCode::NOT_FOUND, "{}", gone.body);
    })
    .await;
}
