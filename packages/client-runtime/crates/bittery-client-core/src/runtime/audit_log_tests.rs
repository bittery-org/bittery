use super::operation_fixtures::*;
use super::*;
use crate::http_transport::SerializedHttpExecutor;
use crate::protocol::{
    AuditActionGroup, AuditActionGroupFilter, AuditEventResult, AuditEventSource, AuditLogData,
    AuditLogQuery, AuditResultFilter,
};
use crate::server_contract::ErrorCode;
use async_trait::async_trait;
use serde_json::{json, Value};

const AUDIT: &str = "/api/v1/audit-events";
const REFRESH: &str = "/api/v1/sessions/current/refresh";

#[derive(Clone, Copy, PartialEq, Eq)]
enum AuditScenario {
    /// The Server holds this many matching events and pages them honestly.
    Events(usize),
    RepeatedCursor,
    OversizedCursor,
    EndlessCursor,
    OversizedPage,
    NetworkFailure,
    Forbidden,
    RefreshOnce,
    HoldFirstPage,
    /// One full page whose `nextCursor` is empty: the end of the log.
    EmptyFinalCursor,
}

struct AuditServer {
    requests: Mutex<Vec<Value>>,
    scenario: AuditScenario,
    entered: tokio::sync::Semaphore,
    release: tokio::sync::Semaphore,
}

impl AuditServer {
    fn new(scenario: AuditScenario) -> Arc<Self> {
        Arc::new(Self {
            requests: Mutex::new(Vec::new()),
            scenario,
            entered: tokio::sync::Semaphore::new(0),
            release: tokio::sync::Semaphore::new(0),
        })
    }

    fn pages(&self) -> Vec<Vec<(String, String)>> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .filter(|request| url(request).path() == AUDIT)
            .map(|request| url(request).query_pairs().into_owned().collect())
            .collect()
    }

    fn paths(&self) -> Vec<String> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .map(|request| url(request).path().to_owned())
            .collect()
    }
}

fn url(request: &Value) -> url::Url {
    url::Url::parse(request["url"].as_str().unwrap()).unwrap()
}

fn param(pairs: &[(String, String)], name: &str) -> Option<String> {
    pairs
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.clone())
}

/// Event `n` is the n-th newest. Odd events carry no metadata.
fn event(n: usize) -> Value {
    let mut event = json!({
        "id": format!("event-{n}"),
        "timestamp": format!("2026-01-01T00:{:02}:{:02}Z", (n / 60) % 60, n % 60),
        "source": "audit_log",
        "action": "item_created",
        "actionGroup": "item",
        "actor": {"userId": USER, "email": "owner@example.test"},
        "entity": {"type": "item", "id": format!("item-{n}")},
        "result": "success",
        "network": {"maskedIp": "192.0.2.x", "fullIp": "192.0.2.10"}
    });
    if n.is_multiple_of(2) {
        event["metadata"] = json!({"vaultId": "vault-1", "position": n});
    }
    event
}

