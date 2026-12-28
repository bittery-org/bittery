use super::*;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum PasskeyPlace {
    Login { item_id: String },
    NewLogin { vault_id: String },
}

/// A Login that a person can choose, with a passkey of it or as the place for a new one.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PasskeyChoice {
    pub account_id: AccountId,
    /// Absent when it would be a new Login.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_id: Option<String>,
    pub title: String,
    pub user_name: String,
    pub vault_id: String,
    pub vault_name: String,
    /// Absent for a place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credential_id: Option<String>,
}

/// What the website gets. All of it is public.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreatedPasskey {
    pub credential_id: String,
    pub client_data_json: String,
    pub authenticator_data: String,
    pub attestation_object: String,
    /// As a SubjectPublicKeyInfo. The algorithm is always ES256.
    pub public_key: String,
    pub transports: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PasskeyAssertion {
    pub credential_id: String,
    pub client_data_json: String,
    pub authenticator_data: String,
    pub signature: String,
    pub user_handle: String,
}

// Which websites somebody uses is nobody's business, also in a log.
impl fmt::Debug for PasskeyChoice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("PasskeyChoice([redacted])")
    }
}

impl fmt::Debug for CreatedPasskey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("CreatedPasskey([redacted])")
    }
}

impl fmt::Debug for PasskeyAssertion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("PasskeyAssertion([redacted])")
    }
}
