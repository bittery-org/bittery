use super::TeamPageRole;
use serde::{Deserialize, Serialize};

/// The fields of the signed-in User that only the Server holds. Name, email, Team and Secret
/// Key hint are local (`AccountStatus.display_identity`); no key material ever crosses here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "runtime-protocol-contract-schema",
    derive(schemars::JsonSchema)
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CurrentUserData {
    pub role: TeamPageRole,
    pub has_recovery_key: bool,
}
