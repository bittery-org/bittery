use super::operation_fixtures::*;
use super::*;
use crate::http_transport::SerializedHttpExecutor;
use crate::protocol::{TeamMemberShareLinkStatus, TeamPageRole};
use crate::server_contract::{ErrorCode, VaultRole};
use async_trait::async_trait;
use serde_json::{json, Value};

const CURRENT: &str = "/api/v1/teams/current";
const TEAM: &str = "/api/v1/teams/team-1";
const MEMBERS: &str = "/api/v1/teams/team-1/members";
const ACCESS: &str = "/api/v1/teams/team-1/members/member-2/access";
const VAULT_MEMBER: &str = "/api/v1/vaults/vault-1/members/member-2";
const TEAM_IMAGE: &str = "/api/v1/teams/team-1/image";
const VAULT_IMAGE: &str = "/api/v1/vaults/vault-1/image";
const CONVERSION: &str = "/api/v1/vaults/vault-1/type-conversions";
const TEST_MAILS: &str = "/api/v1/test-mails";
const REFRESH: &str = "/api/v1/sessions/current/refresh";
const MEMBER: &str = "member-2";
const STRANGER_ACCESS: &str = "/api/v1/teams/team-1/members/someone-else/access";

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum AdminScenario {
    #[default]
    Answered,
    NoTeam,
    OtherTeam,
    NetworkFailure,
    Forbidden,
    BadRequest,
    RefreshOnce,
    EndlessMembers,
    NegativeCount,
    NotConfirmed,
    Hold(&'static str, &'static str),
}

struct AdminServer {
    requests: Mutex<Vec<Value>>,
    scenario: AdminScenario,
    entered: tokio::sync::Semaphore,
    release: tokio::sync::Semaphore,
}

impl AdminServer {
    fn new(scenario: AdminScenario) -> Arc<Self> {
        Arc::new(Self {
            requests: Mutex::new(Vec::new()),
            scenario,
            entered: tokio::sync::Semaphore::new(0),
            release: tokio::sync::Semaphore::new(0),
        })
    }

    /// `METHOD path` for every request, in order.
    fn calls(&self) -> Vec<String> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .map(|request| format!("{} {}", method(request), path(request)))
            .collect()
    }

    fn only(&self, expected_method: &str, expected_path: &str) -> Value {
        let requests = self.requests.lock().unwrap();
        let matching: Vec<&Value> = requests
            .iter()
            .filter(|request| method(request) == expected_method && path(request) == expected_path)
            .collect();
        assert_eq!(
            matching.len(),
            1,
            "{expected_method} {expected_path} was requested once"
        );
        matching[0].clone()
    }
}

fn method(request: &Value) -> String {
    request["method"].as_str().unwrap().to_owned()
}

fn path(request: &Value) -> String {
    url::Url::parse(request["url"].as_str().unwrap())
        .unwrap()
        .path()
        .to_owned()
}

fn header<'a>(request: &'a Value, name: &str) -> Option<&'a str> {
    request["headers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|header| header["name"].as_str().unwrap().eq_ignore_ascii_case(name))
        .map(|header| header["value"].as_str().unwrap())
}

fn body(request: &Value) -> Vec<u8> {
    serde_json::from_value(request["body"].clone()).unwrap()
}

fn problem(status: u16, code: &str, detail: &str, request_id: &str) -> String {
    let mut response = completed(
        status,
        serde_json::to_vec(&json!({
            "type": "https://bittery.com/problems/team", "title": "Team", "status": status,
            "code": code, "detail": detail, "instance": TEAM,
            "requestId": request_id, "retryable": false
        }))
        .unwrap(),
    );
    response["headers"][0]["value"] = json!("application/problem+json");
    response.to_string()
}

fn summary(id: &str) -> Value {
    json!({"id": id, "name": "Runtime Team", "teamType": "organization", "ownerId": USER,
        "role": "owner", "memberCount": "2", "createdAt": "2026-01-01T00:00:00Z"})
}

