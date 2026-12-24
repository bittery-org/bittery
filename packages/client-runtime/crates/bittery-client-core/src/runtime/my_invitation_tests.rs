use super::operation_fixtures::*;
use super::*;
use crate::http_transport::SerializedHttpExecutor;
use async_trait::async_trait;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy)]
enum Scenario {
    ListOnly,
    AcceptedAndRefreshed,
    AcceptedButRefreshUnavailable,
    LostAcceptReply,
    LostDeclineReply,
}

struct MyInvitationServer {
    requests: Mutex<Vec<Value>>,
    scenario: Scenario,
    pending: AtomicBool,
    bootstrap_vaults: Value,
}

#[async_trait]
impl SerializedHttpExecutor for MyInvitationServer {
    async fn invoke(&self, request: zeroize::Zeroizing<String>) -> Result<String, RuntimeError> {
        let request: Value = serde_json::from_str(&request).unwrap();
        let url = url::Url::parse(request["url"].as_str().unwrap()).unwrap();
        let body = match (request["method"].as_str().unwrap(), url.path()) {
            ("GET", "/api/v1/users/me/team-invitations") => json!({
                "items": if self.pending.load(Ordering::SeqCst) {json!([{"id":"invitation-1", "teamId":"team-2", "teamName":"Inviting Team",
                    "role":"member", "invitedBy":"Alex", "expiresAt":"2099-01-01T00:00:00Z"}])} else {json!([])},
                "hasMore":false, "nextCursor":null
            }),
            ("GET", "/api/v1/users/me") => json!({
                "id": USER, "email":"user-1@example.com", "name":"Invitee", "role":"member",
                "publicKey":"public", "encryptedPrivateKey":"PRIVATE-NOT-FOR-HOST",
                "hasRecoveryKey":false, "passwordChangedAt":"2026-01-01T00:00:00Z", "createdAt":"2026-01-01T00:00:00Z",
                "teamId": if self.pending.load(Ordering::SeqCst) {Value::Null} else {json!("team-2")}
            }),
            ("GET", "/api/v1/travel-mode") => json!({
                "enabled":false, "hiddenVaultIds":[], "enabledAt":null,
                "updatedAt":"2023-11-14T22:13:20Z"
            }),
            (
                "POST",
                "/api/v1/users/me/team-invitations/invitation-1/accept"
                | "/api/v1/public/team-invitations/accept",
            ) => {
                self.pending.store(false, Ordering::SeqCst);
                self.requests.lock().unwrap().push(request);
                return Ok(if matches!(self.scenario, Scenario::LostAcceptReply) {
                    json!({"type":"networkFailure"}).to_string()
                } else {
                    completed(
                        200,
                        serde_json::to_vec(&json!({
                            "teamId":"team-2", "teamName":"Inviting Team"
                        }))
                        .unwrap(),
                    )
                    .to_string()
                });
            }
            ("POST", "/api/v1/users/me/team-invitations/invitation-1/decline") => {
                self.pending.store(false, Ordering::SeqCst);
                self.requests.lock().unwrap().push(request);
                return Ok(json!({"type":"networkFailure"}).to_string());
            }
            ("GET", "/api/v1/sync/bootstrap") => {
                self.requests.lock().unwrap().push(request);
                if !matches!(self.scenario, Scenario::AcceptedAndRefreshed) {
                    return Ok(json!({"type":"networkFailure"}).to_string());
                }
                let phase = url
                    .query_pairs()
                    .find(|(key, _)| key == "phase")
                    .map(|(_, value)| value.into_owned())
                    .unwrap();
                let body = if phase == "vaults" {
                    json!({"phase":"vaults", "vaults":self.bootstrap_vaults,
                        "hasMore":false, "nextCursor":null,
                        "syncCursor":{"id":"post-accept"}})
                } else {
                    json!({"phase":"items", "items":[],
                        "hasMore":false, "nextCursor":null,
                        "syncCursor":{"id":"post-accept"}})
                };
                return Ok(completed(200, serde_json::to_vec(&body).unwrap()).to_string());
            }
            ("GET", "/api/v1/sync/changes") => json!({
                "events":[], "cursor":{"id":"post-accept"},
                "hasMore":false, "requiresFullRefresh":false
            }),
            (method, path) => panic!("unexpected current-User Invitation request: {method} {path}"),
        };
        self.requests.lock().unwrap().push(request);
        Ok(completed(200, serde_json::to_vec(&body).unwrap()).to_string())
    }

