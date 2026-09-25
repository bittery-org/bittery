//! Closed Billing presentation for one Account. Provider identifiers never cross this seam.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "kebab-case")]
pub enum BillingDeploymentMode {
    Cloud,
    SelfHosted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase")]
pub enum BillingPlanId {
    Free,
    Personal,
    Family,
    Team,
}

/// The paid plans a checkout may target; the free plan never needs one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase")]
pub enum BillingCheckoutPlan {
    Personal,
    Family,
    Team,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "snake_case")]
pub enum BillingSubscriptionStatus {
    None,
    Incomplete,
    Trialing,
    Active,
    PastDue,
    Canceled,
    Unpaid,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BillingEntitlementFlags {
    pub sentinel: bool,
    pub team_management: bool,
    pub vault_sharing: bool,
    pub share_links: bool,
    pub billing_portal: bool,
    pub attachments: bool,
}

/// `None` is unlimited. Byte and count limits are canonical decimal strings on the wire.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BillingEntitlementLimits {
    #[serde(with = "crate::wire::optional_decimal_u64")]
    #[cfg_attr(
        feature = "runtime-protocol-contract-schema",
        schemars(schema_with = "crate::wire::optional_decimal_u64::json_schema")
    )]
    pub attachment_max_file_size_bytes: Option<u64>,
    #[serde(with = "crate::wire::optional_decimal_u64")]
    #[cfg_attr(
        feature = "runtime-protocol-contract-schema",
        schemars(schema_with = "crate::wire::optional_decimal_u64::json_schema")
    )]
    pub attachment_storage_bytes: Option<u64>,
    #[serde(with = "crate::wire::optional_decimal_u64")]
    #[cfg_attr(
        feature = "runtime-protocol-contract-schema",
        schemars(schema_with = "crate::wire::optional_decimal_u64::json_schema")
    )]
    pub share_links: Option<u64>,
    #[serde(with = "crate::wire::optional_decimal_u64")]
    #[cfg_attr(
        feature = "runtime-protocol-contract-schema",
        schemars(schema_with = "crate::wire::optional_decimal_u64::json_schema")
    )]
    pub shared_vaults: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BillingEntitlementsData {
    pub mode: BillingDeploymentMode,
    pub billing_enabled: bool,
    pub plan: BillingPlanId,
    pub status: BillingSubscriptionStatus,
    pub is_active: bool,
    pub entitlements: BillingEntitlementFlags,
    pub limits: BillingEntitlementLimits,
}

/// The subscription as the owner or an admin sees it. Payment-provider customer, price and
/// subscription identifiers stay on the Server; only whether a customer exists is exposed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BillingStatusData {
    pub enabled: bool,
    pub provider_configured: bool,
    pub plan: BillingPlanId,
    pub status: BillingSubscriptionStatus,
    pub is_active: bool,
    pub requires_payment: bool,
    pub cancel_at_period_end: bool,
    pub current_period_end: Option<String>,
    #[cfg_attr(
        feature = "runtime-protocol-contract-schema",
        schemars(schema_with = "nullable_count_schema")
    )]
    pub seats_purchased: Option<u32>,
    pub has_billing_customer: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AttachmentUsageData {
    pub mode: BillingDeploymentMode,
    pub attachments_enabled: bool,
    #[serde(with = "crate::wire::decimal_u64")]
    #[cfg_attr(
        feature = "runtime-protocol-contract-schema",
        schemars(schema_with = "crate::wire::decimal_u64::json_schema")
    )]
    pub committed_storage_bytes: u64,
    /// `None` is unlimited.
    #[serde(with = "crate::wire::optional_decimal_u64")]
    #[cfg_attr(
        feature = "runtime-protocol-contract-schema",
        schemars(schema_with = "crate::wire::optional_decimal_u64::json_schema")
    )]
    pub quota_bytes: Option<u64>,
}

#[cfg(feature = "runtime-protocol-contract-schema")]
fn nullable_count_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({ "type": ["integer", "null"], "minimum": 0 })
}
