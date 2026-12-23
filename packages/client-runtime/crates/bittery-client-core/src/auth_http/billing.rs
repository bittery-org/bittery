//! Fixed Billing provider-session requests. Each one only mints a provider URL, so a lost
//! reply is safely retried by the user; nothing here changes Vault authority.
use super::team_page::{refused_server_answer, server_problem};
use super::*;
use crate::{protocol::BillingCheckoutPlan, server_contract};

const BILLING_REDIRECT_RESPONSE_BYTES: u32 = 64 * 1024;

#[derive(Clone, Copy)]
pub(crate) enum BillingRedirectRoute {
    Checkout(BillingCheckoutPlan),
    Portal,
}

impl AuthHttpClient<'_> {
    /// Returns the provider URL exactly as the Server sent it; `billing_redirect_url` decides
    /// whether a host may navigate to it.
    pub(crate) async fn billing_redirect(
        &self,
        token: &str,
        route: BillingRedirectRoute,
        cancellation: RequestCancellation,
    ) -> Result<TeamPageHttpAnswer<String>, RuntimeError> {
        let (url, body) = match route {
            BillingRedirectRoute::Checkout(plan) => {
                let plan = match plan {
                    BillingCheckoutPlan::Personal => server_contract::CheckoutPlan::Personal,
                    BillingCheckoutPlan::Family => server_contract::CheckoutPlan::Family,
                    BillingCheckoutPlan::Team => server_contract::CheckoutPlan::Team,
                };
                let body = serde_json::to_vec(&server_contract::CheckoutSessionRequest {
                    plan: Some(plan),
                })
                .map_err(|_| {
                    RuntimeError::new(
                        RuntimeErrorCode::InvariantViolation,
                        "Billing checkout body is invalid",
                    )
                })?;
                (
                    self.endpoint(&["api", "v1", "billing", "checkout-sessions"])?,
                    body,
                )
            }
            BillingRedirectRoute::Portal => (
                self.endpoint(&["api", "v1", "billing", "portal-sessions"])?,
                Vec::new(),
            ),
        };
        let mut headers = self.headers(Some(token))?;
        if !body.is_empty() {
            headers.push(HttpHeader {
                name: "Content-Type".into(),
                value: "application/json".into(),
            });
        }
        let answer = self
            .transport
            .execute(
                HttpDispatch::new(
                    HttpMethod::Post,
                    url.into(),
                    headers,
                    body,
                    BILLING_REDIRECT_RESPONSE_BYTES,
                ),
                cancellation,
            )
            .await?;
        match answer {
            HttpResponse::Completed {
                status: 200,
                headers,
                body,
            } => {
                require_json_content_type(&headers)?;
                let url = match route {
                    BillingRedirectRoute::Checkout(_) => {
                        serde_json::from_slice::<server_contract::CheckoutSessionResponse>(&body)
                            .map(|response| response.url)
                    }
                    BillingRedirectRoute::Portal => {
                        serde_json::from_slice::<server_contract::PortalSessionResponse>(&body)
                            .map(|response| response.url)
                    }
                }
                .map_err(|_| {
                    RuntimeError::new(
                        RuntimeErrorCode::AuthenticationUnavailable,
                        "Billing redirect response is invalid",
                    )
                })?;
                Ok(TeamPageHttpAnswer::Present(url))
            }
            HttpResponse::Completed {
                status,
                headers,
                body,
            } => {
                let problem = server_problem(&headers, &body);
                if status == 401 && problem.is_some() {
                    return Ok(TeamPageHttpAnswer::ReauthenticationRequired(problem));
                }
                Err(refused_server_answer(
                    status,
                    problem,
                    "Billing redirect was refused",
                ))
            }
            HttpResponse::Cancelled => Err(RuntimeError::new(
                RuntimeErrorCode::Cancelled,
                "Billing redirect was cancelled",
            )),
            HttpResponse::NetworkFailure => Err(RuntimeError::new(
                RuntimeErrorCode::ConnectionRequired,
                "Billing redirect needs a connection to the Server",
            )),
            HttpResponse::ResponseTooLarge => Err(RuntimeError::new(
                RuntimeErrorCode::RetryableTransport,
                "Billing redirect is unavailable",
            )),
        }
    }
}

/// A host may navigate only to an absolute `https` URL with a host. The provider domain is not
/// allowlisted: the Server chooses the provider, and Core only refuses schemes a top-level
/// navigation must never follow (`javascript:`, `data:`, plain `http`, relative paths) and
/// any userinfo in the authority.
pub(crate) fn billing_redirect_url(candidate: &str) -> Result<String, RuntimeError> {
    let refused = || {
        RuntimeError::new(
            RuntimeErrorCode::InvariantViolation,
            "Billing provider URL is not an absolute https URL",
        )
    };
    let url = Url::parse(candidate).map_err(|_| refused())?;
    // Credentials in the authority can disguise the real host (`https://stripe.com@evil.example`).
    if url.scheme() != "https"
        || url.cannot_be_a_base()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(refused());
    }
    match url.host() {
        Some(Host::Domain(domain)) if !domain.is_empty() => {}
        Some(Host::Ipv4(_) | Host::Ipv6(_)) => {}
        _ => return Err(refused()),
    }
    Ok(url.into())
}
