use super::operation_fixtures::*;
use super::*;
use crate::http_transport::SerializedHttpExecutor;
use crate::protocol::TeamPageRole;
use async_trait::async_trait;
use serde_json::{json, Value};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum UserScenario {
    #[default]
    Admin,
    WrongUser,
    Forbidden,
    ServerError,
    NetworkFailure,
    RefreshOnce,
    RefreshRefused,
    Hold,
}

struct CurrentUserServer {
    requests: Mutex<Vec<Value>>,
    scenario: UserScenario,
    entered: tokio::sync::Semaphore,
    release: tokio::sync::Semaphore,
}

impl CurrentUserServer {
    fn new(scenario: UserScenario) -> Arc<Self> {
        Arc::new(Self {
            requests: Mutex::new(Vec::new()),
            scenario,
            entered: tokio::sync::Semaphore::new(0),
            release: tokio::sync::Semaphore::new(0),
        })
    }

    fn paths(&self) -> Vec<String> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .map(|request| {
                url::Url::parse(request["url"].as_str().unwrap())
                    .unwrap()
                    .path()
                    .to_owned()
            })
            .collect()
    }

    fn authorizations(&self, path: &str) -> Vec<String> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .filter(|request| {
                url::Url::parse(request["url"].as_str().unwrap())
                    .unwrap()
                    .path()
                    == path
            })
            .filter_map(|request| {
                request["headers"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|header| header["name"] == "Authorization")
                    .map(|header| header["value"].as_str().unwrap().to_owned())
            })
            .collect()
    }
}

fn problem(status: u16, body: Value) -> String {
    let mut response = completed(status, serde_json::to_vec(&body).unwrap());
    response["headers"][0]["value"] = json!("application/problem+json");
    response.to_string()
}

#[async_trait]
impl SerializedHttpExecutor for CurrentUserServer {
    async fn invoke(&self, request: zeroize::Zeroizing<String>) -> Result<String, RuntimeError> {
        let request: Value = serde_json::from_str(&request).unwrap();
        let url = url::Url::parse(request["url"].as_str().unwrap()).unwrap();
        let path = url.path().to_owned();
        self.requests.lock().unwrap().push(request);
        let count = self
            .paths()
            .iter()
            .filter(|candidate| candidate.as_str() == path.as_str())
            .count();
        if path == "/api/v1/sessions/current/refresh" {
            let body = json!({"token":SECOND_TOKEN,"sessionId":"session-1","expiresAt":"2099-01-01T00:00:00Z"});
            return Ok(completed(200, serde_json::to_vec(&body).unwrap()).to_string());
        }
        assert_eq!(path, "/api/v1/users/me", "unexpected Current User route");
        if self.scenario == UserScenario::Hold {
            self.entered.add_permits(1);
            self.release.acquire().await.unwrap().forget();
        }
        match self.scenario {
            UserScenario::NetworkFailure => {
                return Ok(json!({"type":"networkFailure"}).to_string());
            }
            UserScenario::Forbidden => {
                return Ok(json!({
                    "type":"completed", "status":403,
                    "headers":[{"name":"content-type","value":"application/problem+json"},{"name":"Retry-After","value":"7"}],
                    "body":serde_json::to_vec(&json!({
                        "type":"https://bittery.com/problems/forbidden", "title":"Forbidden", "status":403,
                        "code":"FORBIDDEN", "detail":"User read refused", "instance":"/api/v1/users/me",
                        "requestId":"request-403", "retryable":false,
                        "errors":[{"pointer":"/user","code":"not_allowed"}]
                    })).unwrap()
                })
                .to_string());
            }
            UserScenario::ServerError => {
                return Ok(problem(
                    503,
                    json!({
                        "type":"https://bittery.com/problems/unavailable", "title":"Unavailable", "status":503,
                        "code":"SERVICE_UNAVAILABLE", "detail":"Try again", "instance":"/api/v1/users/me",
                        "requestId":"request-503", "retryable":true
                    }),
                ));
            }
            UserScenario::RefreshOnce | UserScenario::RefreshRefused
                if count == 1 || self.scenario == UserScenario::RefreshRefused =>
            {
                return Ok(problem(
                    401,
                    json!({
                        "type":"https://bittery.com/problems/unauthorized", "title":"Unauthorized", "status":401,
                        "code":"UNAUTHORIZED", "detail":"Session expired", "instance":"/api/v1/users/me",
                        "requestId":format!("request-401-{count}"), "retryable":false
                    }),
                ));
            }
            _ => {}
        }
        let id = if self.scenario == UserScenario::WrongUser {
            "wrong-user"
        } else {
            USER
        };
        let body = json!({
            "id": id, "email":"owner@example.test", "name":"Owner", "role":"admin",
            "publicKey":"PUBLIC-NOT-FOR-HOST", "encryptedPrivateKey":"PRIVATE-NOT-FOR-HOST",
            "hasRecoveryKey":true, "createdAt":"2026-01-01T00:00:00Z",
            "secretKeyHint":"A3-ABC", "teamId":"team-1", "teamName":"Runtime Team",
            "teamType":"organization", "teamAvatarUrl":null
        });
        Ok(completed(200, serde_json::to_vec(&body).unwrap()).to_string())
    }
    fn cancel(&self, _: &str) {}
}