#[async_trait]
impl SerializedHttpExecutor for AdminServer {
    async fn invoke(&self, request: zeroize::Zeroizing<String>) -> Result<String, RuntimeError> {
        let request: Value = serde_json::from_str(&request).unwrap();
        let method = method(&request);
        let path = path(&request);
        self.requests.lock().unwrap().push(request);
        let total = self.requests.lock().unwrap().len();
        let same = self
            .calls()
            .iter()
            .filter(|call| **call == format!("{method} {path}"))
            .count();
        if matches!(self.scenario, AdminScenario::Hold(held_method, held_path)
            if held_method == method && held_path == path)
        {
            self.entered.add_permits(1);
            self.release.acquire().await.unwrap().forget();
        }
        let command = method != "GET";
        if path != REFRESH {
            match self.scenario {
                AdminScenario::NetworkFailure => {
                    return Ok(json!({"type": "networkFailure"}).to_string());
                }
                AdminScenario::Forbidden if command || path == ACCESS => {
                    return Ok(problem(
                        403,
                        "FORBIDDEN",
                        "Only the team owner can delete the team",
                        "request-403",
                    ));
                }
                AdminScenario::BadRequest if command => {
                    return Ok(problem(
                        400,
                        "BAD_REQUEST",
                        "Team name is not allowed",
                        "request-400",
                    ));
                }
                // Only the request's first attempt is refused: one renewal must suffice.
                AdminScenario::RefreshOnce if total == 1 => {
                    return Ok(problem(
                        401,
                        "UNAUTHORIZED",
                        "Session expired",
                        "request-401",
                    ));
                }
                _ => {}
            }
        }
        let body = match (method.as_str(), path.as_str()) {
            ("GET", CURRENT) => match self.scenario {
                AdminScenario::NoTeam => return Ok(completed(404, Vec::new()).to_string()),
                AdminScenario::OtherTeam => summary("team-2"),
                _ => summary("team-1"),
            },
            ("GET", TEAM) => json!({
                "id": "team-1", "name": "Runtime Team", "teamType": "organization",
                "ownerId": USER, "ownerName": "Owner", "userRole": "owner", "memberCount": "2",
                "createdAt": "2026-01-01T00:00:00Z", "updatedAt": "2026-01-02T00:00:00Z"
            }),
            ("GET", MEMBERS) => {
                if self.scenario == AdminScenario::EndlessMembers {
                    json!({"items": [], "hasMore": true, "nextCursor": format!("cursor-{same}")})
                } else {
                    json!({"items": [
                        {"userId": USER, "name": "Owner", "email": "owner@example.test",
                            "role": "owner", "joinedAt": "2026-01-01T00:00:00Z", "skippedVaults": []},
                        {"userId": MEMBER, "name": "Member", "email": "member@example.test",
                            "role": "member", "joinedAt": "2026-01-03T00:00:00Z", "skippedVaults": []}
                    ], "hasMore": false, "nextCursor": null})
                }
            }
            ("POST", TEST_MAILS) => json!({ "outcome": "signInRefused" }),
            ("GET", ACCESS) => {
                let item_count = if self.scenario == AdminScenario::NegativeCount {
                    -1
                } else {
                    3
                };
                json!({
                    "vaults": [{"id": "vault-1", "name": "Shared", "vaultType": "team",
                        "role": "read-only", "grantedAt": "2026-01-04T00:00:00Z",
                        "itemCount": item_count}],
                    "devices": [{"id": "device-1", "deviceName": null, "browserName": "Firefox",
                        "osName": "Linux", "platform": "web", "maskedIp": "192.0.2.x",
                        "createdAt": "2026-01-03T00:00:00Z",
                        "lastActiveAt": "2026-01-05T00:00:00Z",
                        "expiresAt": "2026-02-05T00:00:00Z"}],
                    "shareLinks": [{"id": "link-1", "itemId": "item-PRIVATE-ID",
                        "status": "active", "accessMode": "anyone", "accessCount": 2,
                        "maxAccessCount": null, "expiresAt": "2026-03-01T00:00:00Z",
                        "createdAt": "2026-01-06T00:00:00Z", "isExpired": false,
                        "lastAccessedAt": null}],
                    "shareLinkTotal": 4,
                    "activeShareLinkCount": 1
                })
            }
            // The Server's own answer for a User who is not on the Team.
            ("GET", STRANGER_ACCESS) => {
                return Ok(problem(404, "NOT_FOUND", "Member not found", "request-404"));
            }
            ("PATCH", TEAM)
            | ("PATCH", VAULT_MEMBER)
            | ("PUT" | "DELETE", TEAM_IMAGE | VAULT_IMAGE)
            | ("POST", CONVERSION) => {
                json!({"success": self.scenario != AdminScenario::NotConfirmed})
            }
            ("POST", REFRESH) => json!({
                "token": SECOND_TOKEN, "sessionId": "session-1", "expiresAt": "2099-01-01T00:00:00Z"
            }),
            _ => panic!("unexpected Team administration route: {method} {path}"),
        };
        Ok(completed(200, serde_json::to_vec(&body).unwrap()).to_string())
    }
    fn cancel(&self, _: &str) {}
}

