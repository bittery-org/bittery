//! Sending, repeating and withdrawing an Invitation. What it asks for is in `give_access_tests.rs`.
use super::operation_fixtures::*;
use super::*;
use crate::http_transport::SerializedHttpExecutor;
use async_trait::async_trait;
use serde_json::{json, Value};

const INVITATIONS: &str = "/api/v1/teams/team-1/invitations";

struct InvitationServer {
    requests: Mutex<Vec<Value>>,
    scenario: InvitationScenario,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum InvitationScenario {
    Admin,
    Member,
    /// A new link is made, and its answer gets lost in one of three ways.
    Lost,
    LostExecutorReply,
    CancelledByTheHost,
}

#[async_trait]
impl SerializedHttpExecutor for InvitationServer {
    async fn invoke(&self, request: zeroize::Zeroizing<String>) -> Result<String, RuntimeError> {
        let request: Value = serde_json::from_str(&request).unwrap();
        let url = url::Url::parse(request["url"].as_str().unwrap()).unwrap();
        let method = request["method"].as_str().unwrap().to_owned();
        self.requests.lock().unwrap().push(request);
        if method == "POST" {
            match self.scenario {
                InvitationScenario::Lost => {
                    return Ok(json!({"type": "networkFailure"}).to_string())
                }
                InvitationScenario::CancelledByTheHost => {
                    return Ok(json!({"type": "cancelled"}).to_string())
                }
                InvitationScenario::LostExecutorReply => {
                    return Err(RuntimeError::new(
                        RuntimeErrorCode::InvariantViolation,
                        "host reply disappeared after dispatch",
                    ))
                }
                _ => {}
            }
        }
        let is_member = self.scenario == InvitationScenario::Member;
        let body = match (method.as_str(), url.path()) {
            ("GET", "/api/v1/users/me") => json!({
                "id": USER, "email": "owner@example.test", "name": "Owner", "role": "owner",
                "publicKey": "owner-key", "encryptedPrivateKey": "private-not-for-host",
                "hasRecoveryKey": false, "passwordChangedAt": "2026-01-01T00:00:00Z",
                "createdAt": "2026-01-01T00:00:00Z"
            }),
            ("GET", "/api/v1/teams/current") => json!({
                "id": "team-1", "name": "Runtime Team", "teamType": "organization",
                "ownerId": USER, "role": "owner", "memberCount": "1",
                "createdAt": "2026-01-01T00:00:00Z"
            }),
            ("GET", "/api/v1/teams/team-1") => json!({
                "id": "team-1", "name": "Runtime Team", "teamType": "organization",
                "ownerId": USER, "waitingVaultCount": 0, "ownerName": "Owner",
                "userRole": if is_member { "member" } else { "owner" },
                "memberCount": "1", "createdAt": "2026-01-01T00:00:00Z",
                "updatedAt": "2026-01-01T00:00:00Z"
            }),
            ("GET", INVITATIONS) => json!({
                "items": [{"id": "open", "email": "new@example.test", "role": "member",
                    "status": "pending", "invitedBy": USER, "requestedVaults": [],
                    "createdAt": "2026-01-01T00:00:00Z", "expiresAt": "2099-01-01T00:00:00Z"},
                    {"id": "declined", "email": "no@example.test", "role": "member",
                    "status": "declined", "invitedBy": USER, "requestedVaults": [],
                    "createdAt": "2026-01-01T00:00:00Z", "expiresAt": "2099-01-01T00:00:00Z"}],
                "hasMore": false, "nextCursor": null
            }),
            ("POST", INVITATIONS) => json!({"invitationId": "open", "token": "first-token"}),
            (
                "DELETE",
                "/api/v1/teams/team-1/invitations/open"
                | "/api/v1/teams/team-1/invitations/declined",
            ) => json!({"success": true}),
            ("POST", "/api/v1/teams/team-1/invitations/open/resend") => {
                json!({"invitationId": "open", "token": "second-token"})
            }
            (method, path) => panic!("unexpected Invitation request: {method} {path}"),
        };
        Ok(completed(200, serde_json::to_vec(&body).unwrap()).to_string())
    }

    fn cancel(&self, _: &str) {}
}

struct Setup {
    runtime: Arc<Runtime>,
    server: Arc<InvitationServer>,
    account_id: AccountId,
}

async fn setup(scenario: InvitationScenario) -> Setup {
    let seed = seeded_with_team_vault(true).await;
    let requests = Mutex::default();
    let server = Arc::new(InvitationServer { requests, scenario });
    let account_id = seed.account_id.clone();
    let runtime = Runtime::with_test_dispatch_environment(
        seed.replica,
        seed.platform,
        server.clone(),
        auth_config(),
        seed.clock,
        seed.timer,
    );
    runtime.replica.load(&account_id).await.unwrap().unwrap();
    runtime.unlock_account(&account_id).await.unwrap();
    Setup {
        runtime,
        server,
        account_id,
    }
}

impl Setup {
    fn create(&self) -> RuntimeRequest {
        RuntimeRequest::CreateTeamInvitation {
            account_id: self.account_id.clone(),
            team_id: "team-1".into(),
            email: "New@Example.test".into(),
            role: crate::server_contract::TeamRole::Member,
            vaults: Vec::new(),
        }
    }

