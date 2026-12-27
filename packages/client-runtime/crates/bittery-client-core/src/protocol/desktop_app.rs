//! The native messaging protocol. A browser cannot send a Runtime request.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum AppColors {
    Light,
    Dark,
    #[default]
    System,
}

/// Only Chrome supplies this identity. The URL beyond the origin stays in the browser.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrowserPage {
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
    pub tab_id: u32,
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
    pub frame_id: u32,
    pub document_id: String,
    pub origin: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrowserLogin {
    pub item_id: String,
    pub title: String,
    pub user_name: String,
    pub vault_name: String,
    pub has_code: bool,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum BrowserAction {
    SavePlaces {
        user_name: String,
        password: crate::SecretString,
    },
    Save {
        user_name: String,
        password: crate::SecretString,
        place: SavePlace,
    },
    Passkeys {
        question: BrowserPasskey,
    },
    ChoosePasskey {
        question: BrowserPasskey,
        choice: PasskeyChoice,
    },
    Matches,
    Fill {
        item_id: String,
        wanted: Vec<PageValue>,
    },
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum BrowserAnswer {
    Places { places: Vec<SavePlace>, known: bool },
    Saved,
    Choices { choices: Vec<PasskeyChoice> },
    Created { created: CreatedPasskey },
    Used { assertion: PasskeyAssertion },
    Exists,
    Matches { logins: Vec<BrowserLogin> },
    Filled { values: Vec<FilledValue> },
    Refused,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ToDesktopApp {
    Hello {
        profile: Option<crate::SecretString>,
    },
    Connect,
    AskToUnlock {
        with_biometrics: bool,
    },
    Lock,
    Cancel {
        id: String,
    },
    Act {
        id: String,
        epoch: String,
        account_id: AccountId,
        page: BrowserPage,
        action: Box<BrowserAction>,
    },
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum FromDesktopApp {
    Ready,
    Approved {
        profile: crate::SecretString,
    },
    Declined,
    State {
        epoch: String,
        approved: bool,
        accounts: Vec<BrowserAccount>,
        colors: AppColors,
        biometrics: bool,
    },
    Answer {
        id: String,
        epoch: String,
        answer: BrowserAnswer,
    },
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrowserAccount {
    pub account_id: AccountId,
    /// To tell otherwise identical choices apart when several Accounts are open.
    pub label: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SavePlace {
    pub item_id: Option<String>,
    pub title: String,
    pub vault_id: String,
    pub vault_name: String,
    pub shared: bool,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum BrowserPasskey {
    Use {
        challenge: String,
        rp_id: Option<String>,
        must_verify: bool,
        allowed: Vec<String>,
    },
    Create {
        challenge: String,
        rp_id: Option<String>,
        must_verify: bool,
        rp_name: String,
        user_id: String,
        user_name: String,
        user_display_name: String,
        excluded: Vec<String>,
    },
}

impl BrowserPasskey {
    pub fn needs_verification(&self) -> bool {
        match self {
            Self::Use { must_verify, .. } | Self::Create { must_verify, .. } => *must_verify,
        }
    }
}
