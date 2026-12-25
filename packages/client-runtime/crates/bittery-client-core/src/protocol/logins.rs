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
    /// A phone named a page at home without its port, so nobody knows which service is open there. Then
    /// nothing fits, and nothing may be offered beforehand. Every choice needs `is_foreign`, and no Login
    /// can keep the address.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_port_open: bool,
    /// When none fits: those at the same host in a network at home, each with its own port. They need a
    /// question that shows the address.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub same_host: Vec<LoginForPage>,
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

/// What a page has a field for. The first three are in a Login, then come cards and identities.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum PageValue {
    UserName,
    Password,
    OneTimeCode,
    CardNumber,
    CardName,
    /// Month and year, as `08/29`.
    CardExpiry,
    CardCvv,
    Name,
    FirstName,
    LastName,
    Email,
    Phone,
    Street,
    City,
    State,
    PostalCode,
    Country,
    DateOfBirth,
}

/// One value that goes into a page.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FilledValue {
    #[zeroize(skip)]
    pub value: PageValue,
    pub text: String,
}

impl fmt::Debug for FilledValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("FilledValue([redacted])")
    }
}

/// What somebody typed into a website and sent. A host keeps it for a short time and never stores it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TypedLogin {
    /// Of the page with the fields, from the browser.
    pub address: String,
    /// Empty when the page only asked for a password.
    pub user_name: String,
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub password: crate::SecretString,
}

/// Whether to ask about a login that somebody typed.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum WhatToSave {
    /// It is saved like this.
    Nothing,
    /// Another website is open by now, like one that signs people in for others.
    Elsewhere,
    /// Nobody can say it before an Account is open.
    Locked,
    New {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        /// Where it fits best. The person sees who else is in there before anything is saved.
        vault_id: String,
    },
    /// Another password for one of these. With more than one the person says which.
    Changed { logins: Vec<LoginForPage> },
}

// Which websites somebody uses is nobody's business, also in a log.
impl fmt::Debug for WhatToSave {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("WhatToSave([redacted])")
    }
}

impl fmt::Debug for LoginsForPage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("LoginsForPage([redacted])")
    }
}
