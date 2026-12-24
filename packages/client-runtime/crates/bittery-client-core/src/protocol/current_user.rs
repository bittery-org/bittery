use super::TeamPageRole;
use serde::{Deserialize, Serialize};

/// The fields of the signed-in User that only the Server holds. Name, email, Team and Secret
/// Key hint are local (`AccountStatus.display_identity`); no key material ever crosses here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CurrentUserData {
    pub role: TeamPageRole,
    pub has_recovery_key: bool,
    pub password_changed_at: String,
    /// Absent without a Recovery Key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery_key_created_at: Option<String>,
    /// When the person last showed that they have their Emergency Kit. A new key removes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kit_checked_at: Option<String>,
}

/// What stands on an Emergency Kit. A sheet for one new key has only that one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EmergencyKit {
    pub server_url: String,
    pub email: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "generators", schemars(with = "Option<String>"))]
    pub secret_key: Option<crate::SecretString>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "generators", schemars(with = "Option<String>"))]
    pub recovery_key: Option<crate::SecretString>,
}
