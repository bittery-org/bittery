use crate::server_contract::VaultRole;
use serde::{Deserialize, Serialize};

/// A Vault that somebody gets, and their role in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultAccess {
    pub vault_id: String,
    pub role: VaultRole,
}

/// The same with the name of the Vault. A list has only those that this User manages.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NamedVaultAccess {
    pub vault_id: String,
    pub name: String,
    pub role: VaultRole,
}

/// What became of one person and one Vault.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GivenAccess {
    pub user_id: String,
    pub vault_id: String,
    /// `null` when the person has the Vault now.
    pub refused: Option<crate::RuntimeErrorCode>,
}

/// Somebody who is in the Team and waits for Vaults of their Invitation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WaitingPerson {
    pub user_id: String,
    pub name: String,
    pub email: String,
    pub vaults: Vec<NamedVaultAccess>,
}

/// Eight words for the key of somebody. The words of both languages stand for the same key, because the
/// two people may use the app in different ones.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KeyWords {
    pub en: Vec<String>,
    pub de: Vec<String>,
}
