use super::operation_fixtures::*;
use super::*;
use crate::auth_http::billing_redirect_url;
use crate::http_transport::SerializedHttpExecutor;
use crate::protocol::{
    BillingCheckoutPlan, BillingDeploymentMode, BillingPlanId, BillingSubscriptionStatus,
};
use async_trait::async_trait;
use serde_json::{json, Value};

const ENTITLEMENTS: &str = "/api/v1/billing/entitlements";
const STATUS: &str = "/api/v1/billing/status";
const USAGE: &str = "/api/v1/billing/attachment-usage";
const CHECKOUT: &str = "/api/v1/billing/checkout-sessions";
const PORTAL: &str = "/api/v1/billing/portal-sessions";
const REFRESH: &str = "/api/v1/sessions/current/refresh";
const PROVIDER_URL: &str = "https://checkout.provider.example/c/pay/cs_test_1";

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum BillingScenario {
    #[default]
    Answered,
    NetworkFailure,
    Forbidden,
    BadRequest,
    UnknownMode,
    RefreshOnce,
    Hold(&'static str),
}

struct BillingServer {
    requests: Mutex<Vec<Value>>,
    scenario: BillingScenario,
    provider_url: String,
    entered: tokio::sync::Semaphore,
    release: tokio::sync::Semaphore,
}

impl BillingServer {
    fn new(scenario: BillingScenario, provider_url: &str) -> Arc<Self> {
        Arc::new(Self {
            requests: Mutex::new(Vec::new()),
            scenario,
            provider_url: provider_url.to_owned(),
            entered: tokio::sync::Semaphore::new(0),
            release: tokio::sync::Semaphore::new(0),
        })
    }

    fn paths(&self) -> Vec<String> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .map(|request| path(request).to_owned())
            .collect()
    }

    fn only_request(&self, expected_path: &str) -> Value {
        let requests = self.requests.lock().unwrap();
        let matching: Vec<&Value> = requests
            .iter()
            .filter(|request| path(request) == expected_path)
            .collect();
        assert_eq!(matching.len(), 1, "{expected_path} was requested once");
        matching[0].clone()
    }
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
            "type": "https://bittery.com/problems/billing", "title": "Billing", "status": status,
            "code": code, "detail": detail, "instance": "/api/v1/billing",
            "requestId": request_id, "retryable": false
        }))
        .unwrap(),
    );
    response["headers"][0]["value"] = json!("application/problem+json");
    response.to_string()
}

