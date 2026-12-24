//! What Core says about the form of an Item while somebody writes in it, and when they save it.
use super::*;

/// A line in which something stands that cannot be right.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum ItemDraftField {
    Title,
    CardNumber,
    ExpiryDate,
    DateOfBirth,
    TotpSecret,
}

/// What somebody has just written in the form of a new Item.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "line",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum WrittenLine {
    LoginTitle {
        text: String,
    },
    Website {
        text: String,
    },
    CardNumber {
        text: String,
    },
    IdentityTitle {
        text: String,
    },
    PersonName {
        first_name: String,
        last_name: String,
    },
}

/// What one line says about the others. An empty text means that there is no guess any more. A line that
/// is not named here has nothing to do with what was written. Nothing takes the place of what somebody
/// wrote themselves.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemSuggestions {
    /// Also for a login whose title is a website. It then takes the place of that title, but only once
    /// somebody has left the line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub website: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_name: Option<String>,
    /// The addresses that somebody signs in with most.
    pub usernames: Vec<String>,
}

impl fmt::Debug for ItemSuggestions {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ItemSuggestions([redacted])")
    }
}

/// What a link or a QR code for one-time codes says.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TotpSetup {
    pub secret: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issuer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_name: Option<String>,
    #[zeroize(skip)]
    pub algorithm: TotpAlgorithm,
    #[zeroize(skip)]
    pub digits: TotpDigits,
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
    pub period: u32,
}

impl fmt::Debug for TotpSetup {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("TotpSetup([redacted])")
    }
}
