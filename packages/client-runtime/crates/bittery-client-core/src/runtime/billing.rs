//! Closed, online-only Billing reads and provider redirects for one unlocked Account.
//!
//! Every request is Account-scoped and carries only the caller's lifetime (plus a closed plan
//! for checkout); the host never supplies a URL, method, header, body or credential. An
//! unreachable Server is `ConnectionRequired`, so a host can show entitlements as unavailable
//! offline instead of assuming them allowed or denied.
use super::foreground_server::{ForegroundServerErrors, ForegroundServerFlow};
use super::team_page::Renewal;
use super::*;
use crate::{
    auth_http::{billing_redirect_url, BillingRedirectRoute, TeamPageHttpRoute},
    protocol::{
        AttachmentUsageData, BillingDeploymentMode, BillingEntitlementFlags,
        BillingEntitlementLimits, BillingEntitlementsData, BillingPlanId, BillingStatusData,
        BillingSubscriptionStatus,
    },
    server_contract,
};
use serde::de::DeserializeOwned;

const ERRORS: ForegroundServerErrors = ForegroundServerErrors {
    cancelled: billing_cancelled,
    authentication_required: billing_authentication_required,
};

impl Runtime {
    pub(super) async fn request_billing(
        &self,
        request: RuntimeRequest,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let account_id = request
            .account_id()
            .expect("Billing requests are Account scoped")
            .clone();
        let mut flow = ForegroundServerFlow::open(self, &account_id, &cancellation, ERRORS).await?;
        match request {
            RuntimeRequest::ReadEntitlements { .. } => {
                let value: server_contract::BillingEntitlementsResponse =
                    read(&mut flow, TeamPageHttpRoute::Entitlements).await?;
                let entitlements = Box::new(entitlements(value)?);
                flow.publish(RuntimeResponse::BillingEntitlements { entitlements }, false)
                    .await
            }
            RuntimeRequest::ReadBillingStatus { .. } => {
                let value: server_contract::BillingStatusResponse =
                    read(&mut flow, TeamPageHttpRoute::BillingStatus).await?;
                let status = Box::new(status(value)?);
                flow.publish(RuntimeResponse::BillingStatus { status }, false)
                    .await
            }
            RuntimeRequest::ReadAttachmentUsage { .. } => {
                let value: server_contract::AttachmentUsageResponse =
                    read(&mut flow, TeamPageHttpRoute::AttachmentUsage).await?;
                let usage = attachment_usage(value)?;
                flow.publish(RuntimeResponse::AttachmentUsage { usage }, false)
                    .await
            }
            RuntimeRequest::StartBillingCheckout { plan, .. } => {
                let url = redirect(&mut flow, BillingRedirectRoute::Checkout(plan)).await?;
                flow.publish(RuntimeResponse::BillingRedirect { url }, true)
                    .await
            }
            RuntimeRequest::OpenBillingPortal { .. } => {
                let url = redirect(&mut flow, BillingRedirectRoute::Portal).await?;
                flow.publish(RuntimeResponse::BillingRedirect { url }, true)
                    .await
            }
            _ => unreachable!("only Billing requests enter this module"),
        }
    }
}

async fn read<T: DeserializeOwned>(
    flow: &mut ForegroundServerFlow<'_>,
    route: TeamPageHttpRoute<'_>,
) -> Result<T, RuntimeError> {
    flow.read(route).await?.ok_or_else(|| {
        RuntimeError::new(
            RuntimeErrorCode::AuthorityMissing,
            "Billing answer is missing",
        )
    })
}

/// Mints one provider session. A 401 renews the Account Session once, like the reads: the
/// refused request was never executed, and minting a second provider session is harmless.
async fn redirect(
    flow: &mut ForegroundServerFlow<'_>,
    route: BillingRedirectRoute,
) -> Result<String, RuntimeError> {
    loop {
        flow.require_current().await?;
        let answer = flow
            .http
            .billing_redirect(
                flow.session.token.as_ref(),
                route,
                flow.lifetime.cancellation.clone(),
            )
            .await?;
        match flow.settle_with_one_renewal(answer).await? {
            Renewal::Settled(Some(url)) => return billing_redirect_url(&url),
            Renewal::Settled(None) => unreachable!("a Billing redirect never answers absent"),
            Renewal::Renewed => {}
        }
    }
}