    fn cancel(&self, _: &str) {}
}

#[tokio::test]
async fn current_user_invitations_are_a_closed_account_scoped_bounded_read() {
    let seed = seeded(true).await;
    let server = Arc::new(MyInvitationServer {
        requests: Mutex::new(Vec::new()),
        scenario: Scenario::ListOnly,
        pending: AtomicBool::new(true),
        bootstrap_vaults: Value::Null,
    });
    let runtime = Runtime::with_test_dispatch_environment(
        seed.replica,
        seed.platform,
        server.clone(),
        auth_config(),
        seed.clock,
        seed.timer,
    );
    runtime
        .replica
        .load(&seed.account_id)
        .await
        .unwrap()
        .unwrap();
    runtime.unlock_account(&seed.account_id).await.unwrap();

    let request: RuntimeRequest = serde_json::from_value(json!({
        "type":"listMyTeamInvitations", "accountId":seed.account_id
    }))
    .expect("current-User Invitation list must be a closed Runtime request");
    let response = runtime
        .request(request, RequestCancellation::new())
        .await
        .unwrap();
    let response = serde_json::to_value(response).unwrap();
    assert_eq!(response["type"], "myTeamInvitations");
    assert_eq!(response["invitations"][0]["id"], "invitation-1");
    assert_eq!(response["invitations"][0]["teamId"], "team-2");
    assert_eq!(server.requests.lock().unwrap().len(), 1);
}

async fn runtime_with_scenario(
    scenario: Scenario,
) -> (Arc<Runtime>, AccountId, Arc<MyInvitationServer>) {
    let seed = seeded(true).await;
    let stored = seed.replica.state.snapshot(&seed.account_id).unwrap();
    let bootstrap_vaults =
        crate::test_fixtures::as_sent(&crate::test_fixtures::rows(&stored.vaults));
    let server = Arc::new(MyInvitationServer {
        requests: Mutex::new(Vec::new()),
        scenario,
        pending: AtomicBool::new(true),
        bootstrap_vaults,
    });
    let runtime = Runtime::with_test_dispatch_environment(
        seed.replica,
        seed.platform,
        server.clone(),
        auth_config(),
        seed.clock,
        seed.timer,
    );
    runtime
        .replica
        .load(&seed.account_id)
        .await
        .unwrap()
        .unwrap();
    runtime.unlock_account(&seed.account_id).await.unwrap();
    (runtime, seed.account_id, server)
}

fn assert_accept_refresh_duty(runtime: &Runtime, account_id: &AccountId) {
    let snapshot = runtime.replica.snapshot(account_id).unwrap();
    assert!(snapshot.needs_refresh);
}

#[tokio::test]
async fn confirmed_accept_waits_for_full_bootstrap_and_catch_up_before_success() {
    let (runtime, account_id, server) = runtime_with_scenario(Scenario::AcceptedAndRefreshed).await;
    let request: RuntimeRequest = serde_json::from_value(json!({
        "type":"acceptMyTeamInvitation", "accountId":account_id,
        "invitationId":"invitation-1"
    }))
    .unwrap();
    let response = runtime
        .request(request, RequestCancellation::new())
        .await
        .unwrap();
    let response = serde_json::to_value(response).unwrap();
    assert_eq!(response["type"], "myTeamInvitationAccepted");
    assert_eq!(response["teamId"], "team-2");
    assert!(!runtime.replica.snapshot(&account_id).unwrap().needs_refresh);
    let paths = server
        .requests
        .lock()
        .unwrap()
        .iter()
        .map(|request| {
            url::Url::parse(request["url"].as_str().unwrap())
                .unwrap()
                .path()
                .to_owned()
        })
        .collect::<Vec<_>>();
    assert_eq!(
        paths
            .iter()
            .filter(|path| path.ends_with("/sync/bootstrap"))
            .count(),
        2
    );
    assert_eq!(
        paths
            .iter()
            .filter(|path| path.ends_with("/sync/changes"))
            .count(),
        2
    );
}

