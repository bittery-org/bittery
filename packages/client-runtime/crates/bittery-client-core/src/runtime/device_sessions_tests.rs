use super::operation_fixtures::*;
use super::*;
use crate::http_transport::SerializedHttpExecutor;
use async_trait::async_trait;
use serde_json::{json, Value};

/// The Session `store_session` holds for the seeded Account.
const HELD: &str = "session-1";

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum SessionScenario {
    #[default]
    Listed,
    /// The Server marks no Session current; Core still knows its own.
    Unmarked,
    /// The Server groups this client's Sessions and marks another id current.
    GroupedCurrent,
    /// The Server lists one id twice; no decision about "this Session" is safe then.
    DuplicateId,
    ListOffline,
    MutationOffline,
    MutationForbidden,
    MutationServerError,
    MutationRefreshOnce,
    HoldList,
    HoldMutation,
}

struct SessionServer {
    requests: Mutex<Vec<Value>>,
    scenario: SessionScenario,
    entered: tokio::sync::Semaphore,
    release: tokio::sync::Semaphore,
}

impl SessionServer {
    fn new(scenario: SessionScenario) -> Arc<Self> {
        Arc::new(Self {
            requests: Mutex::new(Vec::new()),
            scenario,
            entered: tokio::sync::Semaphore::new(0),
            release: tokio::sync::Semaphore::new(0),
        })
    }

    fn calls(&self) -> Vec<String> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .map(|request| {
                let url = url::Url::parse(request["url"].as_str().unwrap()).unwrap();
                let query = url
                    .query()
                    .map(|query| format!("?{query}"))
                    .unwrap_or_default();
                format!(
                    "{} {}{query}",
                    request["method"].as_str().unwrap(),
                    url.path()
                )
            })
            .collect()
    }

    fn request(&self, index: usize) -> Value {
        self.requests.lock().unwrap()[index].clone()
    }
}

fn problem(status: u16, code: &str, detail: &str, request_id: &str) -> String {
    let mut response = completed(
        status,
        serde_json::to_vec(&json!({
            "type": "https://bittery.com/problems/test", "title": "Problem", "status": status,
            "code": code, "detail": detail, "instance": "/api/v1/sessions",
            "requestId": request_id, "retryable": status >= 500
        }))
        .unwrap(),
    );
    response["headers"][0]["value"] = json!("application/problem+json");
    response.to_string()
}

fn ok_json(body: Value) -> String {
    completed(200, serde_json::to_vec(&body).unwrap()).to_string()
}

fn session(id: &str, current: bool) -> Value {
    json!({
        "id": id, "deviceName": format!("Device {id}"), "platform": "web",
        "browserName": "Chrome", "lastActiveAt": "2026-09-25T10:00:00Z",
        "createdAt": "2026-09-01T10:00:00Z", "isCurrentSession": current
    })
}