async fn setup(scenario: AdminScenario) -> (Arc<Runtime>, AccountId, Arc<AdminServer>) {
    let seed = seeded_with_share_item(true).await;
    let server = AdminServer::new(scenario);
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

fn read_admin(account_id: AccountId) -> RuntimeRequest {
    RuntimeRequest::ReadTeamAdmin { account_id }
}

fn read_member_access(account_id: AccountId) -> RuntimeRequest {
    RuntimeRequest::ReadTeamMemberAccess {
        account_id,
        user_id: MEMBER.to_owned(),
    }
}

fn rename(account_id: AccountId) -> RuntimeRequest {
    RuntimeRequest::UpdateTeam {
        account_id,
        team_id: "team-1".to_owned(),
        name: "Renamed Team".to_owned(),
    }
}

fn change_role(account_id: AccountId) -> RuntimeRequest {
    RuntimeRequest::UpdateVaultMemberRole {
        account_id,
        vault_id: "vault-1".to_owned(),
        user_id: MEMBER.to_owned(),
        role: VaultRole::ReadOnly,
    }
}

fn send_test_mail(account_id: AccountId) -> RuntimeRequest {
    RuntimeRequest::SendTestMail { account_id }
}

#[tokio::test]
async fn a_test_mail_names_no_address_and_reports_what_the_server_says() {
    let (runtime, account, server) = setup(AdminScenario::RefreshOnce).await;
    let answer = runtime
        .request(send_test_mail(account), RequestCancellation::new())
        .await
        .unwrap();

    assert_eq!(
        serde_json::to_value(&answer).unwrap(),
        json!({ "type": "testMail", "outcome": "signInRefused" })
    );
    let send = format!("POST {TEST_MAILS}");
    assert_eq!(
        server.calls(),
        [send.clone(), format!("POST {REFRESH}"), send]
    );
    let requests = server.requests.lock().unwrap().clone();
    assert!(body(&requests[2]).is_empty());
    runtime.close().await;
}

/// A picture is `00 ff 0a` here: Core passes bytes on and never judges them.
fn picture_and_type_commands(account_id: &AccountId) -> Vec<RuntimeRequest> {
    let account_id = || account_id.clone();
    let (team_id, vault_id) = (|| "team-1".to_owned(), || "vault-1".to_owned());
    let image = || "AP8K".to_owned();
    let convert = |vault_type| RuntimeRequest::ConvertVaultType {
        account_id: account_id(),
        vault_id: vault_id(),
        vault_type,
    };
    vec![
        RuntimeRequest::SetTeamImage {
            account_id: account_id(),
            team_id: team_id(),
            image: image(),
        },
        RuntimeRequest::RemoveTeamImage {
            account_id: account_id(),
            team_id: team_id(),
        },
        RuntimeRequest::SetVaultImage {
            account_id: account_id(),
            vault_id: vault_id(),
            image: image(),
        },
        RuntimeRequest::RemoveVaultImage {
            account_id: account_id(),
            vault_id: vault_id(),
        },
        convert(crate::CreateVaultType::Shared),
        convert(crate::CreateVaultType::Personal),
    ]
}

fn every_request(account_id: &AccountId) -> Vec<RuntimeRequest> {
    let mut requests = picture_and_type_commands(account_id);
    requests.extend([
        read_admin(account_id.clone()),
        read_member_access(account_id.clone()),
        rename(account_id.clone()),
        change_role(account_id.clone()),
        send_test_mail(account_id.clone()),
    ]);
    requests
}

#[tokio::test]
async fn pictures_and_conversions_are_one_request_each() {
    let (runtime, account, server) = setup(AdminScenario::Answered).await;
    let mut answers = Vec::new();
    for request in picture_and_type_commands(&account) {
        answers.push(
            runtime
                .request(request, RequestCancellation::new())
                .await
                .unwrap(),
        );
    }

    let team = RuntimeResponse::TeamUpdated {
        team_id: "team-1".to_owned(),
    };
    let vault = RuntimeResponse::VaultChanged {
        vault_id: "vault-1".to_owned(),
    };
    assert_eq!(answers[..2], [team.clone(), team]);
    assert!(answers[2..].iter().all(|answer| *answer == vault));
    let sent: Vec<_> = server
        .requests
        .lock()
        .unwrap()
        .iter()
        .map(|request| {
            (
                format!("{} {}", method(request), path(request)),
                header(request, "Content-Type").map(str::to_owned),
                body(request),
            )
        })
        .collect();
    let binary = || Some("application/octet-stream".to_owned());
    let json = || Some("application/json".to_owned());
    assert_eq!(
        sent,
        [
            (format!("PUT {TEAM_IMAGE}"), binary(), vec![0, 255, 10]),
            (format!("DELETE {TEAM_IMAGE}"), None, vec![]),
            (format!("PUT {VAULT_IMAGE}"), binary(), vec![0, 255, 10]),
            (format!("DELETE {VAULT_IMAGE}"), None, vec![]),
            (
                format!("POST {CONVERSION}"),
                json(),
                br#"{"targetType":"team"}"#.to_vec()
            ),
            (
                format!("POST {CONVERSION}"),
                json(),
                br#"{"targetType":"personal"}"#.to_vec()
            ),
        ]
    );
    runtime.close().await;
}

#[tokio::test]
async fn the_admin_read_reuses_the_team_routes() {
    let (runtime, account, server) = setup(AdminScenario::Answered).await;
    let RuntimeResponse::TeamAdmin { admin } = runtime
        .request(read_admin(account), RequestCancellation::new())
        .await
        .unwrap()
    else {
        panic!("Team admin result");
    };
    let team = admin.team.unwrap();
    assert_eq!(team.id, "team-1");
    assert_eq!(team.user_role, TeamPageRole::Owner);
    assert_eq!(admin.members.len(), 2);
    assert_eq!(admin.members[1].role, TeamPageRole::Member);
    assert_eq!(
        server.calls(),
        vec![
            format!("GET {CURRENT}"),
            format!("GET {TEAM}"),
            format!("GET {MEMBERS}")
        ]
    );
    for request in server.requests.lock().unwrap().iter() {
        assert_eq!(
            header(request, "Authorization"),
            Some(format!("Bearer {FIRST_TOKEN}").as_str())
        );
        assert!(body(request).is_empty());
    }
    runtime.close().await;
}

#[tokio::test]
async fn member_access_reads_the_current_team_then_one_members_access() {
    let (runtime, account, server) = setup(AdminScenario::Answered).await;
    let answer = runtime
        .request(read_member_access(account), RequestCancellation::new())
        .await
        .unwrap();
    let wire = serde_json::to_value(&answer).unwrap();
    assert_eq!(wire["type"], "teamMemberAccess");
    let shared = &wire["access"]["shareLinks"][0];
    assert!(
        shared.get("itemId").is_none(),
        "only projected fields cross"
    );
    assert!(!wire.to_string().contains("item-PRIVATE-ID"));
    let RuntimeResponse::TeamMemberAccess { access } = answer else {
        panic!("Team member access result");
    };
    assert_eq!(access.user_id, MEMBER);
    assert_eq!(access.vaults[0].role, VaultRole::ReadOnly);
    assert_eq!(access.vaults[0].item_count, 3);
    assert_eq!(access.devices[0].browser_name.as_deref(), Some("Firefox"));
    assert_eq!(access.devices[0].device_name, None);
    assert_eq!(
        access.share_links[0].status,
        TeamMemberShareLinkStatus::Active
    );
    assert_eq!(access.share_links[0].access_count, 2);
    assert_eq!(access.share_link_total, 4);
    assert_eq!(access.active_share_link_count, 1);
    assert_eq!(
        server.calls(),
        vec![format!("GET {CURRENT}"), format!("GET {ACCESS}")]
    );
    runtime.close().await;
}

#[tokio::test]
async fn a_member_outside_the_team_is_authority_missing() {
    let (runtime, account, server) = setup(AdminScenario::Answered).await;
    let error = runtime
        .request(
            RuntimeRequest::ReadTeamMemberAccess {
                account_id: account,
                user_id: "someone-else".to_owned(),
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::AuthorityMissing);
    assert_eq!(error.team_page_problem.unwrap().status, 404);
    assert_eq!(
        server.calls(),
        vec![format!("GET {CURRENT}"), format!("GET {STRANGER_ACCESS}")]
    );
    runtime.close().await;

    let (runtime, account, server) = setup(AdminScenario::NoTeam).await;
    let RuntimeResponse::TeamAdmin { admin } = runtime
        .request(read_admin(account.clone()), RequestCancellation::new())
        .await
        .unwrap()
    else {
        panic!("Team admin result");
    };
    assert!(admin.team.is_none());
    assert!(admin.members.is_empty());
    let error = runtime
        .request(read_member_access(account), RequestCancellation::new())
        .await
        .unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::AuthorityMissing);
    assert_eq!(
        server.calls(),
        vec![format!("GET {CURRENT}"), format!("GET {CURRENT}")]
    );
    runtime.close().await;
}

#[tokio::test]
async fn member_pagination_keeps_the_team_page_bound() {
    let (runtime, account, server) = setup(AdminScenario::EndlessMembers).await;
    let error = runtime
        .request(read_admin(account), RequestCancellation::new())
        .await
        .unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::AuthenticationUnavailable);
    let pages = server
        .calls()
        .iter()
        .filter(|call| **call == format!("GET {MEMBERS}"))
        .count();
    assert_eq!(pages, 64);
    runtime.close().await;
}

