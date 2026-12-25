use super::*;

/// The Logins for exactly this server, and what goes by itself.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerLogins {
    /// The one that was used last comes first.
    pub logins: Vec<LoginForPage>,
    /// One of them, if the person wants to be signed in with it here by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<ServerSignIn>,
    /// Where a new one would go. `None` when the person may write nowhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<VaultPlace>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServerSignIn {
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub account_id: AccountId,
    pub website: String,
    pub item_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultPlace {
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub account_id: AccountId,
    pub vault_id: String,
}

impl fmt::Debug for ServerLogins {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ServerLogins([redacted])")
    }
}

impl fmt::Debug for ServerSignIn {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ServerSignIn([redacted])")
    }
}