#[async_trait]
impl SerializedHttpExecutor for AuditServer {
    async fn invoke(&self, request: zeroize::Zeroizing<String>) -> Result<String, RuntimeError> {
        let request: Value = serde_json::from_str(&request).unwrap();
        let url = url(&request);
        self.requests.lock().unwrap().push(request);
        let total = self.requests.lock().unwrap().len();
        if url.path() == REFRESH {
            let body = json!({
                "token": SECOND_TOKEN, "sessionId": "session-1", "expiresAt": "2099-01-01T00:00:00Z"
            });
            return Ok(completed(200, serde_json::to_vec(&body).unwrap()).to_string());
        }
        assert_eq!(url.path(), AUDIT, "unexpected audit route");
        let pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
        let limit: usize = param(&pairs, "limit").unwrap().parse().unwrap();
        let cursor = param(&pairs, "cursor");
        let page_number = self.pages().len();
        if self.scenario == AuditScenario::HoldFirstPage && page_number == 1 {
            self.entered.add_permits(1);
            self.release.acquire().await.unwrap().forget();
        }
        let body = match self.scenario {
            AuditScenario::NetworkFailure => {
                return Ok(json!({"type": "networkFailure"}).to_string());
            }
            AuditScenario::Forbidden => {
                let mut response = completed(
                    403,
                    serde_json::to_vec(&json!({
                        "type": "https://bittery.com/problems/forbidden", "title": "Forbidden",
                        "status": 403, "code": "FORBIDDEN",
                        "detail": "Team administrator access required", "instance": AUDIT,
                        "requestId": "request-403", "retryable": false
                    }))
                    .unwrap(),
                );
                response["headers"][0]["value"] = json!("application/problem+json");
                return Ok(response.to_string());
            }
            AuditScenario::RefreshOnce if total == 1 => {
                let mut response = completed(
                    401,
                    serde_json::to_vec(&json!({
                        "type": "https://bittery.com/problems/unauthorized",
                        "title": "Unauthorized", "status": 401, "code": "UNAUTHORIZED",
                        "detail": "Session expired", "instance": AUDIT,
                        "requestId": "request-401", "retryable": false
                    }))
                    .unwrap(),
                );
                response["headers"][0]["value"] = json!("application/problem+json");
                return Ok(response.to_string());
            }
            AuditScenario::RepeatedCursor => json!({"events": [event(0)], "nextCursor": "same"}),
            AuditScenario::OversizedCursor => {
                json!({"events": [event(0)], "nextCursor": "x".repeat(1_025)})
            }
            AuditScenario::EndlessCursor => {
                json!({"events": [], "nextCursor": format!("cursor-{page_number}")})
            }
            AuditScenario::OversizedPage => {
                let events: Vec<Value> = (0..=limit).map(event).collect();
                json!({"events": events})
            }
            AuditScenario::EmptyFinalCursor => {
                let events: Vec<Value> = (0..limit).map(event).collect();
                json!({"events": events, "nextCursor": ""})
            }
            AuditScenario::Events(available) => {
                let offset: usize = cursor
                    .map(|cursor| cursor.strip_prefix("offset-").unwrap().parse().unwrap())
                    .unwrap_or(0);
                let end = (offset + limit).min(available);
                let events: Vec<Value> = (offset..end).map(event).collect();
                if end < available {
                    json!({"events": events, "nextCursor": format!("offset-{end}")})
                } else {
                    json!({"events": events})
                }
            }
            AuditScenario::RefreshOnce | AuditScenario::HoldFirstPage => {
                json!({"events": [event(0)]})
            }
        };
        Ok(completed(200, serde_json::to_vec(&body).unwrap()).to_string())
    }
    fn cancel(&self, _: &str) {}
}