#[tokio::test]
async fn commands_send_fixed_routes_and_merge_patch_bodies() {
    let (runtime, account, server) = setup(AdminScenario::Answered).await;
    let answer = runtime
        .request(
            RuntimeRequest::UpdateTeam {
                account_id: account.clone(),
                team_id: "team-1".to_owned(),
                name: "  Renamed Team  ".to_owned(),
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    assert_eq!(
        answer,
        RuntimeResponse::TeamUpdated {
            team_id: "team-1".to_owned()
        }
    );
    let patch = server.only("PATCH", TEAM);
    assert_eq!(
        header(&patch, "Content-Type"),
        Some("application/merge-patch+json")
    );
    assert_eq!(
        header(&patch, "Authorization"),
        Some(format!("Bearer {FIRST_TOKEN}").as_str())
    );
    // Only the name: an explicit `imageKey: null` would clear the Team avatar.
    assert_eq!(
        serde_json::from_slice::<Value>(&body(&patch)).unwrap(),
        json!({"name": "Renamed Team"})
    );

    let answer = runtime
        .request(change_role(account), RequestCancellation::new())
        .await
        .unwrap();
    assert_eq!(
        answer,
        RuntimeResponse::VaultMemberRoleUpdated {
            vault_id: "vault-1".to_owned(),
            user_id: MEMBER.to_owned(),
            role: VaultRole::ReadOnly,
        }
    );
    let role = server.only("PATCH", VAULT_MEMBER);
    assert_eq!(
        header(&role, "Content-Type"),
        Some("application/merge-patch+json")
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&body(&role)).unwrap(),
        json!({"role": "read-only"})
    );

    // Renaming confirms first that the Team is still current; the role command needs no read.
    assert_eq!(
        server.calls(),
        vec![
            format!("GET {CURRENT}"),
            format!("PATCH {TEAM}"),
            format!("PATCH {VAULT_MEMBER}"),
        ]
    );
    runtime.close().await;
}

#[tokio::test]
async fn invalid_command_input_never_reaches_the_server() {
    let (runtime, account, server) = setup(AdminScenario::Answered).await;
    let long_name = "n".repeat(201);
    let long_id = "t".repeat(129);
    let mut refused = Vec::new();
    for name in ["", "   ", "bad\nname", long_name.as_str()] {
        refused.push(RuntimeRequest::UpdateTeam {
            account_id: account.clone(),
            team_id: "team-1".to_owned(),
            name: name.to_owned(),
        });
    }
    for team_id in ["", "..", "team/1", "team 1", long_id.as_str()] {
        refused.push(RuntimeRequest::UpdateTeam {
            account_id: account.clone(),
            team_id: team_id.to_owned(),
            name: "Renamed Team".to_owned(),
        });
    }
    refused.push(RuntimeRequest::UpdateVaultMemberRole {
        account_id: account.clone(),
        vault_id: "vault-1".to_owned(),
        user_id: MEMBER.to_owned(),
        role: VaultRole::Owner,
    });
    refused.push(RuntimeRequest::UpdateVaultMemberRole {
        account_id: account.clone(),
        vault_id: "vault-1?role=owner".to_owned(),
        user_id: MEMBER.to_owned(),
        role: VaultRole::Member,
    });
    refused.push(RuntimeRequest::ReadTeamMemberAccess {
        account_id: account.clone(),
        user_id: "../../users/me".to_owned(),
    });
    for (vault_id, image) in [("vault-1", ""), ("vault-1", "no base64!"), ("..", "AP8K")] {
        refused.push(RuntimeRequest::SetVaultImage {
            account_id: account.clone(),
            vault_id: vault_id.to_owned(),
            image: image.to_owned(),
        });
    }
    for request in refused {
        let error = runtime
            .request(request, RequestCancellation::new())
            .await
            .unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::InvariantViolation);
    }
    // A 200-character name is accepted as is.
    runtime
        .request(
            RuntimeRequest::UpdateTeam {
                account_id: account.clone(),
                team_id: "team-1".to_owned(),
                name: "n".repeat(200),
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    let before = server.calls().len();

    let own = runtime
        .request(
            RuntimeRequest::UpdateVaultMemberRole {
                account_id: account,
                vault_id: "vault-1".to_owned(),
                user_id: USER.to_owned(),
                role: VaultRole::Admin,
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap_err();
    assert_eq!(own.code, RuntimeErrorCode::AccessDenied);
    assert_eq!(server.calls().len(), before);
    assert_eq!(
        server.calls(),
        vec![format!("GET {CURRENT}"), format!("PATCH {TEAM}")]
    );
    runtime.close().await;
}

#[tokio::test]
async fn a_team_that_is_no_longer_current_is_never_changed() {
    let (runtime, account, server) = setup(AdminScenario::OtherTeam).await;
    let error = runtime
        .request(rename(account), RequestCancellation::new())
        .await
        .unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::AuthorityMissing);
    assert_eq!(server.calls(), vec![format!("GET {CURRENT}")]);
    runtime.close().await;
}

#[tokio::test]
async fn an_unreachable_server_is_connection_required_for_reads_and_commands() {
    let (runtime, account, server) = setup(AdminScenario::NetworkFailure).await;
    for request in every_request(&account) {
        let error = runtime
            .request(request, RequestCancellation::new())
            .await
            .unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::ConnectionRequired);
        assert!(error.team_page_problem.is_none());
    }
    // Nothing was queued: each request was attempted exactly once.
    assert_eq!(server.calls().len(), every_request(&account).len());
    runtime.close().await;
}

#[tokio::test]
async fn refusals_keep_the_typed_server_problem() {
    let (runtime, account, _) = setup(AdminScenario::Forbidden).await;
    for request in [
        read_member_access(account.clone()),
        rename(account.clone()),
        change_role(account),
    ] {
        let error = runtime
            .request(request, RequestCancellation::new())
            .await
            .unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::AccessDenied);
        let problem = error.team_page_problem.unwrap();
        assert_eq!(problem.status, 403);
        assert_eq!(problem.code, ErrorCode::Forbidden);
        assert_eq!(problem.request_id, "request-403");
    }
    runtime.close().await;

    let (runtime, account, _) = setup(AdminScenario::BadRequest).await;
    let error = runtime
        .request(rename(account), RequestCancellation::new())
        .await
        .unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::AuthenticationUnavailable);
    let problem = error.team_page_problem.unwrap();
    assert_eq!(problem.code, ErrorCode::BadRequest);
    assert_eq!(problem.message, "Team name is not allowed");
    runtime.close().await;
}

