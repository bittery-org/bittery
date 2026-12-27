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
    /// Everything about the Account goes to this address. It has the secret part, so a page shows only
    /// its host.
    Found {
        server_url: String,
        /// Without mail nobody gets a code, neither for a link nor for a new master password.
        sends_mail: bool,
    },
    /// A Bittery is there and answers only people with its whole address. `has_secret` says whether this
    /// one had a secret part, which is a wrong one then.
    Closed { has_secret: bool },
    /// The way there is not encrypted. Nobody asked it anything yet, because the person decides that.
    NotEncrypted,
    /// This code names a different key than the one the Device knows. No connection has been made.
    KeyChanged,
    /// This is no address, or something else answers there.
    NoBittery,
    /// Nothing answers. Perhaps the phone has no connection.
    Silent,
}