async fn setup(scenario: UserScenario) -> (Arc<Runtime>, AccountId, Arc<CurrentUserServer>) {
    let seed = seeded_with_share_item(true).await;
    let server = CurrentUserServer::new(scenario);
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

fn request(account_id: AccountId) -> RuntimeRequest {
    RuntimeRequest::ReadCurrentUser { account_id }
}

#[tokio::test]
async fn current_user_reads_one_exact_route_and_returns_no_key_material() {
    let (runtime, account_id, server) = setup(UserScenario::Admin).await;
    let answer = runtime
        .request(request(account_id), RequestCancellation::new())
        .await
        .unwrap();
    let value = serde_json::to_value(&answer).unwrap();
    assert_eq!(
        value,
        json!({
            "type": "currentUser",
            "user": { "role": "admin", "hasRecoveryKey": true }
        })
    );
    let RuntimeResponse::CurrentUser { user } = answer else {
        panic!("Current User result");
    };
    assert_eq!(user.role, TeamPageRole::Admin);
    assert!(!value.to_string().contains("NOT-FOR-HOST"));
    assert_eq!(server.paths(), vec!["/api/v1/users/me".to_owned()]);
    {
        let requests = server.requests.lock().unwrap();
        assert_eq!(requests[0]["method"], "GET");
        assert!(url::Url::parse(requests[0]["url"].as_str().unwrap())
            .unwrap()
            .query()
            .is_none());
    }
    assert_eq!(
        server.authorizations("/api/v1/users/me"),
        vec![format!("Bearer {FIRST_TOKEN}")]
    );
    runtime.close().await;
}

#[tokio::test]
async fn refuses_a_current_user_answer_for_another_user() {
    let (runtime, account, _) = setup(UserScenario::WrongUser).await;
    let failure = runtime
        .request(request(account), RequestCancellation::new())
        .await
        .unwrap_err();
    assert_eq!(failure.code, RuntimeErrorCode::AuthenticationUnavailable);
    runtime.close().await;
}

#[tokio::test]
async fn maps_typed_problems_and_an_unreachable_server_to_connection_required() {
    let (runtime, account, _) = setup(UserScenario::Forbidden).await;
    let denied = runtime
        .request(request(account), RequestCancellation::new())
        .await
        .unwrap_err();
    assert_eq!(denied.code, RuntimeErrorCode::AccessDenied);
    let problem = denied.team_page_problem.unwrap();
    assert_eq!(problem.status, 403);
    assert_eq!(problem.code, crate::server_contract::ErrorCode::Forbidden);
    assert_eq!(problem.message, "User read refused");
    assert_eq!(problem.request_id, "request-403");
    assert!(!problem.retryable);
    assert_eq!(problem.retry_after_seconds, Some(7));
    assert_eq!(problem.field_errors[0].pointer, "/user");
    runtime.close().await;

    let (runtime, account, _) = setup(UserScenario::ServerError).await;
    let failure = runtime
        .request(request(account), RequestCancellation::new())
        .await
        .unwrap_err();
    assert_eq!(failure.code, RuntimeErrorCode::RetryableTransport);
    assert_eq!(failure.team_page_problem.unwrap().request_id, "request-503");
    runtime.close().await;

    let (runtime, account, server) = setup(UserScenario::NetworkFailure).await;
    let offline = runtime
        .request(request(account), RequestCancellation::new())
        .await
        .unwrap_err();
    assert_eq!(offline.code, RuntimeErrorCode::ConnectionRequired);
    assert!(offline.team_page_problem.is_none());
    assert_eq!(server.paths(), vec!["/api/v1/users/me".to_owned()]);
    runtime.close().await;
}

#[tokio::test]
async fn renews_the_account_session_at_most_once() {
    let (runtime, account, server) = setup(UserScenario::RefreshOnce).await;
    let RuntimeResponse::CurrentUser { user } = runtime
        .request(request(account), RequestCancellation::new())
        .await
        .unwrap()
    else {
        panic!("Current User result");
    };
    assert!(user.has_recovery_key);
    assert_eq!(
        server.paths(),
        vec![
            "/api/v1/users/me".to_owned(),
            "/api/v1/sessions/current/refresh".to_owned(),
            "/api/v1/users/me".to_owned(),
        ]
    );
    assert_eq!(
        server.authorizations("/api/v1/users/me"),
        vec![
            format!("Bearer {FIRST_TOKEN}"),
            format!("Bearer {SECOND_TOKEN}")
        ]
    );
    runtime.close().await;

    let (runtime, account, server) = setup(UserScenario::RefreshRefused).await;
    let failure = runtime
        .request(request(account), RequestCancellation::new())
        .await
        .unwrap_err();
    assert_eq!(failure.code, RuntimeErrorCode::AuthenticationRequired);
    assert_eq!(
        server
            .paths()
            .iter()
            .filter(|path| path.ends_with("/refresh"))
            .count(),
        1
    );
    assert_eq!(
        failure.team_page_problem.unwrap().request_id,
        "request-401-2"
    );
    runtime.close().await;
}

#[tokio::test]
async fn caller_loss_and_lock_retire_a_held_current_user_read() {
    let (runtime, account, server) = setup(UserScenario::Hold).await;
    let cancellation = RequestCancellation::new();
    let read = tokio::spawn({
        let runtime = runtime.clone();
        let account = account.clone();
        let cancellation = cancellation.clone();
        async move { runtime.request(request(account), cancellation).await }
    });
    server.entered.acquire().await.unwrap().forget();
    cancellation.cancel();
    server.release.add_permits(1);
    assert_eq!(
        read.await.unwrap().unwrap_err().code,
        RuntimeErrorCode::Cancelled
    );
    runtime.close().await;

    let (runtime, account, server) = setup(UserScenario::Hold).await;
    let mut read = tokio::spawn({
        let runtime = runtime.clone();
        let account = account.clone();
        async move {
            runtime
                .request(request(account), RequestCancellation::new())
                .await
        }
    });
    server.entered.acquire().await.unwrap().forget();
    let lock = tokio::spawn({
        let runtime = runtime.clone();
        let account = account.clone();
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
    let read_result = tokio::time::timeout(std::time::Duration::from_secs(5), &mut read)
        .await
        .expect("Lock must retire a held Current User read")
        .unwrap();
    assert_eq!(read_result.unwrap_err().code, RuntimeErrorCode::Cancelled);
    server.release.add_permits(1);
    lock.await.unwrap().unwrap();
    runtime.close().await;
}

#[tokio::test]
async fn removing_the_account_cancels_its_held_current_user_read() {
    let (runtime, account, server) = setup(UserScenario::Hold).await;
    let mut read = tokio::spawn({
        let runtime = runtime.clone();
        let account = account.clone();
        async move {
            runtime
                .request(request(account), RequestCancellation::new())
                .await
        }
    });
    server.entered.acquire().await.unwrap().forget();
    let removal = tokio::spawn({
        let runtime = runtime.clone();
        let account = account.clone();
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
    let read_result = tokio::time::timeout(std::time::Duration::from_secs(5), &mut read)
        .await
        .expect("Account removal must retire a held Current User read")
        .unwrap();
    assert_eq!(read_result.unwrap_err().code, RuntimeErrorCode::Cancelled);
    server.release.add_permits(1);
    removal.await.unwrap().unwrap();
    runtime.close().await;
}