async fn setup(scenario: AuditScenario) -> (Arc<Runtime>, AccountId, Arc<AuditServer>) {
    let seed = seeded_with_share_item(true).await;
    let server = AuditServer::new(scenario);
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

fn query(limit: u32) -> AuditLogQuery {
    AuditLogQuery {
        action_group: AuditActionGroupFilter::All,
        result: AuditResultFilter::All,
        actor_user_id: None,
        search: None,
        from: None,
        to: None,
        limit,
    }
}

fn read(account_id: AccountId, query: AuditLogQuery) -> RuntimeRequest {
    RuntimeRequest::ReadAuditLog { account_id, query }
}

async fn audit_log(
    runtime: &Runtime,
    account_id: &AccountId,
    query: AuditLogQuery,
) -> Result<AuditLogData, RuntimeError> {
    match runtime
        .request(read(account_id.clone(), query), RequestCancellation::new())
        .await?
    {
        RuntimeResponse::AuditLog { log } => Ok(*log),
        _ => panic!("Audit log result"),
    }
}

#[tokio::test]
async fn typed_filters_become_the_servers_query_parameters() {
    let (runtime, account, server) = setup(AuditScenario::Events(3)).await;
    let log = audit_log(
        &runtime,
        &account,
        AuditLogQuery {
            action_group: AuditActionGroupFilter::Vault,
            result: AuditResultFilter::Failure,
            actor_user_id: Some(USER.to_owned()),
            search: Some("  item-7 & more  ".to_owned()),
            from: Some("2026-01-01T02:00:00+02:00".to_owned()),
            to: Some("2026-02-01T00:00:00.000Z".to_owned()),
            limit: 50,
        },
    )
    .await
    .unwrap();
    assert_eq!(log.events.len(), 3);
    assert!(!log.has_more);
    let pages = server.pages();
    assert_eq!(pages.len(), 1);
    let expected: Vec<(String, String)> = [
        ("limit", "50"),
        ("actionGroup", "vault"),
        ("result", "failure"),
        ("actorUserId", USER),
        ("search", "item-7 & more"),
        // Sent as RFC 3339 in UTC, whatever offset the host used.
        ("from", "2026-01-01T00:00:00Z"),
        ("to", "2026-02-01T00:00:00Z"),
    ]
    .into_iter()
    .map(|(key, value)| (key.to_owned(), value.to_owned()))
    .collect();
    assert_eq!(pages[0], expected);
    {
        let requests = server.requests.lock().unwrap();
        assert_eq!(requests[0]["method"], "GET");
        assert!(requests[0]["headers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|header| header["name"] == "Authorization"
                && header["value"] == format!("Bearer {FIRST_TOKEN}")));
    }
    runtime.close().await;

    // The unfiltered read sends only the closed filters; blank search is no filter.
    let (runtime, account, server) = setup(AuditScenario::Events(3)).await;
    let mut unfiltered = query(10);
    unfiltered.search = Some("   ".to_owned());
    audit_log(&runtime, &account, unfiltered).await.unwrap();
    let expected: Vec<(String, String)> =
        [("limit", "10"), ("actionGroup", "all"), ("result", "all")]
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value.to_owned()))
            .collect();
    assert_eq!(server.pages(), vec![expected]);
    runtime.close().await;
}

#[tokio::test]
async fn events_are_projected_closed_with_metadata_as_display_text() {
    let (runtime, account, _) = setup(AuditScenario::Events(2)).await;
    let answer = runtime
        .request(read(account, query(10)), RequestCancellation::new())
        .await
        .unwrap();
    let wire = serde_json::to_value(&answer).unwrap();
    assert_eq!(wire["type"], "auditLog");
    assert_eq!(wire["log"]["events"][0]["source"], "audit_log");
    assert_eq!(wire["log"]["events"][0]["actionGroup"], "item");
    assert_eq!(wire["log"]["events"][0]["entity"]["type"], "item");
    assert!(wire["log"]["events"][0].get("metadata").is_none());
    let RuntimeResponse::AuditLog { log } = answer else {
        panic!("Audit log result");
    };
    let first = &log.events[0];
    assert_eq!(first.id, "event-0");
    assert_eq!(first.source, AuditEventSource::AuditLog);
    assert_eq!(first.action_group, AuditActionGroup::Item);
    assert_eq!(first.result, AuditEventResult::Success);
    assert_eq!(first.actor.user_id.as_deref(), Some(USER));
    assert_eq!(first.actor.name, None);
    assert_eq!(first.entity.id.as_deref(), Some("item-0"));
    assert_eq!(first.network.full_ip.as_deref(), Some("192.0.2.10"));
    assert_eq!(first.network.masked_user_agent, None);
    let metadata = first.metadata_json.as_deref().unwrap();
    assert!(metadata.contains("\"vaultId\": \"vault-1\""));
    assert!(metadata.contains('\n'), "metadata is indented for display");
    assert_eq!(log.events[1].metadata_json, None);
    runtime.close().await;
}