#[tokio::test]
async fn an_unapplied_change_or_a_negative_count_is_refused() {
    // `{"success": false}` is the shared success-command answer for "not applied".
    let (runtime, account, _) = setup(AdminScenario::NotConfirmed).await;
    for request in [rename(account.clone()), change_role(account)] {
        let error = runtime
            .request(request, RequestCancellation::new())
            .await
            .unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::AuthorityMissing);
        assert_eq!(error.message, "Team administration change was not applied");
    }
    runtime.close().await;

    let (runtime, account, _) = setup(AdminScenario::NegativeCount).await;
    let error = runtime
        .request(read_member_access(account), RequestCancellation::new())
        .await
        .unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::AuthenticationUnavailable);
    runtime.close().await;
}

#[tokio::test]
async fn a_rejected_session_is_renewed_at_most_once_per_request() {
    let (runtime, account, server) = setup(AdminScenario::RefreshOnce).await;
    let RuntimeResponse::TeamAdmin { .. } = runtime
        .request(read_admin(account), RequestCancellation::new())
        .await
        .unwrap()
    else {
        panic!("Team admin result");
    };
    assert_eq!(
        server.calls(),
        vec![
            format!("GET {CURRENT}"),
            format!("POST {REFRESH}"),
            format!("GET {CURRENT}"),
            format!("GET {TEAM}"),
            format!("GET {MEMBERS}"),
        ]
    );
    runtime.close().await;

    let (runtime, account, server) = setup(AdminScenario::RefreshOnce).await;
    runtime
        .request(change_role(account), RequestCancellation::new())
        .await
        .unwrap();
    assert_eq!(
        server.calls(),
        vec![
            format!("PATCH {VAULT_MEMBER}"),
            format!("POST {REFRESH}"),
            format!("PATCH {VAULT_MEMBER}"),
        ]
    );
    {
        let requests = server.requests.lock().unwrap();
        assert_eq!(
            header(&requests[2], "Authorization"),
            Some(format!("Bearer {SECOND_TOKEN}").as_str())
        );
    }
    runtime.close().await;
}

