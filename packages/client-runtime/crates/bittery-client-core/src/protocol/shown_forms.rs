use super::*;

/// One form of a page where somebody showed the fields for a Login. Only places, never what was in them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShownForm {
    /// What it looked like, in the words of the host. When it looks different, the places mean nothing.
    pub form: String,
    /// Which field it is, counted from the top.
    #[cfg_attr(
        feature = "generators",
        schemars(schema_with = "optional_plain_u32_schema")
    )]
    pub user_name: Option<u32>,
    #[cfg_attr(
        feature = "generators",
        schemars(schema_with = "optional_plain_u32_schema")
    )]
    pub password: Option<u32>,
}