#[tokio::test]
async fn a_full_final_page_with_an_empty_cursor_ends_the_log() {
    let (runtime, account, server) = setup(AuditScenario::EmptyFinalCursor).await;
    let log = audit_log(&runtime, &account, query(50)).await.unwrap();
    assert_eq!(log.events.len(), 50);
    assert!(!log.has_more);
    assert_eq!(server.pages().len(), 1);
    runtime.close().await;
}

#[tokio::test]
async fn core_walks_the_cursors_up_to_the_requested_limit() {
    let (runtime, account, server) = setup(AuditScenario::Events(1_000)).await;
    let log = audit_log(&runtime, &account, query(250)).await.unwrap();
    assert_eq!(log.events.len(), 250);
    assert!(log.has_more);
    let ids: Vec<String> = log.events.iter().map(|event| event.id.clone()).collect();
    let expected: Vec<String> = (0..250).map(|n| format!("event-{n}")).collect();
    assert_eq!(ids, expected);
    let pages = server.pages();
    assert_eq!(
        pages
            .iter()
            .map(|page| (param(page, "limit").unwrap(), param(page, "cursor")))
            .collect::<Vec<_>>(),
        vec![
            ("100".to_owned(), None),
            ("100".to_owned(), Some("offset-100".to_owned())),
            ("50".to_owned(), Some("offset-200".to_owned())),
        ]
    );
    runtime.close().await;

    // Fewer matching events than the limit: the last page carries no cursor.
    let (runtime, account, server) = setup(AuditScenario::Events(130)).await;
    let log = audit_log(&runtime, &account, query(500)).await.unwrap();
    assert_eq!(log.events.len(), 130);
    assert!(!log.has_more);
    assert_eq!(server.pages().len(), 2);
    runtime.close().await;

    // Exactly the limit with more behind it.
    let (runtime, account, server) = setup(AuditScenario::Events(51)).await;
    let log = audit_log(&runtime, &account, query(50)).await.unwrap();
    assert_eq!(log.events.len(), 50);
    assert!(log.has_more);
    assert_eq!(server.pages().len(), 1);
    runtime.close().await;
}

#[tokio::test]
async fn invalid_filters_never_reach_the_server() {
    let (runtime, account, server) = setup(AuditScenario::Events(3)).await;
    let long_actor = "u".repeat(129);
    let mut refused = vec![query(0), query(501)];
    for actor in ["", "a b", "../users/me", long_actor.as_str()] {
        let mut invalid = query(50);
        invalid.actor_user_id = Some(actor.to_owned());
        refused.push(invalid);
    }
    for search in [
        "s".repeat(201),
        "line\nbreak".to_owned(),
        "nul\0".to_owned(),
    ] {
        let mut invalid = query(50);
        invalid.search = Some(search);
        refused.push(invalid);
    }
    for (from, to) in [
        (Some("yesterday"), None),
        (None, Some("2026-13-01T00:00:00Z")),
        (Some("2026-01-01"), None),
        (Some("2026-02-01T00:00:00Z"), Some("2026-01-01T00:00:00Z")),
    ] {
        let mut invalid = query(50);
        invalid.from = from.map(str::to_owned);
        invalid.to = to.map(str::to_owned);
        refused.push(invalid);
    }
    for invalid in refused {
        let error = audit_log(&runtime, &account, invalid).await.unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::InvariantViolation);
    }
    assert!(server.paths().is_empty());

    // The bounds themselves are accepted: 1 and 500 events, a 200-byte search, an equal range.
    let mut accepted = vec![query(1), query(500)];
    let mut bounded = query(50);
    bounded.search = Some("s".repeat(200));
    bounded.from = Some("2026-01-01T00:00:00Z".to_owned());
    bounded.to = Some("2026-01-01T00:00:00+00:00".to_owned());
    accepted.push(bounded);
    for valid in accepted {
        audit_log(&runtime, &account, valid).await.unwrap();
    }
    runtime.close().await;
}