async fn held(
    held_method: &'static str,
    held_path: &'static str,
    request: fn(AccountId) -> RuntimeRequest,
) -> (
    Arc<Runtime>,
    AccountId,
    Arc<AdminServer>,
    tokio::task::JoinHandle<Result<RuntimeResponse, RuntimeError>>,
    RequestCancellation,
) {
    let (runtime, account, server) = setup(AdminScenario::Hold(held_method, held_path)).await;
    let cancellation = RequestCancellation::new();
    let task = tokio::spawn({
        let runtime = runtime.clone();
        let request = request(account.clone());
        let cancellation = cancellation.clone();
        async move { runtime.request(request, cancellation).await }
    });
    server.entered.acquire().await.unwrap().forget();
    (runtime, account, server, task, cancellation)
}

type HeldCase = (&'static str, &'static str, fn(AccountId) -> RuntimeRequest);

const HELD: [HeldCase; 3] = [
    ("GET", MEMBERS, read_admin),
    ("PATCH", TEAM, rename),
    ("PATCH", VAULT_MEMBER, change_role),
];

#[tokio::test]
async fn caller_loss_retires_a_held_read_or_command() {
    for (held_method, held_path, request) in HELD {
        let (runtime, _, server, task, cancellation) = held(held_method, held_path, request).await;
        cancellation.cancel();
        server.release.add_permits(1);
        assert_eq!(
            task.await.unwrap().unwrap_err().code,
            RuntimeErrorCode::Cancelled
        );
        runtime.close().await;
    }
}