#[tokio::test]
async fn confirmed_accept_keeps_new_vault_authority_unavailable_until_fresh_sync() {
    let (runtime, account_id, server) =
        runtime_with_scenario(Scenario::AcceptedButRefreshUnavailable).await;
    let request: RuntimeRequest = serde_json::from_value(json!({
        "type":"acceptMyTeamInvitation", "accountId":account_id,
        "invitationId":"invitation-1"
    }))
    .expect("accept by ID must be a closed Runtime request");
    let response = runtime
        .request(request, RequestCancellation::new())
        .await
        .unwrap();
    let response = serde_json::to_value(response).unwrap();
    assert_eq!(response["type"], "myTeamInvitationAcceptRefreshRequired");
    assert_eq!(response["teamId"], "team-2");
    assert_accept_refresh_duty(&runtime, &account_id);
    assert_eq!(
        server
            .requests
            .lock()
            .unwrap()
            .iter()
            .filter(|r| r["method"] == "POST")
            .count(),
        1
    );
}

#[tokio::test]
async fn lost_accept_reply_reconciles_without_replaying_and_keeps_refresh_duty() {
    let (runtime, account_id, server) = runtime_with_scenario(Scenario::LostAcceptReply).await;
    let request: RuntimeRequest = serde_json::from_value(json!({
        "type":"acceptMyTeamInvitation", "accountId":account_id,
        "invitationId":"invitation-1"
    }))
    .unwrap();
    let response = runtime
        .request(request, RequestCancellation::new())
        .await
        .unwrap();
    let response = serde_json::to_value(response).unwrap();
    assert_eq!(response["type"], "myTeamInvitationUncertain");
    assert_eq!(response["currentTeamId"], "team-2");
    assert_eq!(response["pending"], false);
    assert_accept_refresh_duty(&runtime, &account_id);
    assert_eq!(
        server
            .requests
            .lock()
            .unwrap()
            .iter()
            .filter(|r| r["method"] == "POST")
            .count(),
        1
    );
}

#[tokio::test]
async fn lost_decline_reply_only_reports_observed_absence() {
    let (runtime, account_id, server) = runtime_with_scenario(Scenario::LostDeclineReply).await;
    let request: RuntimeRequest = serde_json::from_value(json!({
        "type":"declineMyTeamInvitation", "accountId":account_id,
        "invitationId":"invitation-1"
    }))
    .unwrap();
    let response = runtime
        .request(request, RequestCancellation::new())
        .await
        .unwrap();
    let response = serde_json::to_value(response).unwrap();
    assert_eq!(response["type"], "myTeamInvitationUncertain");
    assert_eq!(response["pending"], false);
    assert_eq!(
        server
            .requests
            .lock()
            .unwrap()
            .iter()
            .filter(|r| r["method"] == "POST")
            .count(),
        1
    );
}

/// A Server without mail confirms no address, so the User's list stays empty. The link still works.
#[tokio::test]
async fn an_invitation_that_is_not_listed_is_accepted_with_its_link() {
    for link_token in [Value::Null, json!("link-token")] {
        let (runtime, account_id, server) =
            runtime_with_scenario(Scenario::AcceptedAndRefreshed).await;
        server.pending.store(false, Ordering::SeqCst);
        let request: RuntimeRequest = serde_json::from_value(json!({
            "type":"acceptMyTeamInvitation", "accountId":account_id,
            "invitationId":"invitation-1", "linkToken":link_token
        }))
        .unwrap();

        let answer = runtime.request(request, RequestCancellation::new()).await;

        let sent = server.requests.lock().unwrap();
        let mut posts = sent.iter().filter(|request| request["method"] == "POST");
        if link_token.is_null() {
            assert_eq!(answer.unwrap_err().code, RuntimeErrorCode::AuthorityMissing);
            assert_eq!(posts.count(), 0);
        } else {
            let answer = serde_json::to_value(answer.unwrap()).unwrap();
            assert_eq!(answer["type"], "myTeamInvitationAccepted");
            let body: Vec<u8> =
                serde_json::from_value(posts.next().unwrap()["body"].clone()).unwrap();
            assert_eq!(body, br#"{"token":"link-token"}"#);
            assert_eq!(posts.count(), 0);
        }
    }
}