#[tokio::test]
async fn repeated_oversized_or_endless_cursors_and_oversized_pages_are_refused() {
    for (scenario, requests) in [
        (AuditScenario::RepeatedCursor, 2),
        (AuditScenario::OversizedCursor, 1),
        (AuditScenario::EndlessCursor, 32),
        (AuditScenario::OversizedPage, 1),
    ] {
        let (runtime, account, server) = setup(scenario).await;
        let error = audit_log(&runtime, &account, query(500)).await.unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::AuthenticationUnavailable);
        assert_eq!(server.pages().len(), requests);
        runtime.close().await;
    }
}

#[tokio::test]
async fn an_unreachable_server_is_connection_required() {
    let (runtime, account, server) = setup(AuditScenario::NetworkFailure).await;
    let error = audit_log(&runtime, &account, query(50)).await.unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::ConnectionRequired);
    assert!(error.team_page_problem.is_none());
    assert_eq!(server.pages().len(), 1);
    runtime.close().await;
}

#[tokio::test]
async fn a_refusal_keeps_the_typed_server_problem() {
    let (runtime, account, _) = setup(AuditScenario::Forbidden).await;
    let error = audit_log(&runtime, &account, query(50)).await.unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::AccessDenied);
    let problem = error.team_page_problem.unwrap();
    assert_eq!(problem.code, ErrorCode::Forbidden);
    assert_eq!(problem.message, "Team administrator access required");
    runtime.close().await;
}

#[tokio::test]
async fn a_rejected_session_is_renewed_once() {
    let (runtime, account, server) = setup(AuditScenario::RefreshOnce).await;
    let log = audit_log(&runtime, &account, query(50)).await.unwrap();
    assert_eq!(log.events.len(), 1);
    assert_eq!(server.paths(), vec![AUDIT, REFRESH, AUDIT]);
    runtime.close().await;
}

async fn held_read() -> (
    Arc<Runtime>,
    AccountId,
    Arc<AuditServer>,
    tokio::task::JoinHandle<Result<RuntimeResponse, RuntimeError>>,
    RequestCancellation,
) {
    let (runtime, account, server) = setup(AuditScenario::HoldFirstPage).await;
    let cancellation = RequestCancellation::new();
    let task = tokio::spawn({
        let runtime = runtime.clone();
        let request = read(account.clone(), query(50));
        let cancellation = cancellation.clone();
        async move { runtime.request(request, cancellation).await }
    });
    server.entered.acquire().await.unwrap().forget();
    (runtime, account, server, task, cancellation)
}

#[tokio::test]
async fn caller_loss_lock_and_account_removal_retire_a_held_read() {
    let (runtime, _, server, task, cancellation) = held_read().await;
    cancellation.cancel();
    server.release.add_permits(1);
    assert_eq!(
        task.await.unwrap().unwrap_err().code,
        RuntimeErrorCode::Cancelled
    );
    runtime.close().await;

    for remove in [false, true] {
        let (runtime, account, server, mut task, _) = held_read().await;
        let retire = tokio::spawn({
            let runtime = runtime.clone();
            async move {
                let request = if remove {
                    RuntimeRequest::RemoveAccount {
                        account_id: account,
                    }
                } else {
                    RuntimeRequest::Lock {
                        account_id: account,
                    }
                };
                runtime.request(request, RequestCancellation::new()).await
            }
        });
        let result = tokio::time::timeout(std::time::Duration::from_secs(5), &mut task)
            .await
            .expect("Lock and Account removal must retire a held audit read")
            .unwrap();
        assert_eq!(result.unwrap_err().code, RuntimeErrorCode::Cancelled);
        server.release.add_permits(1);
        retire.await.unwrap().unwrap();
        runtime.close().await;
    }
}

#[tokio::test]
async fn a_locked_account_reads_no_audit_log() {
    let (runtime, account, server) = setup(AuditScenario::Events(3)).await;
    runtime
        .request(
            RuntimeRequest::Lock {
                account_id: account.clone(),
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    let error = audit_log(&runtime, &account, query(50)).await.unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::AuthenticationRequired);
    assert!(server.paths().is_empty());
    runtime.close().await;
}