#[async_trait]
impl SerializedHttpExecutor for SessionServer {
    async fn invoke(&self, request: zeroize::Zeroizing<String>) -> Result<String, RuntimeError> {
        let request: Value = serde_json::from_str(&request).unwrap();
        let url = url::Url::parse(request["url"].as_str().unwrap()).unwrap();
        let path = url.path().to_owned();
        let method = request["method"].as_str().unwrap().to_owned();
        let cursor = url
            .query_pairs()
            .find(|(key, _)| key == "cursor")
            .map(|(_, value)| value.into_owned());
        self.requests.lock().unwrap().push(request);
        if path == "/api/v1/sessions/current/refresh" {
            return Ok(ok_json(json!({
                "token": SECOND_TOKEN, "sessionId": HELD, "expiresAt": "2099-01-01T00:00:00Z"
            })));
        }
        if path == "/api/v1/sessions" {
            assert_eq!(method, "GET");
            if self.scenario == SessionScenario::HoldList {
                self.entered.add_permits(1);
                self.release.acquire().await.unwrap().forget();
            }
            if self.scenario == SessionScenario::ListOffline {
                return Ok(json!({"type":"networkFailure"}).to_string());
            }
            let body = match (self.scenario, cursor.as_deref()) {
                (SessionScenario::GroupedCurrent, None) => json!({
                    "items": [session(HELD, false), session("session-grouped", true), session("session-2", false)],
                    "hasMore": false, "nextCursor": null
                }),
                (SessionScenario::DuplicateId, None) => json!({
                    "items": [session(HELD, true), session("session-2", false), session("session-2", false)],
                    "hasMore": false, "nextCursor": null
                }),
                (SessionScenario::Unmarked, None) => json!({
                    "items": [session(HELD, false), session("session-2", false)],
                    "hasMore": false, "nextCursor": null
                }),
                (_, None) => json!({
                    "items": [session(HELD, true), session("session-2", false)],
                    "hasMore": true, "nextCursor": "page-2"
                }),
                (_, Some("page-2")) => json!({
                    "items": [{
                        "id": "session-3", "platform": "ios", "lastActiveAt": "2026-09-20T10:00:00Z",
                        "createdAt": "2026-09-01T10:00:00Z", "isCurrentSession": false
                    }],
                    "hasMore": false, "nextCursor": null
                }),
                (_, Some(other)) => panic!("unexpected Session cursor: {other}"),
            };
            return Ok(ok_json(body));
        }
        assert!(
            path.starts_with("/api/v1/sessions/"),
            "unexpected Session route: {method} {path}"
        );
        assert!(method == "PATCH" || method == "DELETE");
        if self.scenario == SessionScenario::HoldMutation {
            self.entered.add_permits(1);
            self.release.acquire().await.unwrap().forget();
        }
        let mutations = self
            .calls()
            .iter()
            .filter(|call| call.starts_with("PATCH") || call.starts_with("DELETE"))
            .count();
        let answer = match self.scenario {
            SessionScenario::MutationOffline => json!({"type":"networkFailure"}).to_string(),
            SessionScenario::MutationForbidden => {
                problem(403, "FORBIDDEN", "Session change refused", "request-403")
            }
            SessionScenario::MutationServerError => {
                problem(503, "INTERNAL_ERROR", "Try again", "request-503")
            }
            SessionScenario::MutationRefreshOnce if mutations == 1 => {
                problem(401, "UNAUTHORIZED", "Session expired", "request-401")
            }
            _ => ok_json(json!({"success": true})),
        };
        Ok(answer)
    }
    fn cancel(&self, _: &str) {}
}

