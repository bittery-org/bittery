use super::*;

/// A password that Bittery made lately and somebody took along. It is on this Device only.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MadePassword {
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub password: crate::SecretString,
    /// When somebody took it along last.
    pub used_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub website: Option<String>,
    /// The Item that still has its old password. The website may have this one already, so the person has
    /// to save it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits_for: Option<String>,
}

impl fmt::Debug for MadePassword {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("MadePassword([redacted])")
    }
}