#[tokio::test]
async fn lock_retires_a_held_read_or_command() {
    for (held_method, held_path, request) in HELD {
        let (runtime, account, server, mut task, _) = held(held_method, held_path, request).await;
        let lock = tokio::spawn({
            let runtime = runtime.clone();
            async move {
                runtime
                    .request(
                        RuntimeRequest::Lock {
                            account_id: account,
                        },
                        RequestCancellation::new(),
                    )
                    .await
            }
        });
        let result = tokio::time::timeout(std::time::Duration::from_secs(5), &mut task)
            .await
            .expect("Lock must retire a held Team administration request")
            .unwrap();
        assert_eq!(result.unwrap_err().code, RuntimeErrorCode::Cancelled);
        server.release.add_permits(1);
        lock.await.unwrap().unwrap();
        runtime.close().await;
    }
}

#[tokio::test]
async fn removing_the_account_retires_a_held_read_or_command() {
    for (held_method, held_path, request) in HELD {
        let (runtime, account, server, mut task, _) = held(held_method, held_path, request).await;
        let removal = tokio::spawn({
            let runtime = runtime.clone();
            async move {
                runtime
                    .request(
                        RuntimeRequest::RemoveAccount {
                            account_id: account,
                        },
                        RequestCancellation::new(),
                    )
                    .await
            }
        });
        let result = tokio::time::timeout(std::time::Duration::from_secs(5), &mut task)
            .await
            .expect("Account removal must retire a held Team administration request")
            .unwrap();
        assert_eq!(result.unwrap_err().code, RuntimeErrorCode::Cancelled);
        server.release.add_permits(1);
        removal.await.unwrap().unwrap();
        runtime.close().await;
    }
}

#[tokio::test]
async fn a_locked_account_reads_and_changes_nothing() {
    let (runtime, account, server) = setup(AdminScenario::Answered).await;
    runtime
        .request(
            RuntimeRequest::Lock {
                account_id: account.clone(),
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    for request in every_request(&account) {
        let error = runtime
            .request(request, RequestCancellation::new())
            .await
            .unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::AuthenticationRequired);
    }
    assert!(server.calls().is_empty());
    runtime.close().await;
}
