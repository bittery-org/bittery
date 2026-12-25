//! Logins for the other apps on a phone with Android. Only a build for a phone knows these shapes.
use super::*;

/// The app that asks, as the system names it. Anybody can take the name of a package, so it counts only
/// together with a certificate.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhoneApp {
    pub package_name: String,
    /// The SHA-256 of each certificate that ever signed it, in hex. The one of today comes first.
    pub certificates: Vec<String>,
}

/// An app that a person wants a Login for, although no website says that they belong together.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppOfLogin {
    /// As the app called itself then.
    pub name: String,
    pub package_name: String,
}

// Which apps somebody uses is nobody's business, also in a log.
impl fmt::Debug for AppOfLogin {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("AppOfLogin([redacted])")
    }
}