fn entitlements(
    value: server_contract::BillingEntitlementsResponse,
) -> Result<BillingEntitlementsData, RuntimeError> {
    Ok(BillingEntitlementsData {
        mode: deployment_mode(&value.mode)?,
        billing_enabled: value.billing_enabled,
        plan: plan(value.plan),
        status: subscription_status(value.status),
        is_active: value.is_active,
        entitlements: BillingEntitlementFlags {
            sentinel: value.entitlements.sentinel,
            team_management: value.entitlements.team_management,
            vault_sharing: value.entitlements.vault_sharing,
            share_links: value.entitlements.share_links,
            billing_portal: value.entitlements.billing_portal,
            attachments: value.entitlements.attachments,
        },
        limits: BillingEntitlementLimits {
            attachment_max_file_size_bytes: optional_decimal(
                value.limits.attachment_max_file_size_bytes,
            )?,
            attachment_storage_bytes: optional_decimal(value.limits.attachment_storage_bytes)?,
            share_links: optional_decimal(value.limits.share_links)?,
            shared_vaults: optional_decimal(value.limits.shared_vaults)?,
        },
    })
}

fn status(
    value: server_contract::BillingStatusResponse,
) -> Result<BillingStatusData, RuntimeError> {
    let seats_purchased = value
        .seats_purchased
        .map(|seats| u32::try_from(seats).map_err(|_| invalid_answer()))
        .transpose()?;
    Ok(BillingStatusData {
        enabled: value.enabled,
        provider_configured: value.is_stripe_configured,
        plan: plan(value.plan),
        status: subscription_status(value.status),
        is_active: value.is_active,
        requires_payment: value.requires_payment,
        cancel_at_period_end: value.cancel_at_period_end,
        current_period_end: value.current_period_end,
        seats_purchased,
        has_billing_customer: value
            .stripe_customer_id
            .is_some_and(|customer| !customer.is_empty()),
    })
}

fn attachment_usage(
    value: server_contract::AttachmentUsageResponse,
) -> Result<AttachmentUsageData, RuntimeError> {
    Ok(AttachmentUsageData {
        mode: deployment_mode(&value.mode)?,
        attachments_enabled: value.attachments_enabled,
        committed_storage_bytes: decimal(&value.committed_storage_bytes)?,
        quota_bytes: optional_decimal(value.quota_bytes)?,
    })
}

fn deployment_mode(mode: &str) -> Result<BillingDeploymentMode, RuntimeError> {
    match mode {
        "cloud" => Ok(BillingDeploymentMode::Cloud),
        "self-hosted" => Ok(BillingDeploymentMode::SelfHosted),
        _ => Err(invalid_answer()),
    }
}

fn plan(plan: server_contract::BillingPlan) -> BillingPlanId {
    match plan {
        server_contract::BillingPlan::Free => BillingPlanId::Free,
        server_contract::BillingPlan::Personal => BillingPlanId::Personal,
        server_contract::BillingPlan::Family => BillingPlanId::Family,
        server_contract::BillingPlan::Team => BillingPlanId::Team,
    }
}

fn subscription_status(status: server_contract::BillingStatus) -> BillingSubscriptionStatus {
    match status {
        server_contract::BillingStatus::None => BillingSubscriptionStatus::None,
        server_contract::BillingStatus::Incomplete => BillingSubscriptionStatus::Incomplete,
        server_contract::BillingStatus::Trialing => BillingSubscriptionStatus::Trialing,
        server_contract::BillingStatus::Active => BillingSubscriptionStatus::Active,
        server_contract::BillingStatus::PastDue => BillingSubscriptionStatus::PastDue,
        server_contract::BillingStatus::Canceled => BillingSubscriptionStatus::Canceled,
        server_contract::BillingStatus::Unpaid => BillingSubscriptionStatus::Unpaid,
    }
}

fn decimal(value: &str) -> Result<u64, RuntimeError> {
    let parsed: u64 = value.parse().map_err(|_| invalid_answer())?;
    if parsed.to_string() != value {
        return Err(invalid_answer());
    }
    Ok(parsed)
}

fn optional_decimal(value: Option<String>) -> Result<Option<u64>, RuntimeError> {
    value.as_deref().map(decimal).transpose()
}

fn invalid_answer() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationUnavailable,
        "Billing response is invalid",
    )
}

fn billing_cancelled() -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::Cancelled, "Billing request was cancelled")
}

fn billing_authentication_required() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationRequired,
        "Billing requires an unlocked Account and Session",
    )
}
