use super::*;

/// The browser extension asks the desktop app for the Master Unlock Key of one Account (ADR 0004).
/// Whoever passes this on learns nothing from it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnlockKeyRequest {
    pub request_id: String,
    pub server_url: String,
    pub user_id: String,
    pub public_key: String,
}

/// The answer. It opens once, for the one that asked and only for a short time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SealedUnlockKey {
    pub request_id: String,
    pub public_key: String,
    pub sealed: String,
}
