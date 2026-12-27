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
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum BrowserAction {
    Browse {
        include: Option<String>,
        query: Option<String>,
        vault_id: Option<String>,
        category: Option<ItemCategory>,
    },
    Details {
        guard: ItemEditGuard,
    },
    EditLogin {
        guard: ItemEditGuard,
    },
    CreateLogin {
        /// Only a password generated for this website can be saved without a prompt.
        automatic: bool,
        vault_id: String,
        data: Box<EditableLoginItemData>,
    },
    UpdateLogin {
        guard: ItemEditGuard,
        data: Box<EditableLoginItemData>,
        target_vault_id: Option<String>,
    },
    FillFields {
        guard: ItemEditGuard,
        wanted: Vec<PageValue>,
        /// The origin shown with the choice. Navigation invalidates it even within a domain.
        shown_origin: String,
        confirmed_for: Option<String>,
        place: Option<String>,
    },
    ContinueFill {
        guard: ItemEditGuard,
        place: String,
        wanted: Vec<PageValue>,
        user_name: Option<String>,
    },
    FindServerLogins,
    UseServerLogin {
        guard: ItemEditGuard,
    },
    FindShownForms {
        address: String,
    },
    ChangePassword {
        guard: ItemEditGuard,
        password: crate::SecretString,
    },
    UndoPassword {
        guard: ItemEditGuard,
    },
    WasGenerated {
        password: crate::SecretString,
    },
    MakePassword {
        recipe: crate::PasswordRecipe,
    },
    ReadQuietWebsites,
    SetQuietWebsite {
        address: String,
        is_quiet: bool,
    },
    ReadServerSignIns,
    SetServerSignIn {
        address: String,
        guard: Option<ItemEditGuard>,
    },
    NoteMadePassword {
        password: crate::SecretString,
        #[serde(default)]
        address: Option<String>,
        #[serde(default)]
        waits_for: Option<String>,
    },
    ReadMadePasswords,
    ItemTotp {
        guard: ItemEditGuard,
    },
    NoteItemUsed {
        guard: ItemEditGuard,
    },
    ReadItemValue {
        guard: ItemEditGuard,
        step: ItemStep,
    },
    ReadTotpLink {
        link: String,
    },
    SuggestItemValues {
        vault_id: String,
        written: Option<WrittenLine>,
    },
    CountTwins {
        vault_id: String,
        category: ItemCategory,
        title: String,
    },
    RecordActivity,
    CheckItemDraft {
        guard: ItemEditGuard,
        data: Box<EditableLoginItemData>,
    },
    NoteShownForm {
        address: String,
        form: ShownForm,
    },
    SetLoginAddress {
        guard: ItemEditGuard,
        address: String,
        belongs: bool,
    },
    TrashItem {
        guard: ItemEditGuard,
    },
    MoveItem {
        guard: ItemEditGuard,
        target_vault_id: String,
    },
    SetLoginCode {
        guard: ItemEditGuard,
        link: crate::SecretString,
    },

    SavePlaces {
        submitted_origin: String,
        user_name: String,
        password: crate::SecretString,
    },
    Passkeys {
        question: BrowserPasskey,
    },
    ChoosePasskey {
        question: BrowserPasskey,
        choice: Box<BrowserPasskeyChoice>,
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
    Rows {
        hits: Vec<String>,
        rows: Vec<BrowserRow>,
        vaults: Vec<BrowserVault>,
        logins: LoginsForPage,
    },
    Details {
        data: Box<PublicItemDraft>,
    },
    LoginEditor {
        data: Box<EditableLoginItemData>,
    },
    Generated {
        matches: bool,
    },
    Noted,
    PasswordMade {
        made: crate::NewPassword,
    },
    MadePasswords {
        passwords: Vec<MadePassword>,
    },
    ItemTotp {
        code: crate::SecretString,
    },
    QuietWebsites {
        websites: Vec<String>,
    },
    ShownForms {
        forms: Vec<ShownForm>,
    },
    ServerSignIns {
        own: Vec<ServerSignIn>,
    },
    ServerLogins {
        guards: Vec<ItemEditGuard>,
        answer: ServerLogins,
    },
    FilledIn {
        values: Vec<FilledValue>,
        has_more: bool,
    },
    ItemValueRead {
        value: crate::SecretString,
    },
    ItemValuesSuggested {
        suggestions: ItemSuggestions,
    },
    TotpLinkRead {
        setup: Option<TotpSetup>,
    },
    TwinsCounted {
        #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
        count: u32,
    },
    Accepted {
        operation_id: String,
        item_id: String,
        #[serde(with = "decimal_u64")]
        #[cfg_attr(
            feature = "generators",
            schemars(schema_with = "decimal_u64::json_schema")
        )]
        replica_revision: u64,
    },
    ItemDraftRefused {
        field: ItemDraftField,
    },
    ItemDraftFits,
    ItemEditNotSaved {
        operation_id: String,
        rejection_code: String,
    },
    ActivityRecorded,

    Elsewhere,
    Places {
        places: Vec<SavePlace>,
        known: bool,
    },
    Choices {
        choices: Vec<BrowserPasskeyChoice>,
    },
    Created {
        created: CreatedPasskey,
    },
    Used {
        assertion: PasskeyAssertion,
    },
    Exists,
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
    Open,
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
        answer: Box<BrowserAnswer>,
    },
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrowserAccount {
    pub account_id: AccountId,
    /// To tell otherwise identical choices apart when several Accounts are open.
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offline: Option<OfflineStatus>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrowserPasskeyChoice {
    pub account_id: AccountId,
    pub place: SavePlace,
    pub credential_id: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SavePlace {
    pub guard: Option<ItemEditGuard>,
    pub user_name: String,
    pub title: String,
    pub vault_id: String,
    pub vault_name: String,
    pub shared: bool,
    pub color: VaultColor,
    pub icon: Option<String>,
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

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrowserRow {
    pub item: ListedItem,
    pub guard: ItemEditGuard,
    pub username: Option<String>,
    pub address: Option<String>,
    pub used_at: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrowserVault {
    pub vault_id: String,
    pub name: String,
    pub short_form: Option<String>,
    pub color: VaultColor,
    pub vault_type: VaultProjectionType,
    pub icon: Option<String>,
    pub role: VaultRole,
    pub unconfirmed_key_id: Option<String>,
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
    pub people: u32,
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
    pub item_count: u32,
}
