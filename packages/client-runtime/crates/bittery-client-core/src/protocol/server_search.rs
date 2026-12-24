use super::*;

/// What is at an address that somebody typed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ServerSearch {
    /// Everything about the Account goes to this address.
    Found {
        server_url: String,
        /// Without mail nobody gets a code, neither for a link nor for a new master password.
        sends_mail: bool,
    },
    /// The way there is not encrypted. Nobody asked it anything yet, because the person decides that.
    NotEncrypted,
    /// This is no address, or something else answers there.
    NoBittery,
    /// Nothing answers. Perhaps the phone has no connection.
    Silent,
}