#[async_trait]
impl SerializedHttpExecutor for BillingServer {
    async fn invoke(&self, request: zeroize::Zeroizing<String>) -> Result<String, RuntimeError> {
        let request: Value = serde_json::from_str(&request).unwrap();
        let path = path(&request);
        self.requests.lock().unwrap().push(request);
        let count = self
            .paths()
            .iter()
            .filter(|candidate| candidate.as_str() == path.as_str())
            .count();
        if matches!(self.scenario, BillingScenario::Hold(held) if held == path) {
            self.entered.add_permits(1);
            self.release.acquire().await.unwrap().forget();
        }
        if path != REFRESH {
            match self.scenario {
                BillingScenario::NetworkFailure => {
                    return Ok(json!({"type": "networkFailure"}).to_string());
                }
                BillingScenario::Forbidden => {
                    return Ok(problem(
                        403,
                        "FORBIDDEN",
                        "Billing portal is unavailable for your current plan",
                        "request-403",
                    ));
                }
                BillingScenario::BadRequest => {
                    return Ok(problem(
                        400,
                        "BAD_REQUEST",
                        "Subscription is already active for this plan",
                        "request-400",
                    ));
                }
                BillingScenario::RefreshOnce if count == 1 => {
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
        let mode = if self.scenario == BillingScenario::UnknownMode {
            "mars"
        } else {
            "cloud"
        };
        let body = match path.as_str() {
            ENTITLEMENTS => json!({
                "mode": mode, "billingEnabled": true, "plan": "team", "status": "past_due",
                "isActive": false,
                "entitlements": {"sentinel": true, "teamManagement": true, "vaultSharing": true,
                    "shareLinks": true, "billingPortal": true, "attachments": false},
                "limits": {"attachmentMaxFileSizeBytes": "104857600",
                    "attachmentStorageBytes": null, "shareLinks": "5", "sharedVaults": null}
            }),
            STATUS => json!({
                "enabled": true, "isStripeConfigured": true, "plan": "family", "status": "active",
                "isActive": true, "requiresPayment": false, "cancelAtPeriodEnd": true,
                "currentPeriodEnd": "2099-01-01T00:00:00Z", "seatsPurchased": 6,
                "stripeCustomerId": "cus_PRIVATE_CUSTOMER", "stripePriceId": "price_PRIVATE",
                "stripeSubscriptionId": "sub_PRIVATE"
            }),
            USAGE => json!({
                "mode": mode, "attachmentsEnabled": true,
                "committedStorageBytes": "2048", "quotaBytes": "1073741824"
            }),
            CHECKOUT => json!({"url": self.provider_url, "sessionId": "cs_test_1"}),
            PORTAL => json!({"url": self.provider_url}),
            REFRESH => json!({
                "token": SECOND_TOKEN, "sessionId": "session-1", "expiresAt": "2099-01-01T00:00:00Z"
            }),
            _ => panic!("unexpected Billing route: {path}"),
        };
        Ok(completed(200, serde_json::to_vec(&body).unwrap()).to_string())
    }
    fn cancel(&self, _: &str) {}
}

async fn setup(
    scenario: BillingScenario,
    provider_url: &str,
) -> (Arc<Runtime>, AccountId, Arc<BillingServer>) {
    let seed = seeded_with_share_item(true).await;
    let server = BillingServer::new(scenario, provider_url);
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

fn every_request(account_id: &AccountId) -> Vec<RuntimeRequest> {
    vec![
        RuntimeRequest::ReadEntitlements {
            account_id: account_id.clone(),
        },
        RuntimeRequest::ReadBillingStatus {
            account_id: account_id.clone(),
        },
        RuntimeRequest::ReadAttachmentUsage {
            account_id: account_id.clone(),
        },
        RuntimeRequest::StartBillingCheckout {
            account_id: account_id.clone(),
            plan: BillingCheckoutPlan::Team,
        },
        RuntimeRequest::OpenBillingPortal {
            account_id: account_id.clone(),
        },
    ]
}

async fn redirect(runtime: &Runtime, request: RuntimeRequest) -> Result<String, RuntimeError> {
    match runtime.request(request, RequestCancellation::new()).await? {
        RuntimeResponse::BillingRedirect { url } => Ok(url),
        _ => panic!("Billing redirect result"),
    }
}

#[tokio::test]
async fn reads_use_fixed_authenticated_get_routes_and_project_closed_billing_data() {
    let (runtime, account, server) = setup(BillingScenario::Answered, PROVIDER_URL).await;
    let RuntimeResponse::BillingEntitlements { entitlements } = runtime
        .request(
            RuntimeRequest::ReadEntitlements {
                account_id: account.clone(),
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap()
    else {
        panic!("Billing entitlements result");
    };
    assert_eq!(entitlements.mode, BillingDeploymentMode::Cloud);
    assert!(entitlements.billing_enabled);
    assert_eq!(entitlements.plan, BillingPlanId::Team);
    assert_eq!(entitlements.status, BillingSubscriptionStatus::PastDue);
    assert!(!entitlements.is_active);
    assert!(entitlements.entitlements.team_management);
    assert!(!entitlements.entitlements.attachments);
    assert_eq!(
        entitlements.limits.attachment_max_file_size_bytes,
        Some(104_857_600)
    );
    assert_eq!(entitlements.limits.attachment_storage_bytes, None);
    assert_eq!(entitlements.limits.share_links, Some(5));

    let status = runtime
        .request(
            RuntimeRequest::ReadBillingStatus {
                account_id: account.clone(),
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    let wire = serde_json::to_value(&status).unwrap();
    assert!(
        !wire.to_string().contains("PRIVATE"),
        "provider ids stay on the Server"
    );
    let RuntimeResponse::BillingStatus { status } = status else {
        panic!("Billing status result");
    };
    assert_eq!(status.plan, BillingPlanId::Family);
    assert_eq!(status.status, BillingSubscriptionStatus::Active);
    assert!(status.has_billing_customer);
    assert!(status.provider_configured);
    assert!(status.cancel_at_period_end);
    assert_eq!(status.seats_purchased, Some(6));
    assert_eq!(
        status.current_period_end.as_deref(),
        Some("2099-01-01T00:00:00Z")
    );

    let usage = runtime
        .request(
            RuntimeRequest::ReadAttachmentUsage {
                account_id: account,
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    let wire = serde_json::to_value(&usage).unwrap();
    assert_eq!(wire["type"], "attachmentUsage");
    assert_eq!(wire["usage"]["committedStorageBytes"], "2048");
    assert_eq!(wire["usage"]["quotaBytes"], "1073741824");
    assert_eq!(wire["usage"]["mode"], "cloud");

    assert_eq!(server.paths(), vec![ENTITLEMENTS, STATUS, USAGE]);
    for route in [ENTITLEMENTS, STATUS, USAGE] {
        let request = server.only_request(route);
        assert_eq!(request["method"], "GET");
        assert_eq!(
            header(&request, "Authorization"),
            Some(format!("Bearer {FIRST_TOKEN}").as_str())
        );
        assert!(body(&request).is_empty());
        assert!(url::Url::parse(request["url"].as_str().unwrap())
            .unwrap()
            .query()
            .is_none());
    }
    runtime.close().await;
}

#[tokio::test]
async fn checkout_and_portal_post_fixed_bodies_and_return_the_provider_url() {
    let (runtime, account, server) = setup(BillingScenario::Answered, PROVIDER_URL).await;
    let checkout = redirect(
        &runtime,
        RuntimeRequest::StartBillingCheckout {
            account_id: account.clone(),
            plan: BillingCheckoutPlan::Family,
        },
    )
    .await
    .unwrap();
    assert_eq!(checkout, PROVIDER_URL);
    let portal = redirect(
        &runtime,
        RuntimeRequest::OpenBillingPortal {
            account_id: account,
        },
    )
    .await
    .unwrap();
    assert_eq!(portal, PROVIDER_URL);

    let request = server.only_request(CHECKOUT);
    assert_eq!(request["method"], "POST");
    assert_eq!(
        header(&request, "Authorization"),
        Some(format!("Bearer {FIRST_TOKEN}").as_str())
    );
    assert_eq!(header(&request, "Content-Type"), Some("application/json"));
    assert_eq!(
        serde_json::from_slice::<Value>(&body(&request)).unwrap(),
        json!({"plan": "family"})
    );

    let request = server.only_request(PORTAL);
    assert_eq!(request["method"], "POST");
    assert!(body(&request).is_empty());
    assert_eq!(header(&request, "Content-Type"), None);
    runtime.close().await;
}

#[test]
fn provider_urls_must_be_absolute_https_with_a_host_and_have_no_domain_allowlist() {
    for accepted in [
        "https://checkout.stripe.com/c/pay/cs_test_a1",
        "https://billing.stripe.com/p/session/test_1",
        "https://payments.unrelated-provider.example/session?id=1#top",
        "https://127.0.0.1:8443/portal",
        "https://[::1]/portal",
    ] {
        assert_eq!(billing_redirect_url(accepted).unwrap(), accepted);
    }
    // The scheme is case-insensitive; the URL is published in its normalized form.
    assert_eq!(
        billing_redirect_url("HTTPS://Checkout.Stripe.com/c/pay/cs_test_a1").unwrap(),
        "https://checkout.stripe.com/c/pay/cs_test_a1"
    );
    for refused in [
        "http://checkout.stripe.com/c/pay/cs_test_a1",
        "/billing/portal",
        "billing/portal",
        "//checkout.stripe.com/c/pay/cs_test_a1",
        "javascript:alert(document.cookie)",
        "JavaScript:alert(1)",
        "data:text/html,<script>alert(1)</script>",
        "https://",
        "https:",
        "ftp://checkout.stripe.com/file",
        "https://stripe.com@evil.example/c/pay/cs_test_a1",
        "https://user:secret@checkout.stripe.com/c/pay/cs_test_a1",
        "https://:secret@checkout.stripe.com/",
        "",
    ] {
        let error = billing_redirect_url(refused).unwrap_err();
        assert_eq!(
            error.code,
            RuntimeErrorCode::InvariantViolation,
            "{refused}"
        );
    }
}

#[tokio::test]
async fn a_non_https_provider_url_is_never_published() {
    for refused in [
        "http://checkout.stripe.com/x",
        "javascript:alert(1)",
        "/billing",
    ] {
        let (runtime, account, server) = setup(BillingScenario::Answered, refused).await;
        for request in [
            RuntimeRequest::StartBillingCheckout {
                account_id: account.clone(),
                plan: BillingCheckoutPlan::Personal,
            },
            RuntimeRequest::OpenBillingPortal {
                account_id: account.clone(),
            },
        ] {
            let error = redirect(&runtime, request).await.unwrap_err();
            assert_eq!(error.code, RuntimeErrorCode::InvariantViolation);
            assert!(!error.message.contains(refused));
        }
        assert_eq!(server.paths(), vec![CHECKOUT, PORTAL]);
        runtime.close().await;
    }
}

#[tokio::test]
async fn an_unreachable_server_is_connection_required_for_reads_and_commands() {
    let (runtime, account, _) = setup(BillingScenario::NetworkFailure, PROVIDER_URL).await;
    for request in every_request(&account) {
        let error = runtime
            .request(request, RequestCancellation::new())
            .await
            .unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::ConnectionRequired);
        assert!(error.team_page_problem.is_none());
    }
    runtime.close().await;
}

#[tokio::test]
async fn refusals_keep_the_typed_server_problem() {
    let (runtime, account, _) = setup(BillingScenario::Forbidden, PROVIDER_URL).await;
    for request in every_request(&account) {
        let error = runtime
            .request(request, RequestCancellation::new())
            .await
            .unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::AccessDenied);
        let problem = error.team_page_problem.unwrap();
        assert_eq!(problem.status, 403);
        assert_eq!(problem.code, crate::server_contract::ErrorCode::Forbidden);
        assert_eq!(
            problem.message,
            "Billing portal is unavailable for your current plan"
        );
        assert_eq!(problem.request_id, "request-403");
    }
    runtime.close().await;

    let (runtime, account, _) = setup(BillingScenario::BadRequest, PROVIDER_URL).await;
    let error = redirect(
        &runtime,
        RuntimeRequest::StartBillingCheckout {
            account_id: account,
            plan: BillingCheckoutPlan::Team,
        },
    )
    .await
    .unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::AuthenticationUnavailable);
    let problem = error.team_page_problem.unwrap();
    assert_eq!(problem.code, crate::server_contract::ErrorCode::BadRequest);
    assert_eq!(
        problem.message,
        "Subscription is already active for this plan"
    );
    runtime.close().await;
}

#[tokio::test]
async fn an_unknown_deployment_mode_is_an_invalid_answer() {
    let (runtime, account, _) = setup(BillingScenario::UnknownMode, PROVIDER_URL).await;
    for request in [
        RuntimeRequest::ReadEntitlements {
            account_id: account.clone(),
        },
        RuntimeRequest::ReadAttachmentUsage {
            account_id: account.clone(),
        },
    ] {
        let error = runtime
            .request(request, RequestCancellation::new())
            .await
            .unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::AuthenticationUnavailable);
    }
    runtime.close().await;
}

#[tokio::test]
async fn a_rejected_session_is_renewed_at_most_once_per_request() {
    let (runtime, account, server) = setup(BillingScenario::RefreshOnce, PROVIDER_URL).await;
    let RuntimeResponse::BillingEntitlements { .. } = runtime
        .request(
            RuntimeRequest::ReadEntitlements {
                account_id: account.clone(),
            },
            RequestCancellation::new(),
        )
        .await
        .unwrap()
    else {
        panic!("Billing entitlements result");
    };
    assert_eq!(server.paths(), vec![ENTITLEMENTS, REFRESH, ENTITLEMENTS]);
    runtime.close().await;

    let (runtime, account, server) = setup(BillingScenario::RefreshOnce, PROVIDER_URL).await;
    let url = redirect(
        &runtime,
        RuntimeRequest::StartBillingCheckout {
            account_id: account,
            plan: BillingCheckoutPlan::Team,
        },
    )
    .await
    .unwrap();
    assert_eq!(url, PROVIDER_URL);
    assert_eq!(server.paths(), vec![CHECKOUT, REFRESH, CHECKOUT]);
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
    route: &'static str,
    request: fn(AccountId) -> RuntimeRequest,
) -> (
    Arc<Runtime>,
    AccountId,
    Arc<BillingServer>,
    tokio::task::JoinHandle<Result<RuntimeResponse, RuntimeError>>,
    RequestCancellation,
) {
    let (runtime, account, server) = setup(BillingScenario::Hold(route), PROVIDER_URL).await;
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

fn read_entitlements(account_id: AccountId) -> RuntimeRequest {
    RuntimeRequest::ReadEntitlements { account_id }
}

fn start_checkout(account_id: AccountId) -> RuntimeRequest {
    RuntimeRequest::StartBillingCheckout {
        account_id,
        plan: BillingCheckoutPlan::Team,
    }
}

#[tokio::test]
async fn caller_loss_retires_a_held_billing_read_or_command() {
    for (route, request) in [
        (
            ENTITLEMENTS,
            read_entitlements as fn(AccountId) -> RuntimeRequest,
        ),
        (CHECKOUT, start_checkout),
    ] {
        let (runtime, _, server, task, cancellation) = held(route, request).await;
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
async fn lock_retires_a_held_billing_read_or_command() {
    for (route, request) in [
        (
            ENTITLEMENTS,
            read_entitlements as fn(AccountId) -> RuntimeRequest,
        ),
        (CHECKOUT, start_checkout),
    ] {
        let (runtime, account, server, mut task, _) = held(route, request).await;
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
            .expect("Lock must retire a held Billing request")
            .unwrap();
        assert_eq!(result.unwrap_err().code, RuntimeErrorCode::Cancelled);
        server.release.add_permits(1);
        lock.await.unwrap().unwrap();
        runtime.close().await;
    }
}

#[tokio::test]
async fn removing_the_account_retires_a_held_billing_read_or_command() {
    for (route, request) in [
        (
            ENTITLEMENTS,
            read_entitlements as fn(AccountId) -> RuntimeRequest,
        ),
        (CHECKOUT, start_checkout),
    ] {
        let (runtime, account, server, mut task, _) = held(route, request).await;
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
            .expect("Account removal must retire a held Billing request")
            .unwrap();
        assert_eq!(result.unwrap_err().code, RuntimeErrorCode::Cancelled);
        server.release.add_permits(1);
        removal.await.unwrap().unwrap();
        runtime.close().await;
    }
}

#[tokio::test]
async fn a_locked_account_reads_no_billing_state() {
    let (runtime, account, server) = setup(BillingScenario::Answered, PROVIDER_URL).await;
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
    assert!(server.paths().is_empty());
    runtime.close().await;
}