    fn cancel(&self, team_id: &str) -> RuntimeRequest {
        RuntimeRequest::CancelTeamInvitation {
            account_id: self.account_id.clone(),
            team_id: team_id.into(),
            invitation_id: "open".into(),
        }
    }

    fn resend(&self, team_id: &str) -> RuntimeRequest {
        RuntimeRequest::ResendTeamInvitation {
            account_id: self.account_id.clone(),
            team_id: team_id.into(),
            invitation_id: "open".into(),
        }
    }

    async fn request(&self, request: RuntimeRequest) -> Result<Value, RuntimeError> {
        let cancellation = RequestCancellation::new();
        let answer = self.runtime.request(request, cancellation).await?;
        Ok(serde_json::to_value(answer).unwrap())
    }

    /// The method and body of everything that changes something.
    fn changes(&self) -> Vec<(String, Value)> {
        let requests = self.server.requests.lock().unwrap();
        let changes = requests.iter().filter(|request| request["method"] != "GET");
        let change = |request: &Value| {
            let body: Vec<u8> = serde_json::from_value(request["body"].clone()).unwrap();
            let method = request["method"].as_str().unwrap().to_owned();
            (method, serde_json::from_slice(&body).unwrap_or(Value::Null))
        };
        changes.map(change).collect()
    }
}

#[tokio::test]
async fn an_invitation_has_one_link_and_carries_no_keys() {
    let setup = setup(InvitationScenario::Admin).await;
    let created = setup.request(setup.create()).await.unwrap();
    let expected =
        json!({ "type": "teamInvitationCreated", "invitationId": "open", "token": "first-token" });
    assert_eq!(created, expected);
    let body = json!({ "email": "new@example.test", "role": "member", "requestedVaults": [] });
    assert_eq!(setup.changes(), [("POST".to_owned(), body)]);
    setup.runtime.close().await;
}

#[tokio::test]
async fn an_invitation_is_repeated_or_withdrawn_in_the_current_team() {
    let setup = setup(InvitationScenario::Admin).await;
    for request in [setup.cancel("another"), setup.resend("another")] {
        assert!(setup.request(request).await.is_err());
    }
    assert!(setup.changes().is_empty());
    let resent = setup.request(setup.resend("team-1")).await.unwrap();
    assert_eq!(resent["token"], "second-token");
    let cancelled = setup.request(setup.cancel("team-1")).await.unwrap();
    assert_eq!(cancelled["type"], "teamInvitationCancelled");
    let declined = RuntimeRequest::CancelTeamInvitation {
        account_id: setup.account_id.clone(),
        team_id: "team-1".into(),
        invitation_id: "declined".into(),
    };
    setup.request(declined).await.unwrap();
    assert_eq!(setup.changes().len(), 3);
    setup.runtime.close().await;
}

#[tokio::test]
async fn a_member_can_neither_send_withdraw_nor_repeat_an_invitation() {
    let setup = setup(InvitationScenario::Member).await;
    for request in [
        setup.create(),
        setup.resend("team-1"),
        setup.cancel("team-1"),
    ] {
        let refused = setup.request(request).await.unwrap_err();
        assert_eq!(refused.code, RuntimeErrorCode::AccessDenied);
    }
    assert!(setup.changes().is_empty());
    setup.runtime.close().await;
}

/// The link is only in the answer, so a second try would make a second Invitation.
#[tokio::test]
async fn a_lost_link_is_uncertain_and_never_asked_for_again() {
    for scenario in [
        InvitationScenario::Lost,
        InvitationScenario::LostExecutorReply,
        InvitationScenario::CancelledByTheHost,
    ] {
        let setup = setup(scenario).await;
        let created = setup.request(setup.create()).await.unwrap();
        assert_eq!(created, json!({ "type": "teamInvitationUncertain" }));
        let resent = setup.request(setup.resend("team-1")).await.unwrap();
        let expected = json!({
            "type": "teamInvitationAdminUncertain", "action": "resend", "invitationId": "open",
            "pending": true
        });
        assert_eq!(resent, expected);
        assert_eq!(setup.changes().len(), 2);
        setup.runtime.close().await;
    }
}
