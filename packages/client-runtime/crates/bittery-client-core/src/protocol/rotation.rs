use super::*;

/// A Member of the Vault whose key this Account has not verified, or whose key has changed since.
/// The new Vault key is wrapped for nobody before every one of them is verified.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnverifiedVaultMember {
    pub user_id: String,
    pub public_key: String,
}
