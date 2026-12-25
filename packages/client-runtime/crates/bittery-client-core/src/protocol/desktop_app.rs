use super::*;

/// An Account of the desktop app, as the browser extension hears of it (ADR 0004). Every Device has its
/// own `AccountId`, so the Server and the user say which one it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DesktopAppAccount {
    pub server_url: String,
    pub user_id: String,
    pub is_open: bool,
}

/// What the browser extension sends to the desktop app.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ToDesktopApp {
    /// The person clicked and wants to unlock the app: with a finger where they are, or with the password
    /// in the window of the app.
    AskToUnlock {
        with_biometrics: bool,
    },
    RequestUnlockKey {
        request: UnlockKeyRequest,
    },
    /// The person has no Account here yet and clicked to get the ones of the app. The app asks them, every
    /// time and in its own window.
    RequestAccounts {
        request: AccountsRequest,
    },
    /// Everything of `Accounts` is stored. Without this the app ends the Sessions again.
    AccountsTaken {
        request_id: String,
    },
    /// The person has locked the extension.
    Lock,
    /// Somebody uses the extension, so the app does not lock itself.
    NoteUse,
}

/// What the desktop app sends to the browser extension.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum FromDesktopApp {
    /// Always all of it, so that nothing can get lost.
    State {
        accounts: Vec<DesktopAppAccount>,
        colors: AppColors,
        /// Set when a finger or a face would open an Account there now.
        biometrics: Option<BiometricHardware>,
    },
    UnlockKey {
        answer: SealedUnlockKey,
    },
    Accounts {
        answer: SealedAccounts,
    },
    /// The person said no, or nobody has answered.
    AccountsRefused {
        request_id: String,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum AppColors {
    Light,
    Dark,
    #[default]
    System,
}

/// Whom the Accounts are for. Nothing in it proves who asks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountsRequest {
    pub request_id: String,
    /// The answer can only be opened with the other half of this.
    pub public_key: String,
    /// What the Server will know the extension as, and the browser that it is in.
    pub client_id: String,
    pub user_agent: String,
}

/// Address, Secret Key and a Session of each Account, sealed for the extension.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SealedAccounts {
    pub request_id: String,
    pub public_key: String,
    pub sealed: String,
}
