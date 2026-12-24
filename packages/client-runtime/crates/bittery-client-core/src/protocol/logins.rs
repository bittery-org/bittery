use super::*;

/// The logins for a page. When none fits, `similar` says whether its address looks like a saved one.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LoginsForPage {
    /// Only those for exactly this address, or if there is none, those of the same domain. The one that
    /// was used last comes first.
    pub logins: Vec<LoginForPage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub similar: Option<SimilarLogin>,
}

/// A Login in the list for a page. It carries no secret.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LoginForPage {
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub account_id: AccountId,
    pub item_id: String,
    pub title: String,
    pub user_name: String,
    pub vault_id: String,
    pub vault_name: String,
    /// The saved address that was compared with the page.
    pub address: String,
    pub is_exact: bool,
    /// It was saved with https and the page has no encryption. Nothing may be chosen beforehand.
    pub loses_encryption: bool,
    /// Whether the person may add an address to it.
    pub can_add_address: bool,
    /// How many other people see the Login, and so every address that is added to it.
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
    pub other_people: u32,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimilarLogin {
    pub login: LoginForPage,
    /// Perhaps the page is a fake. Otherwise it only has the same name somewhere else.
    pub is_suspicious: bool,
}

/// What a page has a field for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum LoginValue {
    UserName,
    Password,
    OneTimeCode,
}

/// Values that go into a page. Only what was asked for and what the Login has.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LoginValues {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub one_time_code: Option<String>,
}

impl fmt::Debug for LoginValues {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("LoginValues([redacted])")
    }
}

// Which websites somebody uses is nobody's business, also in a log.
impl fmt::Debug for LoginsForPage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("LoginsForPage([redacted])")
    }
}
