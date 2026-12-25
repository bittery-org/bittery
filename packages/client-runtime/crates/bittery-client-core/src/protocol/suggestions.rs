//! What a phone may show above its keyboard while Bittery is locked.
use super::*;

/// A website, a user name and an ID, and never a password, a code, a title or a note. The system keeps it, so a
/// host asks the person first.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum LoginSuggestion {
    Password {
        item_id: String,
        /// Only the host.
        website: String,
        user_name: String,
    },
    OneTimeCode {
        item_id: String,
        website: String,
        user_name: String,
    },
    Passkey {
        item_id: String,
        rp_id: String,
        user_name: String,
        credential_id: String,
        user_handle: String,
    },
}

// Which websites somebody uses is nobody's business, also in a log.
impl fmt::Debug for LoginSuggestion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("LoginSuggestion([redacted])")
    }
}
