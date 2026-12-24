use super::*;

/// What a website or an app wants a new passkey for. Bytes are base64url without padding, as WebAuthn
/// spells them.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewPasskey {
    /// Where it was asked for. The host takes it from the browser or the system, never from the page.
    pub origin: String,
    /// Absent when the website means its own host.
    #[serde(default)]
    pub rp_id: Option<String>,
    pub rp_name: String,
    pub user_id: String,
    pub user_name: String,
    pub user_display_name: String,
    pub challenge: String,
    /// The passkeys that the website knows already. With one of them here nothing is created.
    pub excluded: Vec<String>,
    pub place: PasskeyPlace,
    /// From somebody who just typed it. Only then the website hears that the person was verified.
    #[serde(default)]
    #[cfg_attr(feature = "generators", schemars(with = "Option<String>"))]
    pub master_password: Option<crate::SecretString>,
}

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

/// Signing in with a passkey that the person chose.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PasskeyUse {
    /// See `NewPasskey::origin`.
    pub origin: String,
    #[serde(default)]
    pub rp_id: Option<String>,
    pub challenge: String,
    pub item_id: String,
    pub credential_id: String,
    /// See `NewPasskey::master_password`.
    #[serde(default)]
    #[cfg_attr(feature = "generators", schemars(with = "Option<String>"))]
    pub master_password: Option<crate::SecretString>,
}

/// A Login that a person can choose, with a passkey of it or as the place for a new one.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PasskeyChoice {
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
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