async fn setup(scenario: SessionScenario) -> (Arc<Runtime>, AccountId, Arc<SessionServer>) {
    let seed = seeded_with_share_item(true).await;
    let server = SessionServer::new(scenario);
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

fn read(account_id: AccountId) -> RuntimeRequest {
    RuntimeRequest::ReadDeviceSessions { account_id }
}

fn rename(account_id: AccountId, session_id: &str, device_name: &str) -> RuntimeRequest {
    RuntimeRequest::RenameDeviceSession {
        account_id,
        session_id: session_id.to_owned(),
        device_name: device_name.to_owned(),
    }
}

fn revoke(account_id: AccountId, session_id: &str) -> RuntimeRequest {
    RuntimeRequest::RevokeDeviceSession {
        account_id,
        session_id: session_id.to_owned(),
    }
}

fn rename_other(account_id: AccountId) -> RuntimeRequest {
    rename(account_id, "session-2", "Laptop")
}

fn revoke_other(account_id: AccountId) -> RuntimeRequest {
    revoke(account_id, "session-2")
}

fn lock(account_id: AccountId) -> RuntimeRequest {
    RuntimeRequest::Lock { account_id }
}

fn remove(account_id: AccountId) -> RuntimeRequest {
    RuntimeRequest::RemoveAccount { account_id }
}

fn body(request: &Value) -> Value {
    let bytes: Vec<u8> = serde_json::from_value(request["body"].clone()).unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

fn header<'a>(request: &'a Value, name: &str) -> Option<&'a str> {
    request["headers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|header| header["name"].as_str().unwrap().eq_ignore_ascii_case(name))
        .map(|header| header["value"].as_str().unwrap())
}

#[test]
fn device_session_requests_parse_from_the_closed_web_protocol() {
    let parsed: RuntimeRequest = serde_json::from_value(json!({
        "type": "renameDeviceSession", "accountId": "account-1",
        "sessionId": "session-2", "deviceName": "Laptop"
    }))
    .unwrap();
    assert_eq!(
        parsed,
        rename(AccountId::from("account-1"), "session-2", "Laptop")
    );
    // A host cannot smuggle a URL, method or credential into the closed request.
    assert!(serde_json::from_value::<RuntimeRequest>(json!({
        "type": "revokeDeviceSession", "accountId": "account-1",
        "sessionId": "session-2", "url": "https://evil.example"
    }))
    .is_err());
    assert!(format!("{parsed:?}").find("Laptop").is_none());
}

#[tokio::test]
async fn the_read_pages_every_session_and_marks_the_held_one_current() {
    let (runtime, account, server) = setup(SessionScenario::Listed).await;
    let RuntimeResponse::DeviceSessions { sessions } = runtime
        .request(read(account), RequestCancellation::new())
        .await
        .unwrap()
    else {
        panic!("Device Sessions result");
    };
    assert_eq!(
        server.calls(),
        vec![
            "GET /api/v1/sessions".to_owned(),
            "GET /api/v1/sessions?cursor=page-2".to_owned(),
        ]
    );
    assert!(header(&server.request(0), "Authorization").is_some());
    let ids: Vec<_> = sessions.iter().map(|session| session.id.as_str()).collect();
    assert_eq!(ids, vec![HELD, "session-2", "session-3"]);
    assert!(sessions[0].is_current_session);
    assert!(!sessions[1].is_current_session);
    assert_eq!(sessions[2].device_name, None);
    assert_eq!(sessions[2].platform, "ios");
    let value = serde_json::to_value(RuntimeResponse::DeviceSessions { sessions }).unwrap();
    assert!(value.to_string().find(FIRST_TOKEN).is_none());
    runtime.close().await;

    // A repeated id is refused rather than guessed at, for the read and every command.
    for request in [
        read as fn(AccountId) -> RuntimeRequest,
        rename_other,
        revoke_other,
    ] {
        let (runtime, account, server) = setup(SessionScenario::DuplicateId).await;
        let failure = runtime
            .request(request(account), RequestCancellation::new())
            .await
            .unwrap_err();
        assert_eq!(failure.code, RuntimeErrorCode::AuthorityMissing);
        assert!(server.calls().iter().all(|call| call.starts_with("GET ")));
        runtime.close().await;
    }

    // The Server's mark is not the only witness: Core knows the Session it holds.
    let (runtime, account, _) = setup(SessionScenario::Unmarked).await;
    let RuntimeResponse::DeviceSessions { sessions } = runtime
        .request(read(account), RequestCancellation::new())
        .await
        .unwrap()
    else {
        panic!("Device Sessions result");
    };
    assert!(sessions[0].is_current_session);
    assert!(!sessions[1].is_current_session);
    runtime.close().await;
}

#[tokio::test]
async fn an_unreachable_server_is_connection_required_for_every_session_request() {
    for request in [
        read as fn(AccountId) -> RuntimeRequest,
        rename_other,
        revoke_other,
    ] {
        let (runtime, account, server) = setup(SessionScenario::ListOffline).await;
        let failure = runtime
            .request(request(account), RequestCancellation::new())
            .await
            .unwrap_err();
        assert_eq!(failure.code, RuntimeErrorCode::ConnectionRequired);
        assert!(failure.team_page_problem.is_none());
        assert_eq!(server.calls(), vec!["GET /api/v1/sessions".to_owned()]);
        runtime.close().await;
    }

    for request in [
        rename_other as fn(AccountId) -> RuntimeRequest,
        revoke_other,
    ] {
        let (runtime, account, _) = setup(SessionScenario::MutationOffline).await;
        let failure = runtime
            .request(request(account), RequestCancellation::new())
            .await
            .unwrap_err();
        assert_eq!(failure.code, RuntimeErrorCode::ConnectionRequired);
        runtime.close().await;
    }
}

#[tokio::test]
async fn rename_sends_one_fixed_merge_patch_and_the_held_session_may_be_renamed() {
    let (runtime, account, server) = setup(SessionScenario::Listed).await;
    let answer = runtime
        .request(
            rename(account.clone(), HELD, "  This laptop  "),
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    assert_eq!(
        answer,
        RuntimeResponse::DeviceSessionRenamed {
            session_id: HELD.to_owned(),
            device_name: "This laptop".to_owned(),
        }
    );
    let calls = server.calls();
    assert_eq!(calls.last().unwrap(), "PATCH /api/v1/sessions/session-1");
    let patch = server.request(calls.len() - 1);
    assert_eq!(
        header(&patch, "Content-Type"),
        Some("application/merge-patch+json")
    );
    assert_eq!(body(&patch), json!({"deviceName": "This laptop"}));

    let answer = runtime
        .request(
            rename(account, "session-2", "Phone"),
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    assert!(matches!(
        answer,
        RuntimeResponse::DeviceSessionRenamed { ref session_id, .. } if session_id == "session-2"
    ));
    runtime.close().await;
}

#[tokio::test]
async fn rename_refuses_an_unlisted_session_or_an_unusable_name_before_patching() {
    let (runtime, account, server) = setup(SessionScenario::Listed).await;
    let failure = runtime
        .request(
            rename(account.clone(), "session-unknown", "Laptop"),
            RequestCancellation::new(),
        )
        .await
        .unwrap_err();
    assert_eq!(failure.code, RuntimeErrorCode::AuthorityMissing);
    let too_long = "x".repeat(101);
    for name in ["   ", too_long.as_str()] {
        let failure = runtime
            .request(
                rename(account.clone(), "session-2", name),
                RequestCancellation::new(),
            )
            .await
            .unwrap_err();
        assert_eq!(failure.code, RuntimeErrorCode::InvariantViolation);
    }
    assert!(server.calls().iter().all(|call| call.starts_with("GET ")));
    runtime.close().await;
}

#[tokio::test]
async fn revoke_deletes_another_listed_session() {
    let (runtime, account, server) = setup(SessionScenario::Listed).await;
    let answer = runtime
        .request(revoke(account, "session-2"), RequestCancellation::new())
        .await
        .unwrap();
    assert_eq!(
        answer,
        RuntimeResponse::DeviceSessionRevoked {
            session_id: "session-2".to_owned()
        }
    );
    assert_eq!(
        server.calls(),
        vec![
            "GET /api/v1/sessions".to_owned(),
            "GET /api/v1/sessions?cursor=page-2".to_owned(),
            "DELETE /api/v1/sessions/session-2".to_owned(),
        ]
    );
    let delete = server.request(2);
    assert!(delete["body"].as_array().unwrap().is_empty());
    assert!(header(&delete, "Content-Type").is_none());
    runtime.close().await;
}

#[tokio::test]
async fn core_refuses_to_revoke_the_current_session_with_a_typed_outcome() {
    // The Session Core holds is refused before any request leaves the Device.
    let (runtime, account, server) = setup(SessionScenario::Listed).await;
    let answer = runtime
        .request(revoke(account, HELD), RequestCancellation::new())
        .await
        .unwrap();
    assert_eq!(
        answer,
        RuntimeResponse::CurrentDeviceSessionRevokeRefused {
            session_id: HELD.to_owned()
        }
    );
    assert!(server.calls().is_empty());
    runtime.close().await;

    // A Session the Server marks current is refused even when the host names another id.
    let (runtime, account, server) = setup(SessionScenario::GroupedCurrent).await;
    let answer = runtime
        .request(
            revoke(account.clone(), "session-grouped"),
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    assert_eq!(
        answer,
        RuntimeResponse::CurrentDeviceSessionRevokeRefused {
            session_id: "session-grouped".to_owned()
        }
    );
    assert_eq!(server.calls(), vec!["GET /api/v1/sessions".to_owned()]);

    // A Session the Server does not list for this User is not revoked either.
    let failure = runtime
        .request(
            revoke(account, "session-unknown"),
            RequestCancellation::new(),
        )
        .await
        .unwrap_err();
    assert_eq!(failure.code, RuntimeErrorCode::AuthorityMissing);
    assert!(server.calls().iter().all(|call| call.starts_with("GET ")));
    runtime.close().await;
}

#[tokio::test]
async fn mutation_problems_stay_typed() {
    let (runtime, account, _) = setup(SessionScenario::MutationForbidden).await;
    let failure = runtime
        .request(revoke(account, "session-2"), RequestCancellation::new())
        .await
        .unwrap_err();
    assert_eq!(failure.code, RuntimeErrorCode::AccessDenied);
    let problem = failure.team_page_problem.unwrap();
    assert_eq!(problem.status, 403);
    assert_eq!(problem.message, "Session change refused");
    assert_eq!(problem.request_id, "request-403");
    runtime.close().await;

    let (runtime, account, _) = setup(SessionScenario::MutationServerError).await;
    let failure = runtime
        .request(
            rename(account, "session-2", "Laptop"),
            RequestCancellation::new(),
        )
        .await
        .unwrap_err();
    assert_eq!(failure.code, RuntimeErrorCode::RetryableTransport);
    assert_eq!(failure.team_page_problem.unwrap().request_id, "request-503");
    runtime.close().await;
}

#[tokio::test]
async fn a_rejected_session_is_renewed_once_and_the_command_repeated() {
    let (runtime, account, server) = setup(SessionScenario::MutationRefreshOnce).await;
    let answer = runtime
        .request(revoke(account, "session-2"), RequestCancellation::new())
        .await
        .unwrap();
    assert!(matches!(
        answer,
        RuntimeResponse::DeviceSessionRevoked { .. }
    ));
    let calls = server.calls();
    assert_eq!(
        calls
            .iter()
            .filter(|call| call.ends_with("/current/refresh"))
            .count(),
        1
    );
    assert_eq!(
        calls
            .iter()
            .filter(|call| call.starts_with("DELETE"))
            .count(),
        2
    );
    let last = server.request(calls.len() - 1);
    assert_eq!(
        header(&last, "Authorization"),
        Some(format!("Bearer {SECOND_TOKEN}").as_str())
    );
    runtime.close().await;
}

async fn held(
    scenario: SessionScenario,
    request: RuntimeRequest,
) -> (
    Arc<Runtime>,
    AccountId,
    Arc<SessionServer>,
    tokio::task::JoinHandle<Result<RuntimeResponse, RuntimeError>>,
    RequestCancellation,
) {
    let (runtime, account, server) = setup(scenario).await;
    let cancellation = RequestCancellation::new();
    let task = tokio::spawn({
        let runtime = runtime.clone();
        let cancellation = cancellation.clone();
        async move { runtime.request(request, cancellation).await }
    });
    server.entered.acquire().await.unwrap().forget();
    (runtime, account, server, task, cancellation)
}

#[tokio::test]
async fn caller_loss_lock_and_account_removal_retire_a_held_session_read() {
    let account = AccountId::from(ACCOUNT);
    let (runtime, _, server, task, cancellation) =
        held(SessionScenario::HoldList, read(account.clone())).await;
    cancellation.cancel();
    server.release.add_permits(1);
    assert_eq!(
        task.await.unwrap().unwrap_err().code,
        RuntimeErrorCode::Cancelled
    );
    runtime.close().await;

    for retire in [lock as fn(AccountId) -> RuntimeRequest, remove] {
        let (runtime, account, server, mut task, _) =
            held(SessionScenario::HoldList, read(account.clone())).await;
        let retirement = tokio::spawn({
            let runtime = runtime.clone();
            let account = account.clone();
            async move {
                runtime
                    .request(retire(account), RequestCancellation::new())
                    .await
            }
        });
        let result = tokio::time::timeout(std::time::Duration::from_secs(5), &mut task)
            .await
            .expect("retirement must retire a held Session read")
            .unwrap();
        assert_eq!(result.unwrap_err().code, RuntimeErrorCode::Cancelled);
        server.release.add_permits(1);
        retirement.await.unwrap().unwrap();
        runtime.close().await;
    }
}

#[tokio::test]
async fn lock_retires_a_held_session_command_before_it_publishes() {
    let account = AccountId::from(ACCOUNT);
    let (runtime, account, server, mut task, _) = held(
        SessionScenario::HoldMutation,
        revoke(account.clone(), "session-2"),
    )
    .await;
    let lock = tokio::spawn({
        let runtime = runtime.clone();
        let account = account.clone();
        async move {
            runtime
                .request(lock(account), RequestCancellation::new())
                .await
        }
    });
    let result = tokio::time::timeout(std::time::Duration::from_secs(5), &mut task)
        .await
        .expect("Lock must retire a held Session command")
        .unwrap();
    assert_eq!(result.unwrap_err().code, RuntimeErrorCode::Cancelled);
    server.release.add_permits(1);
    lock.await.unwrap().unwrap();
    runtime.close().await;
}
