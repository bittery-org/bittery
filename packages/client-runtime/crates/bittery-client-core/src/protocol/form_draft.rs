//! What somebody was writing when Bittery locked.
use super::*;

/// The form that a draft belongs to.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum DraftPlace {
    New { category: crate::ItemCategory },
    Item { item_id: String },
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FormDraft {
    pub place: DraftPlace,
    /// The Vault that somebody has chosen in the form.
    pub vault_id: String,
    /// As the host has kept it.
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub content: crate::SecretString,
}

impl fmt::Debug for FormDraft {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("FormDraft([redacted])")
    }
}
