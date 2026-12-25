//! Passkeys for whatever asks a phone. Only a build for a phone knows these shapes.
use super::*;

/// Who asks. The host takes it from the system, never from the one that asks.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum PasskeyCaller {
    /// A browser of the list in the app, with a certificate that fits. Android has answered `origin`
    /// for it.
    Browser { origin: String },
    /// Any other app on Android. The website has to name it in its Digital Asset Links.
    App {
        package_name: String,
        /// The SHA-256 of each certificate that ever signed it, in hex. The one of today comes first.
        certificates: Vec<String>,
    },
    /// iOS has checked the website itself.
    System,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhonePasskeyUse {
    pub caller: PasskeyCaller,
    /// Only a browser may leave it out, when the website means its own host.
    #[serde(default)]
    pub rp_id: Option<String>,
    pub challenge: String,
    /// A browser and iOS write the client data themselves and give only its hash. Nobody can see what
    /// is in it, so no app may send one.
    #[serde(default)]
    pub client_data_hash: Option<String>,
    pub item_id: String,
    pub credential_id: String,
    /// The website asks for it. Whether it is so, only Core knows.
    pub needs_person: bool,
}

/// The other fields are those of `NewPasskey`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewPhonePasskey {
    pub caller: PasskeyCaller,
    #[serde(default)]
    pub rp_id: Option<String>,
    pub rp_name: String,
    pub user_id: String,
    pub user_name: String,
    pub user_display_name: String,
    pub challenge: String,
    #[serde(default)]
    pub client_data_hash: Option<String>,
    pub excluded: Vec<String>,
    pub place: PasskeyPlace,
    pub needs_person: bool,
}
