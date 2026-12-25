use crate::server_contract::VaultColor;
use crate::wire::{decimal_i64, decimal_u64};
use serde::{Deserialize, Deserializer, Serialize};

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::{collections::BTreeMap, fmt};
use tokio::sync::watch;
use zeroize::{Zeroize, ZeroizeOnDrop};
#[cfg(test)]
pub(crate) mod answers;
#[cfg(feature = "mobile")]
mod app_logins;
mod current_user;
mod desktop_app;
mod device_sessions;
mod form_draft;
mod give_access;
mod invitations;
mod item_form;
mod item_list;
mod logins;
mod made_passwords;
mod my_invitations;
mod passkeys;
#[cfg(feature = "mobile")]
mod password_report;
#[cfg(feature = "mobile")]
mod phone_passkeys;
mod server_logins;
mod server_search;
mod shown_forms;
#[cfg(feature = "mobile")]
mod suggestions;
mod team_admin;
mod team_page;
mod unlock_handover;
#[cfg(feature = "mobile")]
pub use app_logins::{AppOfLogin, PhoneApp};
pub use current_user::{CurrentUserData, EmergencyKit};
pub use desktop_app::{
    AccountsRequest, AppColors, DesktopAppAccount, FromDesktopApp, SealedAccounts, ToDesktopApp,
};
pub use device_sessions::DeviceSession;
pub use form_draft::{DraftPlace, FormDraft};
pub use give_access::{GivenAccess, KeyWords, NamedVaultAccess, VaultAccess};
pub use invitations::{InvitationAdminAction, InvitationToken};
pub use item_form::{ItemDraftField, ItemSuggestions, TotpSetup, WrittenLine};
pub use item_list::{
    CardScheme, HitReason, ItemDetail, ItemHeading, ItemHit, ItemListProjection, ItemPlace,
    ItemPlacesProjection, ItemSearchResult, ItemSection, ItemSorting, ItemStep, ListedItem,
    OpenItemProjection, OpenedItem, TagLook, VaultHit,
};
pub use logins::{
    FilledValue, LoginForPage, LoginsForPage, PageValue, SimilarLogin, TypedLogin, WhatToSave,
};
pub use made_passwords::MadePassword;
pub use my_invitations::{MyInvitationAction, MyTeamInvitation};
pub use passkeys::{
    CreatedPasskey, NewPasskey, PasskeyAssertion, PasskeyChoice, PasskeyPlace, PasskeyUse,
};
#[cfg(feature = "mobile")]
pub use password_report::{
    LeakProgress, PasswordGroup, PasswordProblem, PasswordReportProjection, Protects,
    ReportedPassword,
};
#[cfg(feature = "mobile")]
pub use phone_passkeys::{NewPhonePasskey, PasskeyCaller, PhonePasskeyUse};
pub use server_logins::{ServerLogins, ServerSignIn, VaultPlace};
pub use server_search::ServerSearch;
pub use shown_forms::ShownForm;
#[cfg(feature = "mobile")]
pub use suggestions::LoginSuggestion;
pub use team_admin::{
    AuditActionGroup, AuditActionGroupFilter, AuditEventActor, AuditEventEntity, AuditEventNetwork,
    AuditEventResult, AuditEventSource, AuditLogData, AuditLogEvent, AuditLogQuery,
    AuditResultFilter, TeamAdminData, TeamMemberAccess, TeamMemberDevice, TeamMemberShareLink,
    TeamMemberShareLinkStatus, TeamMemberVaultAccess, MAX_AUDIT_LOG_EVENTS,
};
pub use team_page::{
    TeamPageData, TeamPageDetails, TeamPageFieldError, TeamPageInvitation, TeamPageLockedAccount,
    TeamPageMember, TeamPageProblem, TeamPageRole, TeamPageUser,
};
pub use unlock_handover::{SealedUnlockKey, UnlockKeyRequest};

macro_rules! string_id {
    ($name:ident) => {
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl From<&str> for $name {
            fn from(value: &str) -> Self {
                Self(value.to_owned())
            }
        }

        impl From<String> for $name {
            fn from(value: String) -> Self {
                Self(value)
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0
            }
        }
    };
}

string_id!(AccountId);
string_id!(Incarnation);

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum RuntimeRequest {
    /// Every person gets every Vault with the role that stands there. A personal Vault becomes a shared
    /// one first. The answer says for each pair whether it worked, and the same request may be repeated.
    GiveAccess {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        user_ids: Vec<String>,
        vaults: Vec<VaultAccess>,
    },
    /// This person does not get the Vault they wait for.
    DismissWaitingVault {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        vault_id: String,
        user_id: String,
    },
    /// Nobody who manages these Vaults sees any more what this former Member could see.
    HideFormerMember {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        user_id: String,
    },
    /// Eight words for the key that this Device uses for a person of the Team, or without `user_id` for
    /// the own one. They are only shown.
    ReadKeyWords {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        #[serde(default)]
        user_id: Option<String>,
    },
    /// Makes a Member an admin of the Team, or an admin a Member.
    UpdateTeamMemberRole {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        team_id: String,
        user_id: String,
        role: crate::server_contract::TeamRole,
    },
    /// Ends this User's membership and, with it, the Session.
    LeaveTeam {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        team_id: String,
    },
    /// With `lock_account` the person can no longer sign in at all. The Server allows that only where
    /// `TeamPageMember::can_be_locked` says so.
    RemoveTeamMember {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        team_id: String,
        user_id: String,
        lock_account: bool,
    },
    /// Somebody whose Account this Team has locked can sign in again.
    UnlockAccount {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        team_id: String,
        user_id: String,
    },
    RemoveVaultMember {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        vault_id: String,
        user_id: String,
    },
    ReplaceVaultKey {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        vault_id: String,
        /// How many entries that do not open the person has agreed to leave behind.
        #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
        accepted_unreadable: u32,
    },
    /// The person asked whoever manages the Vault and trusts its new key. `key_id` is the
    /// `unconfirmed_key_id` they were shown, so no other key is confirmed by accident.
    ConfirmVaultKey {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        vault_id: String,
        key_id: String,
    },
    ListMyTeamInvitations {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    /// `link_token` comes from an opened link. Without it the Invitation has to be in the User's list,
    /// which is empty while their address is not confirmed.
    AcceptMyTeamInvitation {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        invitation_id: String,
        #[serde(default)]
        #[cfg_attr(feature = "generators", schemars(with = "Option<String>"))]
        link_token: Option<InvitationToken>,
    },
    DeclineMyTeamInvitation {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        invitation_id: String,
        #[serde(default)]
        #[cfg_attr(feature = "generators", schemars(with = "Option<String>"))]
        link_token: Option<InvitationToken>,
    },
    /// The Vaults wait after the person has joined, until somebody who manages them gives access.
    CreateTeamInvitation {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        team_id: String,
        email: String,
        role: crate::server_contract::TeamRole,
        vaults: Vec<VaultAccess>,
    },
    /// Replaces the Vaults of an open Invitation.
    SetTeamInvitationVaults {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        team_id: String,
        invitation_id: String,
        vaults: Vec<VaultAccess>,
    },
    CancelTeamInvitation {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        team_id: String,
        invitation_id: String,
    },
    ResendTeamInvitation {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        team_id: String,
        invitation_id: String,
    },
    ReadTeamPage {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    ReadCurrentUser {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    /// 1 to 100 characters. Others see it with their next Sync.
    ChangeName {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        name: String,
    },
    /// The person types the last five characters of the Secret Key from their Emergency Kit. After a
    /// right answer the Server stores the date.
    CheckEmergencyKit {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        last_characters: crate::SecretString,
    },
    /// Makes a password. Needs no Account.
    MakePassword { recipe: crate::PasswordRecipe },
    /// How good a password is that somebody typed. Needs no Account.
    #[cfg(feature = "mobile")]
    #[cfg_attr(feature = "generators", schemars(extend("x-mobile" = true)))]
    RatePassword {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        password: crate::SecretString,
    },
    /// The text of the QR code on the sheet, which `ReadEmergencyKit` reads. Needs no Account.
    WriteEmergencyKit { kit: EmergencyKit },
    ReadEmergencyKit {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        text: crate::SecretString,
    },
    ReadDeviceSessions {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    RenameDeviceSession {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        session_id: String,
        device_name: String,
    },
    RevokeDeviceSession {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        session_id: String,
    },
    /// The current Team and its members.
    ReadTeamAdmin {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    /// One member of the current Team's access inventory.
    ReadTeamMemberAccess {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        user_id: String,
    },
    ReadAuditLog {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        query: AuditLogQuery,
    },
    UpdateTeam {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        team_id: String,
        name: String,
    },
    UpdateVaultMemberRole {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        vault_id: String,
        user_id: String,
        role: crate::server_contract::VaultRole,
    },
    /// The whole address of the Server, and whether share links open without it. Online-only.
    ReadServerAddress {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    /// Only for administrators of the Server. Online-only.
    SetShareLinksOpen {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        open: bool,
    },
    /// Online-only. The Server takes the address of the admin who asks.
    SendTestMail {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    /// Online-only, like the four commands below. `image` is the picture file in base64; the
    /// Server decides whether it is one.
    SetTeamImage {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        team_id: String,
        image: String,
    },
    RemoveTeamImage {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        team_id: String,
    },
    SetVaultImage {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        vault_id: String,
        image: String,
    },
    RemoveVaultImage {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        vault_id: String,
    },
    /// Hands a personal Vault to the Team or takes a Shared vault back. The key stays the same.
    ConvertVaultType {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        vault_id: String,
        vault_type: CreateVaultType,
    },
    DisableTravelMode {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        master_password: crate::SecretString,
    },
    EnableTravelMode {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        /// Everything else goes from every Device, also what somebody shares later.
        staying_vault_ids: Vec<String>,
    },
    /// The Accounts of this Device and what each would lose in a reset.
    InspectLocalData,
    /// Deletes every local database. Offered only while they cannot be read.
    ResetLocalData,
    AcknowledgeLostChanges {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    /// Saves the content of a change that was refused as new Items, and lets the change go.
    SaveUnsavedChange {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        operation_id: String,
        vault_id: String,
    },
    /// Lets one of them go for good.
    DismissUnsavedChange {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        operation_id: String,
    },
    /// Saves every change that was refused with `server_is_older`, in one step. Each Item goes back to
    /// its place. `vault_id` is for those whose own Vault is gone. Without it they stay as they are.
    SaveNewerItems {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        vault_id: Option<String>,
    },
    /// Answers which version of an Item counts that two people changed. `guard` is that of the Item as
    /// the person saw it with the question.
    ChooseVersion {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        operation_id: String,
        keep: VersionToKeep,
        guard: ItemEditGuard,
    },
    /// The sign that suits a new Vault with this name. Needs no Account.
    SuggestVaultIcon { name: String },
    /// Looks whether a Bittery answers at what somebody typed as its address.
    ///
    /// Every `server_url` of a request may be the whole address with its secret part, and has to be when
    /// the Server is closed without it.
    FindServer {
        address: String,
        /// The person allows plain HTTP to another computer.
        insecure_transport_confirmed: bool,
    },
    /// How the Secret Key for this address begins, for somebody who has two Emergency Kits.
    ReadSecretKeyHint {
        server_url: String,
        email: String,
        insecure_transport_confirmed: bool,
    },
    SignIn {
        server_url: String,
        email: String,
        master_password: String,
        secret_key: String,
        insecure_transport_confirmed: bool,
    },
    /// Creates the two keys for the Emergency Kit. Core keeps them until the signup ends, and answers
    /// with them only here.
    PrepareSignup,
    /// Registers the prepared Account and opens it. Every error but `OutcomeUnknown` means that no
    /// Account was created, and every error ends the prepared signup.
    CompleteSignup {
        server_url: String,
        email: String,
        name: String,
        /// What the first Vault is called, in the language of the person.
        vault_name: String,
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        master_password: crate::SecretString,
        #[cfg_attr(feature = "generators", schemars(with = "Option<String>"))]
        invitation_token: Option<InvitationToken>,
        insecure_transport_confirmed: bool,
    },
    /// Sends the code that `VerifyRecovery` asks for. The answer never says whether there is an Account.
    SendRecoveryCode {
        server_url: String,
        email: String,
        insecure_transport_confirmed: bool,
    },
    /// Proves the email address of a recovery with the emailed code.
    VerifyRecovery {
        server_url: String,
        email: String,
        code: String,
        insecure_transport_confirmed: bool,
    },
    /// Checks the Recovery Key and creates the two keys that take the place of the old ones, so that the
    /// person can save them before they count. Nothing changes yet. Core answers with them only here.
    PrepareRecovery {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        recovery_key: crate::SecretString,
    },
    /// Gives the Account the new master password and the two prepared keys. The old ones open nothing
    /// from then on. Every error but `OutcomeUnknown` means that the old credentials stay. After
    /// `ConnectionRequired`, `RetryableTransport` and `RateLimited` the host may ask again with the same
    /// keys; every other error ends the recovery.
    RecoverAccount {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        new_master_password: crate::SecretString,
    },
    /// Forgets a prepared signup, recovery or key. The Server keeps what it already applied.
    DiscardAccountSetup,
    /// Creates the key that the next change of this kind will use, so that the person can save it
    /// before it counts. Nothing changes yet. Core answers with the key only here.
    PrepareAccountKey {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        current_master_password: crate::SecretString,
        kind: AccountKeyKind,
    },
    /// Proves the master password and has the Server send a code to the new address, unless it sends no
    /// mail. Nothing changes yet.
    PrepareEmailChange {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        current_master_password: crate::SecretString,
        new_email: String,
    },
    /// Changes how an unlocked Account is opened. Online only and never queued. `CredentialsRejected`
    /// means that the current master password is wrong, `NotApplied` that the current credentials still
    /// sign in, and `OutcomeUnknown` that nobody could find out which
    /// credentials do. Both can be repeated, also when the first attempt did arrive.
    ChangeCredentials {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        current_master_password: crate::SecretString,
        change: CredentialChange,
    },
    BiometricAvailability {
        #[cfg_attr(feature = "generators", schemars(with = "Vec<String>"))]
        account_ids: Vec<AccountId>,
    },
    SetBiometricEnabled {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        enabled: bool,
    },
    BiometricUnlock {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        prompt_message: String,
    },
    BiometricUnlockAccounts {
        #[cfg_attr(feature = "generators", schemars(with = "Vec<String>"))]
        account_ids: Vec<AccountId>,
        prompt_message: String,
    },
    /// In the browser extension: what the desktop app says about its Accounts, always all of it. `None`
    /// means that it cannot be reached any more. The answer is `UnlockKeysRequested` for what is open
    /// there and may open here by itself. `asker` is what the app verifies this program as.
    FollowDesktopApp {
        asker: String,
        accounts: Option<Vec<DesktopAppAccount>>,
    },
    /// The same for one Account after a click of the person. What the app answers goes into
    /// `UnlockWithKey` within 30 seconds.
    RequestUnlockKey {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        asker: String,
    },
    /// Answers `AccessChanged`. `AccessDenied` means that the answer opens nothing, and
    /// `AuthenticationRequired` that this Device needs the password.
    UnlockWithKey { answer: SealedUnlockKey },
    /// In a browser extension without an Account, after a click of the person: asks the desktop app for
    /// its Accounts. The answer is `AccountsRequested`, and what the app answers goes into
    /// `TakeAccounts` within 90 seconds.
    RequestAccounts { asker: String, user_agent: String },
    /// Answers `AccountsTaken` with those that were not here yet. `AccessDenied` means that nothing was
    /// stored.
    TakeAccounts { answer: SealedAccounts },
    SetMasterPasswordReentryPeriod {
        #[serde(with = "decimal_i64")]
        #[cfg_attr(
            feature = "generators",
            schemars(schema_with = "decimal_i64::json_schema")
        )]
        period_ms: i64,
    },
    LocalSecuritySettings {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    SetInactivityTimeout {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        #[serde(with = "decimal_i64")]
        #[cfg_attr(
            feature = "generators",
            schemars(schema_with = "decimal_i64::json_schema")
        )]
        timeout_ms: i64,
    },
    RecordActivity {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        kind: ActivityKind,
    },
    /// Decides again what this Runtime may show. A host sends it when a tab comes back, and when
    /// another tab changed what both of them share.
    RecheckDevice,
    /// The Device is online again. Whatever waits for its next attempt goes at once.
    NetworkReturned,
    /// The language of the app, which can be another one than that of the Device or browser. Every
    /// request to a Server names it from now on. A host says it at its start and after each change.
    SetLanguage { language: crate::WordLanguage },
    DeviceSetup {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    QuickUnlockAccounts {
        #[cfg_attr(feature = "generators", schemars(with = "Vec<String>"))]
        account_ids: Vec<AccountId>,
        master_password: String,
    },
    QuickUnlock {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        master_password: String,
    },
    /// Retires this Account's live keys and plaintext delivery while the Device keeps the
    /// material one master password reopens.
    Lock {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    /// Ends local ownership: the same retirement as `Lock`, and the Device forgets the
    /// Quick Unlock material and Session, so this Account needs a full Sign-in again.
    SignOut {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    /// Irreversibly removes exactly the explicitly named Account from this Device.
    RemoveAccount {
        #[cfg_attr(
            feature = "generators",
            schemars(with = "String", regex(pattern = "^[\\s\\S]+$"))
        )]
        account_id: AccountId,
    },
    /// Deletes the unlocked Account at the Server and then removes it from this Device. Online only.
    /// `CredentialsRejected` means a wrong master password. After `OutcomeUnknown` the same request, or
    /// the next Quick unlock, finds out whether the Account still exists.
    DeleteAccount {
        #[cfg_attr(
            feature = "generators",
            schemars(with = "String", regex(pattern = "^[\\s\\S]+$"))
        )]
        account_id: AccountId,
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        master_password: crate::SecretString,
        confirm_email: String,
    },
    /// Irreversibly removes every Runtime-owned Account and Device record.
    Wipe,
    DeleteVault {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        vault_id: String,
    },
    UpdateVault {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        vault_id: String,
        name: Option<String>,
        icon: VaultTextPatch,
        /// Two to five characters without spaces, for example the initials of a customer.
        #[serde(default, skip_serializing_if = "VaultTextPatch::is_unchanged")]
        short_form: VaultTextPatch,
        /// Absent when it stays as it is.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        color: Option<VaultColor>,
    },
    CreateVault {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        name: String,
        vault_type: CreateVaultType,
        icon: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        short_form: Option<String>,
        /// Without a choice it gets the one that is used least.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        color: Option<VaultColor>,
    },
    CreateItem {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        vault_id: String,
        #[serde(deserialize_with = "deserialize_editable_item_draft")]
        #[cfg_attr(feature = "generators", schemars(with = "EditableItemDraft"))]
        draft: ItemDraft,
    },
    ImportItems {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        vault_id: String,
        // `replica::MAX_IMPORT_ITEMS` owns the bound every accepting, fetching, and validating
        // path enforces, including the one this schema publishes to hosts.
        #[cfg_attr(
            feature = "generators",
            schemars(length(max = crate::replica::MAX_IMPORT_ITEMS))
        )]
        items: Vec<ImportItemDraft>,
    },
    UpdateItem {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
        guard: ItemEditGuard,
        #[serde(deserialize_with = "deserialize_editable_item_draft")]
        #[cfg_attr(feature = "generators", schemars(with = "EditableItemDraft"))]
        draft: ItemDraft,
        /// The credential IDs of passkeys that the Login loses with this edit. All others stay with it.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        removed_passkeys: Vec<String>,
        /// The Vault that the Item goes to with this edit. It is one change, so nobody in the Vault that it
        /// leaves gets the new content, also when the Server refuses it. New files and new names follow
        /// afterwards, each with `vault_id`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target_vault_id: Option<String>,
    },
    /// Keeps what somebody is writing in a form until the next unlock, so that a Lock takes nothing away.
    /// It is in memory only, sealed, and the last one replaces the one before. One that is longer than
    /// 256 KiB is not kept. It goes when its Item is changed with `UpdateItem` or its Vault stays at home.
    KeepDraft {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        place: DraftPlace,
        vault_id: String,
        /// The form in the words of the host. Only the same host reads it again, without its files.
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        content: crate::SecretString,
    },
    /// Answers `DraftRead`. A host asks right after an unlock and opens the form again.
    ReadDraft {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    /// Somebody has closed the form, or has saved a new Item with it.
    DropDraft {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    /// How many Items go when this Vault is deleted, with those that nobody can read.
    CountVaultItems {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        vault_id: String,
    },
    /// Whether `UpdateItem` would take this form. A host asks before it changes the files of the Item,
    /// because a file that is gone does not come back with the form.
    CheckItemDraft {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        guard: ItemEditGuard,
        #[serde(deserialize_with = "deserialize_editable_item_draft")]
        #[cfg_attr(feature = "generators", schemars(with = "EditableItemDraft"))]
        draft: ItemDraft,
    },
    /// The Logins that belong to the page at `address`, in every open Account. The host takes it from
    /// the browser or the system. What a page may get still needs a choice of the person.
    FindLogins { address: String },
    /// Hands out what a page has fields for, after a person chose this Login for it. The host takes
    /// `address` from the browser or the system. `is_foreign` says that the person saw both addresses
    /// and wants it all the same: without it only a Login that belongs to the page is filled in.
    FillIn {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
        address: String,
        wanted: Vec<PageValue>,
        is_foreign: bool,
        /// Where somebody is, for example a tab. With it the rest of a Login comes by itself on the pages
        /// after this one, through `FillInNext`.
        #[serde(default)]
        place: Option<String>,
    },
    /// The page that is there now after a `FillIn` with this `place`. Core hands out the password and the
    /// one-time code once each, for three minutes, until the next Lock and only to a page that fits the
    /// Login like the first one. `address` comes from the browser, and `user_name` is the one that the page
    /// shows. Without `has_more` in the answer it is over.
    FillInNext {
        place: String,
        address: String,
        #[serde(default)]
        user_name: Option<String>,
        wanted: Vec<PageValue>,
    },
    /// A server asks who somebody is before it shows this page. `address` comes from the browser, and
    /// `account_id` is the one that is shown. Answers `ServerLogins`.
    FindServerLogins {
        address: String,
        #[cfg_attr(feature = "generators", schemars(with = "Option<String>"))]
        #[serde(default)]
        account_id: Option<AccountId>,
    },
    /// Hands out user name and password of a Login for exactly this server. Answers `FilledIn`.
    UseServerLogin {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
        address: String,
    },
    /// From now on the server gets this Login by itself, only on this Device and only with encryption.
    /// Without `item_id` nobody goes there by itself any more.
    SetServerSignIn {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        address: String,
        item_id: Option<String>,
    },
    /// Answers `ServerSignIns`, the last one first.
    ReadServerSignIns {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    /// Says whether the website of this page belongs to a Login. It counts for everybody who sees the
    /// Login, and the other answer takes it back.
    SetLoginAddress {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
        address: String,
        belongs: bool,
    },
    /// Whether to save what somebody typed, once the website has gone on to `page`. It looks into every
    /// open Account and prefers `account_id` for something new.
    FindWhatToSave {
        typed: TypedLogin,
        page: String,
        #[serde(default)]
        #[cfg_attr(feature = "generators", schemars(with = "Option<String>"))]
        account_id: Option<AccountId>,
    },
    /// The old password stays with the Item, as after every edit.
    SetLoginPassword {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        password: crate::SecretString,
    },
    /// A Login makes one-time codes from now on. `link` is what a website shows for that, as a QR code. A
    /// Login that makes some already keeps its own.
    SetLoginCode {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        link: crate::SecretString,
    },
    /// The passkeys that a website may be signed in with, in every open Account. The host takes
    /// `origin` from the browser or the system. Without `allowed` every one of them fits.
    FindPasskeys {
        origin: String,
        #[serde(default)]
        rp_id: Option<String>,
        allowed: Vec<String>,
    },
    /// Where a new passkey could go: the Logins of this website, the one of the same user first, and
    /// then a new Login in each Vault. Nothing that this person may only read.
    FindPasskeyPlaces {
        origin: String,
        #[serde(default)]
        rp_id: Option<String>,
        user_name: String,
    },
    UsePasskey {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        passkey: PasskeyUse,
    },
    /// Answers once the passkey is stored here.
    CreatePasskey {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        passkey: NewPasskey,
    },
    /// The Logins for another app on the phone: those whose website names it, and those that the person
    /// wants for it.
    #[cfg(feature = "mobile")]
    #[cfg_attr(feature = "generators", schemars(extend("x-mobile" = true)))]
    FindLoginsForApp { app: PhoneApp },
    /// `FillIn` for another app. `is_foreign` says that the person saw the app beside the website of the
    /// Login and wants it all the same.
    #[cfg(feature = "mobile")]
    #[cfg_attr(feature = "generators", schemars(extend("x-mobile" = true)))]
    FillInApp {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
        app: PhoneApp,
        wanted: Vec<PageValue>,
        is_foreign: bool,
    },
    #[cfg(feature = "mobile")]
    #[cfg_attr(feature = "generators", schemars(extend("x-mobile" = true)))]
    FindWhatToSaveForApp {
        app: PhoneApp,
        user_name: String,
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        password: crate::SecretString,
        #[serde(default)]
        #[cfg_attr(feature = "generators", schemars(with = "Option<String>"))]
        account_id: Option<AccountId>,
    },
    /// The person wants this Login for the app next time too. It counts on this Device, and for no other
    /// app that takes the same name.
    #[cfg(feature = "mobile")]
    #[cfg_attr(feature = "generators", schemars(extend("x-mobile" = true)))]
    RememberLoginApp {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
        app: PhoneApp,
        /// As the app calls itself.
        name: String,
    },
    #[cfg(feature = "mobile")]
    #[cfg_attr(feature = "generators", schemars(extend("x-mobile" = true)))]
    ForgetLoginApp {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
        package_name: String,
    },
    /// `FindPasskeys` for whatever asks a phone.
    #[cfg(feature = "mobile")]
    #[cfg_attr(feature = "generators", schemars(extend("x-mobile" = true)))]
    FindPhonePasskeys {
        caller: PasskeyCaller,
        #[serde(default)]
        rp_id: Option<String>,
        allowed: Vec<String>,
    },
    #[cfg(feature = "mobile")]
    #[cfg_attr(feature = "generators", schemars(extend("x-mobile" = true)))]
    FindPhonePasskeyPlaces {
        caller: PasskeyCaller,
        #[serde(default)]
        rp_id: Option<String>,
        user_name: String,
    },
    /// Answers `PersonRequired` when the website wants to know that the person is there and Core has
    /// seen no proof within the last minute. An unlock is one, and it counts once.
    #[cfg(feature = "mobile")]
    #[cfg_attr(feature = "generators", schemars(extend("x-mobile" = true)))]
    UsePhonePasskey {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        passkey: PhonePasskeyUse,
    },
    #[cfg(feature = "mobile")]
    #[cfg_attr(feature = "generators", schemars(extend("x-mobile" = true)))]
    CreatePhonePasskey {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        passkey: NewPhonePasskey,
    },
    DuplicateItem {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        source_item_id: String,
        source_guard: ItemDuplicateGuard,
        title: String,
    },
    SetItemFavorite {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
        favorite: bool,
    },
    /// Looks for Items, Vaults and tags. Nothing secret is searched or answered.
    SearchItems {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        query: String,
        /// The Vault that somebody looks at. What is in it comes first.
        vault_id: Option<String>,
    },
    /// What the form of a new Item can fill in by itself. It asks no server.
    SuggestItemValues {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        /// The Vault that the Item goes into.
        vault_id: String,
        /// The line that somebody writes in. Nothing for a form that has just opened.
        written: Option<WrittenLine>,
    },
    /// How many Items of this kind in this Vault have that name already. They are hard to tell apart later.
    CountTwins {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        vault_id: String,
        category: ItemCategory,
        title: String,
    },
    /// How many passwords somebody could see in these Vaults, also counting where else one of them is used.
    CountPasswordsSeen {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        vault_ids: Vec<String>,
    },
    /// Reads the text of a clipboard or a camera that sets up one-time codes, if it is one.
    ReadTotpLink { link: String },
    /// One value of an Item to copy it, for a host whose list has none. A code has a request of its own.
    ReadItemValue {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
        step: ItemStep,
    },
    /// Somebody copied a secret of this Item, filled it in, signed in with it or opened its website.
    /// Looking at it does not count. Only this Device remembers it.
    NoteItemUsed {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
    },
    NoteVaultOpened {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        vault_id: String,
    },
    /// Somebody takes a password along that Bittery made: they copy it, fill it in or save it. Not for one
    /// that was only tried. It stays on this Device for 30 days, the last 20 of them
    /// and every one that an Item still waits for.
    ///
    /// `waits_for` is the Login that it is meant for. It waits until that has another password than now.
    /// The same password once more without it means that nothing waits any more.
    NoteMadePassword {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        password: crate::SecretString,
        /// The page that it is for, if the host knows it. Core keeps only the website.
        #[serde(default)]
        address: Option<String>,
        #[serde(default)]
        waits_for: Option<String>,
    },
    /// Answers `MadePasswords`, the last one first.
    ReadMadePasswords {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    /// Somebody showed which fields of this page are for a Login. It counts for exactly this address,
    /// without what stands behind the path, and only on this Device.
    NoteShownForm {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        address: String,
        form: ShownForm,
    },
    /// Answers `ShownForms` with those for this page, from every open Account.
    FindShownForms { address: String },
    /// What the system may show above its keyboard for this Account. Nothing of a Vault that stays at home.
    #[cfg(feature = "mobile")]
    #[cfg_attr(feature = "generators", schemars(extend("x-mobile" = true)))]
    ReadLoginSuggestions {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    /// Whether `FindWhatToSave` stays silent on the website of this page. Only on this Device.
    SetQuietWebsite {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        address: String,
        is_quiet: bool,
    },
    /// Answers `QuietWebsites`, the last one first.
    ReadQuietWebsites {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    /// Whether Core asks Have I Been Pwned about the passwords on this Device. It sends five characters
    /// of a hash, and the service sees the address of this Device.
    SetLeakCheck {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        is_on: bool,
    },
    /// Ticks off a password that a former Member could see, or takes that back. Only this Device
    /// remembers it. When somebody else leaves later, the password is on their list again.
    NotePasswordHandled {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
        is_handled: bool,
    },
    TrashItem {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
    },
    RestoreItem {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
    },
    MoveItem {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
        target_vault_id: String,
    },
    /// Copies the Item with its files, checks the copy and moves the original to the Trash. Both Accounts
    /// are unlocked, and both Servers have to answer.
    MoveItemToAccount {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        target_account_id: AccountId,
        target_vault_id: String,
    },
    PermanentlyDeleteItem {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
    },
    CreateShare {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
        draft: CreateShareDraft,
    },
    ListItemShareLinks {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
    },
    /// The open links of this person, over all Vaults.
    ListOwnShareLinks {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    ListShareAccessLogs {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
        link_id: String,
    },
    RevokeShareLink {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
        link_id: String,
    },
    RenameAttachment {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        attachment_id: String,
        name: String,
        /// Where the Item has to be. If it is somewhere else by then, the Server hears nothing.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        vault_id: Option<String>,
    },
    DeleteAttachment {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        attachment_id: String,
        /// As in `RenameAttachment`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        vault_id: Option<String>,
    },
    /// Everything in these Vaults in the clear, for somebody who enters the master password again.
    ExportVaults {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        master_password: crate::SecretString,
        vault_ids: Vec<String>,
    },
    /// The code of this moment. A list says only that an Item has one, so nobody but Core needs the key.
    ItemTotp {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
    },
    /// The key itself, for the form in which a person looks at it or replaces it.
    ItemTotpKey {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
    },
    /// The opened file comes with the answer.
    DownloadAttachment {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        attachment_id: String,
    },
    /// The file comes with the request.
    UploadAttachment {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
        #[cfg_attr(feature = "generators", schemars(length(min = 1, max = 255)))]
        name: String,
        #[cfg_attr(feature = "generators", schemars(length(min = 1, max = 255)))]
        content_type: String,
        #[serde(with = "decimal_u64")]
        #[cfg_attr(
            feature = "generators",
            schemars(schema_with = "decimal_u64::json_schema")
        )]
        file_size: u64,
        /// As in `RenameAttachment`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        vault_id: Option<String>,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum VaultTextPatch {
    #[default]
    Unchanged,
    Clear,
    Set {
        value: String,
    },
}

impl VaultTextPatch {
    fn is_unchanged(&self) -> bool {
        *self == Self::Unchanged
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum AccountKeyKind {
    SecretKey,
    RecoveryKey,
}

/// The two keys are the ones that `PrepareAccountKey` created.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum CredentialChange {
    MasterPassword {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        new_master_password: crate::SecretString,
    },
    Email {
        new_email: String,
        /// From the mail to the new address, if the Server asked for one.
        #[serde(default)]
        code: Option<String>,
    },
    SecretKey,
    RecoveryKey,
}

impl fmt::Debug for RuntimeRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ExportVaults {
                account_id,
                vault_ids,
                ..
            } => formatter
                .debug_struct("ExportVaults")
                .field("account_id", account_id)
                .field("vault_ids", vault_ids)
                .finish_non_exhaustive(),
            Self::ItemTotp {
                account_id,
                item_id,
            }
            | Self::ItemTotpKey {
                account_id,
                item_id,
            } => formatter
                .debug_struct("ItemTotp")
                .field("account_id", account_id)
                .field("item_id", item_id)
                .finish(),
            Self::GiveAccess { account_id, .. }
            | Self::DismissWaitingVault { account_id, .. }
            | Self::UnlockAccount { account_id, .. }
            | Self::HideFormerMember { account_id, .. }
            | Self::ReadKeyWords { account_id, .. } => formatter
                .debug_struct("GiveAccess")
                .field("account_id", account_id)
                .finish_non_exhaustive(),
            Self::LeaveTeam { account_id, .. }
            | Self::RemoveTeamMember { account_id, .. }
            | Self::RemoveVaultMember { account_id, .. }
            | Self::ReplaceVaultKey { account_id, .. }
            | Self::ConfirmVaultKey { account_id, .. } => formatter
                .debug_struct("Rotation")
                .field("account_id", account_id)
                .finish_non_exhaustive(),
            Self::ListMyTeamInvitations { account_id }
            | Self::AcceptMyTeamInvitation { account_id, .. }
            | Self::DeclineMyTeamInvitation { account_id, .. } => formatter
                .debug_struct("MyTeamInvitation")
                .field("account_id", account_id)
                .finish_non_exhaustive(),
            Self::CreateTeamInvitation {
                account_id,
                team_id,
                ..
            }
            | Self::CancelTeamInvitation {
                account_id,
                team_id,
                ..
            }
            | Self::ResendTeamInvitation {
                account_id,
                team_id,
                ..
            }
            | Self::SetTeamInvitationVaults {
                account_id,
                team_id,
                ..
            } => formatter
                .debug_struct("TeamInvitation")
                .field("account_id", account_id)
                .field("team_id", team_id)
                .finish_non_exhaustive(),
            Self::ReadTeamPage { account_id } => formatter
                .debug_struct("ReadTeamPage")
                .field("account_id", account_id)
                .finish(),
            Self::MakePassword { recipe } => formatter
                .debug_struct("MakePassword")
                .field("recipe", recipe)
                .finish(),
            #[cfg(feature = "mobile")]
            Self::RatePassword { .. } => formatter.write_str("RatePassword([redacted])"),
            Self::ChangeName { .. } => formatter.write_str("ChangeName([redacted])"),
            Self::CheckEmergencyKit { .. } => formatter.write_str("CheckEmergencyKit([redacted])"),
            Self::WriteEmergencyKit { .. } => formatter.write_str("WriteEmergencyKit([redacted])"),
            Self::ReadEmergencyKit { .. } => formatter.write_str("ReadEmergencyKit([redacted])"),
            Self::ReadCurrentUser { account_id } => formatter
                .debug_struct("ReadCurrentUser")
                .field("account_id", account_id)
                .finish(),
            Self::ReadDeviceSessions { account_id }
            | Self::RenameDeviceSession { account_id, .. }
            | Self::RevokeDeviceSession { account_id, .. } => formatter
                .debug_struct("DeviceSession")
                .field("account_id", account_id)
                .finish_non_exhaustive(),
            Self::ReadTeamAdmin { account_id }
            | Self::ReadTeamMemberAccess { account_id, .. }
            | Self::ReadAuditLog { account_id, .. }
            | Self::UpdateTeam { account_id, .. }
            | Self::UpdateVaultMemberRole { account_id, .. }
            | Self::UpdateTeamMemberRole { account_id, .. }
            | Self::SendTestMail { account_id }
            | Self::ReadServerAddress { account_id }
            | Self::SetShareLinksOpen { account_id, .. }
            | Self::SetTeamImage { account_id, .. }
            | Self::RemoveTeamImage { account_id, .. }
            | Self::SetVaultImage { account_id, .. }
            | Self::RemoveVaultImage { account_id, .. }
            | Self::ConvertVaultType { account_id, .. } => formatter
                .debug_struct("TeamAdmin")
                .field("account_id", account_id)
                .finish_non_exhaustive(),
            Self::EnableTravelMode { account_id, .. } => formatter
                .debug_struct("EnableTravelMode")
                .field("account_id", account_id)
                .finish_non_exhaustive(),
            Self::DisableTravelMode { account_id, .. } => formatter
                .debug_struct("DisableTravelMode")
                .field("account_id", account_id)
                .field("master_password", &"[redacted]")
                .finish(),
            Self::InspectLocalData => formatter.write_str("InspectLocalData"),
            Self::ResetLocalData => formatter.write_str("ResetLocalData"),
            Self::AcknowledgeLostChanges { account_id } => formatter
                .debug_struct("AcknowledgeLostChanges")
                .field("account_id", account_id)
                .finish(),
            Self::SaveUnsavedChange {
                account_id,
                operation_id,
                vault_id,
            } => formatter
                .debug_struct("SaveUnsavedChange")
                .field("account_id", account_id)
                .field("operation_id", operation_id)
                .field("vault_id", vault_id)
                .finish(),
            Self::ChooseVersion {
                account_id,
                operation_id,
                keep,
                ..
            } => formatter
                .debug_struct("ChooseVersion")
                .field("account_id", account_id)
                .field("operation_id", operation_id)
                .field("keep", keep)
                .finish_non_exhaustive(),
            Self::DismissUnsavedChange {
                account_id,
                operation_id,
            } => formatter
                .debug_struct("DismissUnsavedChange")
                .field("account_id", account_id)
                .field("operation_id", operation_id)
                .finish(),
            Self::SaveNewerItems {
                account_id,
                vault_id,
            } => formatter
                .debug_struct("SaveNewerItems")
                .field("account_id", account_id)
                .field("vault_id", vault_id)
                .finish(),
            Self::FindServer { .. } => formatter.write_str("FindServer([redacted])"),
            Self::ReadSecretKeyHint { .. } => formatter.write_str("ReadSecretKeyHint([redacted])"),
            Self::SignIn { email, .. } => formatter
                .debug_struct("SignIn")
                .field("email", email)
                .field("credentials", &"[redacted]")
                .finish(),
            Self::PrepareSignup => formatter.write_str("PrepareSignup"),
            Self::CompleteSignup { .. } => formatter.write_str("CompleteSignup([redacted])"),
            Self::SendRecoveryCode { .. } => formatter.write_str("SendRecoveryCode([redacted])"),
            Self::VerifyRecovery { .. } => formatter.write_str("VerifyRecovery([redacted])"),
            Self::PrepareRecovery { .. } => formatter.write_str("PrepareRecovery([redacted])"),
            Self::RecoverAccount { .. } => formatter.write_str("RecoverAccount([redacted])"),
            Self::DiscardAccountSetup => formatter.write_str("DiscardAccountSetup"),
            Self::PrepareAccountKey { account_id, .. } => formatter
                .debug_struct("PrepareAccountKey")
                .field("account_id", account_id)
                .finish_non_exhaustive(),
            Self::PrepareEmailChange { account_id, .. } => formatter
                .debug_struct("PrepareEmailChange")
                .field("account_id", account_id)
                .finish_non_exhaustive(),
            Self::ChangeCredentials { account_id, .. } => formatter
                .debug_struct("ChangeCredentials")
                .field("account_id", account_id)
                .finish_non_exhaustive(),
            Self::BiometricAvailability { .. } => {
                formatter.write_str("BiometricAvailability([redacted scope])")
            }
            Self::SetBiometricEnabled { .. } => {
                formatter.write_str("SetBiometricEnabled([redacted scope])")
            }
            Self::BiometricUnlock { .. } | Self::BiometricUnlockAccounts { .. } => {
                formatter.write_str("BiometricUnlock([redacted scope])")
            }
            Self::FollowDesktopApp { .. } => {
                formatter.write_str("FollowDesktopApp([redacted scope])")
            }
            Self::RequestUnlockKey { .. } => {
                formatter.write_str("RequestUnlockKey([redacted scope])")
            }
            Self::UnlockWithKey { .. } => formatter.write_str("UnlockWithKey([redacted scope])"),
            Self::RequestAccounts { .. } => formatter.write_str("RequestAccounts([redacted])"),
            Self::TakeAccounts { .. } => formatter.write_str("TakeAccounts([redacted])"),
            Self::SetMasterPasswordReentryPeriod { period_ms } => formatter
                .debug_struct("SetMasterPasswordReentryPeriod")
                .field("period_ms", period_ms)
                .finish(),
            Self::LocalSecuritySettings { .. } => {
                formatter.write_str("LocalSecuritySettings([redacted])")
            }
            Self::SetInactivityTimeout { .. } => {
                formatter.write_str("SetInactivityTimeout([redacted])")
            }
            Self::RecordActivity { .. } => formatter.write_str("RecordActivity([redacted])"),
            Self::RecheckDevice => formatter.write_str("RecheckDevice"),
            Self::NetworkReturned => formatter.write_str("NetworkReturned"),
            Self::SetLanguage { language } => formatter
                .debug_struct("SetLanguage")
                .field("language", language)
                .finish(),
            Self::DeviceSetup { .. } => formatter.write_str("DeviceSetup([redacted])"),
            Self::QuickUnlockAccounts { .. } => {
                formatter.write_str("QuickUnlockAccounts([redacted])")
            }
            Self::QuickUnlock { account_id, .. } => formatter
                .debug_struct("QuickUnlock")
                .field("account_id", account_id)
                .field("credentials", &"[redacted]")
                .finish(),
            Self::Lock { account_id } => formatter
                .debug_struct("Lock")
                .field("account_id", account_id)
                .finish(),
            Self::SignOut { account_id } => formatter
                .debug_struct("SignOut")
                .field("account_id", account_id)
                .finish(),
            Self::RemoveAccount { .. } => formatter.write_str("RemoveAccount([redacted scope])"),
            Self::DeleteAccount { .. } => formatter.write_str("DeleteAccount([redacted])"),
            Self::Wipe => formatter.write_str("Wipe"),
            Self::DeleteVault {
                account_id,
                vault_id,
            } => formatter
                .debug_struct("DeleteVault")
                .field("account_id", account_id)
                .field("vault_id", vault_id)
                .finish(),
            Self::UpdateVault {
                account_id,
                vault_id,
                ..
            } => formatter
                .debug_struct("UpdateVault")
                .field("account_id", account_id)
                .field("vault_id", vault_id)
                .finish_non_exhaustive(),
            Self::CreateVault {
                account_id,
                name,
                vault_type,
                icon,
                ..
            } => formatter
                .debug_struct("CreateVault")
                .field("account_id", account_id)
                .field("name", name)
                .field("vault_type", vault_type)
                .field("icon", icon)
                .finish_non_exhaustive(),
            Self::CreateItem {
                account_id,
                vault_id,
                draft,
            } => formatter
                .debug_struct("CreateItem")
                .field("account_id", account_id)
                .field("vault_id", vault_id)
                .field("draft", draft)
                .finish(),
            Self::ImportItems {
                account_id,
                vault_id,
                items,
            } => formatter
                .debug_struct("ImportItems")
                .field("account_id", account_id)
                .field("vault_id", vault_id)
                .field("item_count", &items.len())
                .field("plaintext", &"[redacted]")
                .finish(),
            Self::UpdateItem {
                account_id,
                item_id,
                draft,
                ..
            } => formatter
                .debug_struct("UpdateItem")
                .field("account_id", account_id)
                .field("item_id", item_id)
                .field("draft", draft)
                .finish(),
            Self::DuplicateItem {
                account_id,
                source_item_id,
                ..
            } => formatter
                .debug_struct("DuplicateItem")
                .field("account_id", account_id)
                .field("source_item_id", source_item_id)
                .field("plaintext", &"[redacted]")
                .finish(),
            Self::SetItemFavorite {
                account_id,
                item_id,
                favorite,
            } => formatter
                .debug_struct("SetItemFavorite")
                .field("account_id", account_id)
                .field("item_id", item_id)
                .field("favorite", favorite)
                .finish(),
            Self::FindLogins { .. }
            | Self::FillIn { .. }
            | Self::FillInNext { .. }
            | Self::FindServerLogins { .. }
            | Self::UseServerLogin { .. }
            | Self::SetServerSignIn { .. }
            | Self::ReadServerSignIns { .. }
            | Self::SetLoginAddress { .. }
            | Self::FindWhatToSave { .. }
            | Self::SetLoginPassword { .. }
            | Self::SetLoginCode { .. } => formatter.write_str("LoginOfPage([redacted])"),
            #[cfg(feature = "mobile")]
            Self::FindLoginsForApp { .. }
            | Self::FillInApp { .. }
            | Self::FindWhatToSaveForApp { .. }
            | Self::RememberLoginApp { .. }
            | Self::ForgetLoginApp { .. } => formatter.write_str("LoginOfApp([redacted])"),
            #[cfg(feature = "mobile")]
            Self::FindPhonePasskeys { .. }
            | Self::FindPhonePasskeyPlaces { .. }
            | Self::UsePhonePasskey { .. }
            | Self::CreatePhonePasskey { .. } => formatter.write_str("Passkeys([redacted])"),
            Self::FindPasskeys { .. }
            | Self::FindPasskeyPlaces { .. }
            | Self::UsePasskey { .. }
            | Self::CreatePasskey { .. } => formatter.write_str("Passkeys([redacted])"),
            Self::NoteItemUsed { .. } => formatter.write_str("NoteItemUsed([redacted])"),
            Self::NoteVaultOpened { .. } => formatter.write_str("NoteVaultOpened([redacted])"),
            Self::NoteMadePassword { .. } => formatter.write_str("NoteMadePassword([redacted])"),
            Self::ReadMadePasswords { .. } => formatter.write_str("ReadMadePasswords([redacted])"),
            Self::NoteShownForm { .. } => formatter.write_str("NoteShownForm([redacted])"),
            Self::FindShownForms { .. } => formatter.write_str("FindShownForms([redacted])"),
            #[cfg(feature = "mobile")]
            Self::ReadLoginSuggestions { .. } => {
                formatter.write_str("ReadLoginSuggestions([redacted])")
            }
            Self::SetQuietWebsite { .. } => formatter.write_str("SetQuietWebsite([redacted])"),
            Self::ReadQuietWebsites { .. } => formatter.write_str("ReadQuietWebsites([redacted])"),
            Self::SetLeakCheck { is_on, .. } => formatter
                .debug_struct("SetLeakCheck")
                .field("is_on", is_on)
                .finish_non_exhaustive(),
            Self::NotePasswordHandled { .. } => {
                formatter.write_str("NotePasswordHandled([redacted])")
            }
            Self::SearchItems { .. } => formatter.write_str("SearchItems([redacted])"),
            Self::ReadItemValue { .. } => formatter.write_str("ReadItemValue([redacted])"),
            Self::SuggestVaultIcon { .. } => formatter.write_str("SuggestVaultIcon([redacted])"),
            Self::CheckItemDraft { .. } => formatter.write_str("CheckItemDraft([redacted])"),
            Self::KeepDraft { .. } => formatter.write_str("KeepDraft([redacted])"),
            Self::ReadDraft { .. } => formatter.write_str("ReadDraft"),
            Self::DropDraft { .. } => formatter.write_str("DropDraft"),
            Self::CountVaultItems { vault_id, .. } => formatter
                .debug_struct("CountVaultItems")
                .field("vault_id", vault_id)
                .finish(),
            Self::CountTwins { .. } => formatter.write_str("CountTwins([redacted])"),
            Self::CountPasswordsSeen { .. } => {
                formatter.write_str("CountPasswordsSeen([redacted])")
            }
            Self::SuggestItemValues { .. } => formatter.write_str("SuggestItemValues([redacted])"),
            Self::ReadTotpLink { .. } => formatter.write_str("ReadTotpLink([redacted])"),
            Self::TrashItem {
                account_id,
                item_id,
            } => formatter
                .debug_struct("TrashItem")
                .field("account_id", account_id)
                .field("item_id", item_id)
                .finish(),
            Self::RestoreItem {
                account_id,
                item_id,
            } => formatter
                .debug_struct("RestoreItem")
                .field("account_id", account_id)
                .field("item_id", item_id)
                .finish(),
            Self::MoveItem {
                account_id,
                item_id,
                target_vault_id,
            } => formatter
                .debug_struct("MoveItem")
                .field("account_id", account_id)
                .field("item_id", item_id)
                .field("target_vault_id", target_vault_id)
                .finish(),
            Self::MoveItemToAccount {
                account_id,
                item_id,
                target_account_id,
                target_vault_id,
            } => formatter
                .debug_struct("MoveItemToAccount")
                .field("account_id", account_id)
                .field("item_id", item_id)
                .field("target_account_id", target_account_id)
                .field("target_vault_id", target_vault_id)
                .finish(),
            Self::PermanentlyDeleteItem {
                account_id,
                item_id,
            } => formatter
                .debug_struct("PermanentlyDeleteItem")
                .field("account_id", account_id)
                .field("item_id", item_id)
                .finish(),
            Self::CreateShare {
                account_id,
                item_id,
                draft,
            } => formatter
                .debug_struct("CreateShare")
                .field("account_id", account_id)
                .field("item_id", item_id)
                .field("draft", draft)
                .finish(),
            Self::ListItemShareLinks {
                account_id,
                item_id,
            } => formatter
                .debug_struct("ListItemShareLinks")
                .field("account_id", account_id)
                .field("item_id", item_id)
                .finish(),
            Self::ListOwnShareLinks { account_id } => formatter
                .debug_struct("ListOwnShareLinks")
                .field("account_id", account_id)
                .finish(),
            Self::ListShareAccessLogs {
                account_id,
                item_id,
                link_id,
            } => formatter
                .debug_struct("ListShareAccessLogs")
                .field("account_id", account_id)
                .field("item_id", item_id)
                .field("link_id", link_id)
                .finish(),
            Self::RevokeShareLink {
                account_id,
                item_id,
                link_id,
            } => formatter
                .debug_struct("RevokeShareLink")
                .field("account_id", account_id)
                .field("item_id", item_id)
                .field("link_id", link_id)
                .finish(),
            Self::RenameAttachment {
                account_id,
                attachment_id,
                ..
            } => formatter
                .debug_struct("RenameAttachment")
                .field("account_id", account_id)
                .field("attachment_id", attachment_id)
                .field("plaintext", &"[redacted]")
                .finish(),
            Self::DeleteAttachment {
                account_id,
                attachment_id,
                ..
            } => formatter
                .debug_struct("DeleteAttachment")
                .field("account_id", account_id)
                .field("attachment_id", attachment_id)
                .finish(),
            Self::DownloadAttachment {
                account_id,
                attachment_id,
                ..
            } => formatter
                .debug_struct("DownloadAttachment")
                .field("account_id", account_id)
                .field("attachment_id", attachment_id)
                .field("sink_capability", &"[redacted]")
                .finish(),
            Self::UploadAttachment {
                account_id,
                item_id,
                file_size,
                ..
            } => formatter
                .debug_struct("UploadAttachment")
                .field("account_id", account_id)
                .field("item_id", item_id)
                .field("file_size", file_size)
                .field("plaintext_and_source_capability", &"[redacted]")
                .finish(),
        }
    }
}

impl RuntimeRequest {
    pub fn account_id(&self) -> Option<&AccountId> {
        match self {
            Self::GiveAccess { account_id, .. }
            | Self::DismissWaitingVault { account_id, .. }
            | Self::UnlockAccount { account_id, .. }
            | Self::HideFormerMember { account_id, .. }
            | Self::ReadKeyWords { account_id, .. } => Some(account_id),
            Self::LeaveTeam { account_id, .. }
            | Self::RemoveTeamMember { account_id, .. }
            | Self::RemoveVaultMember { account_id, .. }
            | Self::ReplaceVaultKey { account_id, .. }
            | Self::ConfirmVaultKey { account_id, .. } => Some(account_id),
            Self::ListMyTeamInvitations { account_id }
            | Self::AcceptMyTeamInvitation { account_id, .. }
            | Self::DeclineMyTeamInvitation { account_id, .. } => Some(account_id),
            Self::CreateTeamInvitation { account_id, .. }
            | Self::SetTeamInvitationVaults { account_id, .. } => Some(account_id),
            Self::CancelTeamInvitation { account_id, .. }
            | Self::ResendTeamInvitation { account_id, .. } => Some(account_id),
            Self::ReadTeamPage { account_id } => Some(account_id),
            Self::ReadCurrentUser { account_id }
            | Self::ChangeName { account_id, .. }
            | Self::CheckEmergencyKit { account_id, .. } => Some(account_id),
            Self::ReadDeviceSessions { account_id }
            | Self::RenameDeviceSession { account_id, .. }
            | Self::RevokeDeviceSession { account_id, .. } => Some(account_id),
            Self::ReadTeamAdmin { account_id }
            | Self::ReadTeamMemberAccess { account_id, .. }
            | Self::ReadAuditLog { account_id, .. }
            | Self::UpdateTeam { account_id, .. }
            | Self::UpdateVaultMemberRole { account_id, .. }
            | Self::UpdateTeamMemberRole { account_id, .. }
            | Self::SendTestMail { account_id }
            | Self::ReadServerAddress { account_id }
            | Self::SetShareLinksOpen { account_id, .. }
            | Self::SetTeamImage { account_id, .. }
            | Self::RemoveTeamImage { account_id, .. }
            | Self::SetVaultImage { account_id, .. }
            | Self::RemoveVaultImage { account_id, .. }
            | Self::ConvertVaultType { account_id, .. } => Some(account_id),
            Self::DisableTravelMode { account_id, .. }
            | Self::EnableTravelMode { account_id, .. }
            | Self::LocalSecuritySettings { account_id }
            | Self::SetInactivityTimeout { account_id, .. }
            | Self::RecordActivity { account_id, .. } => Some(account_id),
            Self::AcknowledgeLostChanges { account_id }
            | Self::DismissUnsavedChange { account_id, .. }
            | Self::SaveNewerItems { account_id, .. }
            | Self::ChooseVersion { account_id, .. }
            | Self::SaveUnsavedChange { account_id, .. }
            | Self::PrepareAccountKey { account_id, .. }
            | Self::PrepareEmailChange { account_id, .. }
            | Self::ChangeCredentials { account_id, .. } => Some(account_id),
            #[cfg(feature = "mobile")]
            Self::RatePassword { .. }
            | Self::FindLoginsForApp { .. }
            | Self::FindWhatToSaveForApp { .. }
            | Self::FindPhonePasskeys { .. }
            | Self::FindPhonePasskeyPlaces { .. } => None,
            #[cfg(feature = "mobile")]
            Self::ReadLoginSuggestions { account_id }
            | Self::FillInApp { account_id, .. }
            | Self::RememberLoginApp { account_id, .. }
            | Self::ForgetLoginApp { account_id, .. }
            | Self::UsePhonePasskey { account_id, .. }
            | Self::CreatePhonePasskey { account_id, .. } => Some(account_id),
            Self::SignIn { .. }
            | Self::FindServer { .. }
            | Self::ReadSecretKeyHint { .. }
            | Self::PrepareSignup
            | Self::MakePassword { .. }
            | Self::SuggestVaultIcon { .. }
            | Self::WriteEmergencyKit { .. }
            | Self::ReadEmergencyKit { .. }
            | Self::CompleteSignup { .. }
            | Self::SendRecoveryCode { .. }
            | Self::VerifyRecovery { .. }
            | Self::PrepareRecovery { .. }
            | Self::RecoverAccount { .. }
            | Self::DiscardAccountSetup
            | Self::InspectLocalData
            | Self::ResetLocalData
            | Self::RecheckDevice
            | Self::NetworkReturned
            | Self::SetLanguage { .. }
            | Self::FindLogins { .. }
            | Self::FindShownForms { .. }
            | Self::FindServerLogins { .. }
            | Self::ReadTotpLink { .. }
            | Self::FindWhatToSave { .. }
            | Self::FillInNext { .. }
            | Self::FindPasskeys { .. }
            | Self::FindPasskeyPlaces { .. }
            | Self::QuickUnlockAccounts { .. }
            | Self::BiometricAvailability { .. }
            | Self::BiometricUnlockAccounts { .. }
            | Self::FollowDesktopApp { .. }
            | Self::UnlockWithKey { .. }
            | Self::RequestAccounts { .. }
            | Self::TakeAccounts { .. }
            | Self::SetMasterPasswordReentryPeriod { .. } => None,
            Self::SetBiometricEnabled { account_id, .. }
            | Self::BiometricUnlock { account_id, .. }
            | Self::RequestUnlockKey { account_id, .. } => Some(account_id),
            Self::QuickUnlock { account_id, .. } | Self::DeviceSetup { account_id } => {
                Some(account_id)
            }
            Self::Lock { account_id } | Self::SignOut { account_id } => Some(account_id),
            Self::RemoveAccount { account_id } => Some(account_id),
            Self::DeleteAccount { account_id, .. } => Some(account_id),
            Self::Wipe => None,
            Self::CreateVault { account_id, .. }
            | Self::UpdateVault { account_id, .. }
            | Self::DeleteVault { account_id, .. }
            | Self::CreateItem { account_id, .. }
            | Self::ImportItems { account_id, .. }
            | Self::UpdateItem { account_id, .. }
            | Self::CheckItemDraft { account_id, .. }
            | Self::CountVaultItems { account_id, .. }
            | Self::KeepDraft { account_id, .. }
            | Self::ReadDraft { account_id }
            | Self::DropDraft { account_id }
            | Self::FillIn { account_id, .. }
            | Self::UseServerLogin { account_id, .. }
            | Self::SetServerSignIn { account_id, .. }
            | Self::ReadServerSignIns { account_id }
            | Self::SetLoginAddress { account_id, .. }
            | Self::SetLoginPassword { account_id, .. }
            | Self::SetLoginCode { account_id, .. }
            | Self::UsePasskey { account_id, .. }
            | Self::CreatePasskey { account_id, .. }
            | Self::DuplicateItem { account_id, .. }
            | Self::SetItemFavorite { account_id, .. }
            | Self::NoteItemUsed { account_id, .. }
            | Self::NoteVaultOpened { account_id, .. }
            | Self::NoteMadePassword { account_id, .. }
            | Self::ReadMadePasswords { account_id }
            | Self::SetQuietWebsite { account_id, .. }
            | Self::NoteShownForm { account_id, .. }
            | Self::ReadQuietWebsites { account_id }
            | Self::NotePasswordHandled { account_id, .. }
            | Self::SetLeakCheck { account_id, .. }
            | Self::SearchItems { account_id, .. }
            | Self::ReadItemValue { account_id, .. }
            | Self::SuggestItemValues { account_id, .. }
            | Self::CountTwins { account_id, .. }
            | Self::CountPasswordsSeen { account_id, .. }
            | Self::TrashItem { account_id, .. }
            | Self::RestoreItem { account_id, .. }
            | Self::MoveItem { account_id, .. }
            | Self::MoveItemToAccount { account_id, .. }
            | Self::PermanentlyDeleteItem { account_id, .. }
            | Self::ExportVaults { account_id, .. }
            | Self::ItemTotp { account_id, .. }
            | Self::ItemTotpKey { account_id, .. }
            | Self::CreateShare { account_id, .. }
            | Self::ListItemShareLinks { account_id, .. }
            | Self::ListOwnShareLinks { account_id }
            | Self::ListShareAccessLogs { account_id, .. }
            | Self::RevokeShareLink { account_id, .. }
            | Self::RenameAttachment { account_id, .. }
            | Self::DeleteAttachment { account_id, .. }
            | Self::DownloadAttachment { account_id, .. }
            | Self::UploadAttachment { account_id, .. } => Some(account_id),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum CreateVaultType {
    Personal,
    Shared,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct CreateShareDraft {
    pub access_mode: ShareAccessMode,
    pub expires_in: ShareExpiration,
    #[serde(default)]
    pub is_one_time_use: bool,
    /// Whom an email-restricted link is for. Everybody else gets a link of their own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed_email: Option<String>,
    /// Everybody with the link then sees the name of the Account before opening it.
    #[serde(default)]
    pub show_sender_name: bool,
    /// Whoever opens the link can then make one-time codes for good. An Authenticator has nothing
    /// else to share.
    #[serde(default)]
    pub include_one_time_secret: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareLinkSummary {
    pub id: String,
    pub status: ShareLinkStatus,
    pub access_mode: ShareAccessMode,
    pub is_one_time_use: bool,
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_i32_schema"))]
    pub access_count: i32,
    #[cfg_attr(
        feature = "generators",
        schemars(schema_with = "optional_plain_i32_schema")
    )]
    pub max_access_count: Option<i32>,
    /// Whom an email-restricted link is for. Once this person has opened it, `access_count` is above 0.
    pub allowed_email: Option<String>,
    pub expires_at: String,
    pub created_at: String,
    pub last_accessed_at: Option<String>,
}
/// An open link that this person made, with what only this Device can say about its Item.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnShareLink {
    pub item_id: String,
    /// Absent while the Item is not here yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<SharedItemName>,
    pub link: ShareLinkSummary,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SharedItemName {
    pub title: String,
    pub vault_id: String,
    pub vault_name: String,
}

impl Drop for SharedItemName {
    fn drop(&mut self) {
        self.title.zeroize();
    }
}

impl fmt::Debug for OwnShareLink {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("OwnShareLink")
            .field("link", &self.link.id)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShareAccessLog {
    pub id: String,
    pub accessed_by_email: Option<String>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub success: bool,
    pub failure_reason: Option<String>,
    /// Refusals for the same reason within an hour are one entry. This says how many they were.
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_i32_schema"))]
    pub tries: i32,
    pub accessed_at: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ShareLinkStatus {
    Active,
    Expired,
    Exhausted,
    Revoked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ShareAccessMode {
    Anyone,
    EmailRestricted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
pub enum ShareExpiration {
    #[serde(rename = "1hour")]
    OneHour,
    #[serde(rename = "1day")]
    OneDay,
    #[serde(rename = "7days")]
    SevenDays,
    #[serde(rename = "14days")]
    FourteenDays,
    #[serde(rename = "30days")]
    ThirtyDays,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize, Zeroize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LoginItemData {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub urls: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub password_history: Vec<PasswordHistoryEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub passkeys: Vec<Passkey>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_fields: Vec<CustomField>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totp_secret: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totp_issuer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totp_account_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[zeroize(skip)]
    pub totp_algorithm: Option<TotpAlgorithm>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[zeroize(skip)]
    pub totp_digits: Option<TotpDigits>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "generators",
        schemars(schema_with = "optional_plain_u32_schema")
    )]
    pub totp_period: Option<u32>,
}

impl fmt::Debug for LoginItemData {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LoginItemData")
            .field("plaintext", &"[redacted]")
            .field("custom_field_count", &self.custom_fields.len())
            .field("tag_count", &self.tags.len())
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(tag = "category", content = "data", deny_unknown_fields)]
pub enum ItemDraft {
    #[serde(rename = "login")]
    Login(LoginItemData),
    #[serde(rename = "secure-note")]
    SecureNote(SecureNoteItemData),
    #[serde(rename = "credit-card")]
    CreditCard(CreditCardItemData),
    #[serde(rename = "identity")]
    Identity(IdentityItemData),
    #[serde(rename = "authenticator")]
    Authenticator(AuthenticatorItemData),
}

/// The ordinary Item surface. Credential metadata is visible, but signing material is not.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(tag = "category", content = "data", deny_unknown_fields)]
pub enum PublicItemDraft {
    #[serde(rename = "login")]
    Login(PublicLoginItemData),
    #[serde(rename = "secure-note")]
    SecureNote(SecureNoteItemData),
    #[serde(rename = "credit-card")]
    CreditCard(CreditCardItemData),
    #[serde(rename = "identity")]
    Identity(IdentityItemData),
    #[serde(rename = "authenticator")]
    Authenticator(AuthenticatorItemData),
}

/// A normal Create or Update cannot submit a credential or the Password history, even if the caller
/// forges JSON. Core keeps both with the Item.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(tag = "category", content = "data", deny_unknown_fields)]
pub enum EditableItemDraft {
    #[serde(rename = "login")]
    Login(EditableLoginItemData),
    #[serde(rename = "secure-note")]
    SecureNote(SecureNoteItemData),
    #[serde(rename = "credit-card")]
    CreditCard(CreditCardItemData),
    #[serde(rename = "identity")]
    Identity(IdentityItemData),
    #[serde(rename = "authenticator")]
    Authenticator(AuthenticatorItemData),
}

impl EditableItemDraft {
    pub fn into_private(self) -> ItemDraft {
        match self {
            Self::Login(value) => ItemDraft::Login(value.into_private()),
            Self::SecureNote(value) => ItemDraft::SecureNote(value),
            Self::CreditCard(value) => ItemDraft::CreditCard(value),
            Self::Identity(value) => ItemDraft::Identity(value),
            Self::Authenticator(value) => ItemDraft::Authenticator(value),
        }
    }
}

fn deserialize_editable_item_draft<'de, D>(deserializer: D) -> Result<ItemDraft, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(EditableItemDraft::deserialize(deserializer)?.into_private())
}

impl From<&ItemDraft> for PublicItemDraft {
    fn from(value: &ItemDraft) -> Self {
        match value {
            ItemDraft::Login(value) => Self::Login(PublicLoginItemData::from(value)),
            ItemDraft::SecureNote(value) => Self::SecureNote(value.clone()),
            ItemDraft::CreditCard(value) => Self::CreditCard(value.clone()),
            ItemDraft::Identity(value) => Self::Identity(value.clone()),
            ItemDraft::Authenticator(value) => Self::Authenticator(value.clone()),
        }
    }
}

impl PublicItemDraft {
    /// Takes the key of the codes out, and says whether there was one.
    pub(crate) fn hide_totp_key(&mut self) -> bool {
        let key = match self {
            Self::Login(value) => value.editable.totp_secret.take(),
            Self::Identity(value) => value.totp_secret.take(),
            Self::Authenticator(value) => Some(std::mem::take(&mut value.totp_secret)),
            Self::SecureNote(_) | Self::CreditCard(_) => None,
        };
        key.map(zeroize::Zeroizing::new)
            .is_some_and(|key| !key.is_empty())
    }

    pub fn title(&self) -> &str {
        match self {
            Self::Login(value) => &value.editable.title,
            Self::SecureNote(value) => &value.title,
            Self::CreditCard(value) => &value.title,
            Self::Identity(value) => &value.title,
            Self::Authenticator(value) => &value.title,
        }
    }

    pub fn password(&self) -> Option<&str> {
        match self {
            Self::Login(value) => value.editable.password.as_deref(),
            _ => None,
        }
    }
}

impl fmt::Debug for PublicItemDraft {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let category = match self {
            Self::Login(_) => "login",
            Self::SecureNote(_) => "secure-note",
            Self::CreditCard(_) => "credit-card",
            Self::Identity(_) => "identity",
            Self::Authenticator(_) => "authenticator",
        };
        formatter
            .debug_struct("PublicItemDraft")
            .field("category", &category)
            .field("plaintext", &"[redacted]")
            .finish()
    }
}

/// Ordinary callers can edit the Login fields shown in the UI, never its credentials or its earlier
/// passwords.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EditableLoginItemData {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub urls: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_fields: Vec<CustomField>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totp_secret: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totp_issuer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totp_account_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[zeroize(skip)]
    pub totp_algorithm: Option<TotpAlgorithm>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[zeroize(skip)]
    pub totp_digits: Option<TotpDigits>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "generators",
        schemars(schema_with = "optional_plain_u32_schema")
    )]
    pub totp_period: Option<u32>,
}

impl From<&LoginItemData> for EditableLoginItemData {
    fn from(value: &LoginItemData) -> Self {
        Self {
            title: value.title.clone(),
            url: value.url.clone(),
            urls: value.urls.clone(),
            username: value.username.clone(),
            password: value.password.clone(),
            notes: value.notes.clone(),
            note: value.note.clone(),
            custom_fields: value.custom_fields.clone(),
            tags: value.tags.clone(),
            totp_secret: value.totp_secret.clone(),
            totp_issuer: value.totp_issuer.clone(),
            totp_account_name: value.totp_account_name.clone(),
            totp_algorithm: value.totp_algorithm,
            totp_digits: value.totp_digits,
            totp_period: value.totp_period,
        }
    }
}

impl EditableLoginItemData {
    pub fn into_private(self) -> LoginItemData {
        LoginItemData {
            title: self.title,
            url: self.url,
            urls: self.urls,
            username: self.username,
            password: self.password,
            password_history: Vec::new(),
            passkeys: Vec::new(),
            notes: self.notes,
            note: self.note,
            custom_fields: self.custom_fields,
            tags: self.tags,
            totp_secret: self.totp_secret,
            totp_issuer: self.totp_issuer,
            totp_account_name: self.totp_account_name,
            totp_algorithm: self.totp_algorithm,
            totp_digits: self.totp_digits,
            totp_period: self.totp_period,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PublicLoginItemData {
    #[serde(flatten)]
    pub editable: EditableLoginItemData,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub password_history: Vec<PasswordHistoryEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub passkeys: Vec<PublicPasskey>,
}

impl From<&LoginItemData> for PublicLoginItemData {
    fn from(value: &LoginItemData) -> Self {
        Self {
            editable: EditableLoginItemData::from(value),
            password_history: value.password_history.clone(),
            passkeys: value.passkeys.iter().map(PublicPasskey::from).collect(),
        }
    }
}

impl std::ops::Deref for PublicLoginItemData {
    type Target = EditableLoginItemData;

    fn deref(&self) -> &Self::Target {
        &self.editable
    }
}

/// One plaintext Import draft. The host supplies only category data and Favorite; Rust owns the
/// final Item identity, ciphertext, and immutable batch request.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportItemDraft {
    pub draft: ItemDraft,
    #[serde(default)]
    pub favorite: bool,
}

impl fmt::Debug for ImportItemDraft {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ImportItemDraft")
            .field("category", &self.draft.category())
            .field("favorite", &self.favorite)
            .field("plaintext", &"[redacted]")
            .finish()
    }
}

impl fmt::Debug for ItemDraft {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ItemDraft")
            .field("category", &self.category())
            .field("plaintext", &"[redacted]")
            .finish()
    }
}

/// What makes the one-time codes of an Item.
pub(crate) struct TotpSettings<'a> {
    pub(crate) key: &'a str,
    pub(crate) algorithm: TotpAlgorithm,
    pub(crate) digits: TotpDigits,
    pub(crate) period: u32,
}

impl ItemDraft {
    pub(crate) fn totp(&self) -> Option<TotpSettings<'_>> {
        let (key, algorithm, digits, period) = match self {
            Self::Login(value) => (
                value.totp_secret.as_deref()?,
                value.totp_algorithm,
                value.totp_digits,
                value.totp_period,
            ),
            Self::Identity(value) => (
                value.totp_secret.as_deref()?,
                value.totp_algorithm,
                value.totp_digits,
                value.totp_period,
            ),
            Self::Authenticator(value) => (
                value.totp_secret.as_str(),
                value.totp_algorithm,
                value.totp_digits,
                value.totp_period,
            ),
            Self::SecureNote(_) | Self::CreditCard(_) => return None,
        };
        (!key.is_empty()).then(|| TotpSettings {
            key,
            algorithm: algorithm.unwrap_or(TotpAlgorithm::Sha1),
            digits: digits.unwrap_or(TotpDigits::Six),
            period: period.unwrap_or(30),
        })
    }

    /// The earlier passwords belong to the Item, whatever the form says about them. An edit that does
    /// not name the key of the codes keeps the stored one, because no list shows it. An empty one takes
    /// it away.
    pub(crate) fn keep_what_no_form_decides(&mut self, stored: &Self) {
        if let (Self::Login(login), Self::Login(stored)) = (&mut *self, stored) {
            login.password_history.zeroize();
            login.password_history = stored.password_history.clone();
        }
        let stored = stored.totp().map(|totp| totp.key.to_owned());
        let key = match self {
            Self::Login(value) => &mut value.totp_secret,
            Self::Identity(value) => &mut value.totp_secret,
            // It is nothing without its key.
            Self::Authenticator(value) if value.totp_secret.is_empty() => {
                value.totp_secret = stored.unwrap_or_default();
                return;
            }
            _ => return,
        };
        match key.as_deref() {
            None => *key = stored,
            Some("") => *key = None,
            Some(_) => {}
        }
    }

    pub fn category(&self) -> ItemCategory {
        match self {
            Self::Login(_) => ItemCategory::Login,
            Self::SecureNote(_) => ItemCategory::SecureNote,
            Self::CreditCard(_) => ItemCategory::CreditCard,
            Self::Identity(_) => ItemCategory::Identity,
            Self::Authenticator(_) => ItemCategory::Authenticator,
        }
    }

    pub fn title(&self) -> &str {
        match self {
            Self::Login(value) => &value.title,
            Self::SecureNote(value) => &value.title,
            Self::CreditCard(value) => &value.title,
            Self::Identity(value) => &value.title,
            Self::Authenticator(value) => &value.title,
        }
    }

    pub fn password(&self) -> Option<&str> {
        match self {
            Self::Login(value) => value.password.as_deref(),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ItemCategory {
    Login,
    SecureNote,
    CreditCard,
    Identity,
    Authenticator,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PasswordHistoryEntry {
    pub password: String,
    pub changed_at: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Passkey {
    pub credential_id: String,
    pub rp_id: String,
    pub rp_name: String,
    pub user_handle: String,
    pub user_name: String,
    pub user_display_name: String,
    pub private_key: String,
    pub public_key: String,
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_i32_schema"))]
    pub algorithm: i32,
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
    pub sign_count: u32,
    pub transports: Vec<String>,
    pub created_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_used_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[zeroize(skip)]
    pub status: Option<PasskeyStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[zeroize(skip)]
    pub status_reason: Option<PasskeyStatusReason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_updated_at: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PublicPasskey {
    pub credential_id: String,
    pub rp_id: String,
    pub rp_name: String,
    pub user_handle: String,
    pub user_name: String,
    pub user_display_name: String,
    pub public_key: String,
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_i32_schema"))]
    pub algorithm: i32,
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
    pub sign_count: u32,
    pub transports: Vec<String>,
    pub created_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_used_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[zeroize(skip)]
    pub status: Option<PasskeyStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[zeroize(skip)]
    pub status_reason: Option<PasskeyStatusReason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_updated_at: Option<String>,
}

impl From<&Passkey> for PublicPasskey {
    fn from(value: &Passkey) -> Self {
        Self {
            credential_id: value.credential_id.clone(),
            rp_id: value.rp_id.clone(),
            rp_name: value.rp_name.clone(),
            user_handle: value.user_handle.clone(),
            user_name: value.user_name.clone(),
            user_display_name: value.user_display_name.clone(),
            public_key: value.public_key.clone(),
            algorithm: value.algorithm,
            sign_count: value.sign_count,
            transports: value.transports.clone(),
            created_at: value.created_at.clone(),
            last_used_at: value.last_used_at.clone(),
            status: value.status,
            status_reason: value.status_reason,
            status_updated_at: value.status_updated_at.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum PasskeyStatus {
    Active,
    Suspect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum PasskeyStatusReason {
    Manual,
    UnknownCredential,
    SigningError,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
pub enum TotpAlgorithm {
    #[serde(rename = "SHA1")]
    Sha1,
    #[serde(rename = "SHA256")]
    Sha256,
    #[serde(rename = "SHA512")]
    Sha512,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TotpDigits {
    Six,
    Seven,
    Eight,
}

impl Serialize for TotpDigits {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(match self {
            Self::Six => 6,
            Self::Seven => 7,
            Self::Eight => 8,
        })
    }
}

impl<'de> Deserialize<'de> for TotpDigits {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match u8::deserialize(deserializer)? {
            6 => Ok(Self::Six),
            7 => Ok(Self::Seven),
            8 => Ok(Self::Eight),
            _ => Err(serde::de::Error::custom("TOTP digits must be 6, 7, or 8")),
        }
    }
}

#[cfg(feature = "generators")]
impl schemars::JsonSchema for TotpDigits {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "TotpDigits".into()
    }
    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({ "type": "integer", "enum": [6, 7, 8] })
    }
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize, Zeroize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SecureNoteItemData {
    pub title: String,
    pub note: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_fields: Vec<CustomField>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize, Zeroize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreditCardItemData {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cardholder_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_number: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cvv: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expiry_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub billing_address: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_fields: Vec<CustomField>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totp_secret: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totp_issuer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totp_account_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[zeroize(skip)]
    pub totp_algorithm: Option<TotpAlgorithm>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[zeroize(skip)]
    pub totp_digits: Option<TotpDigits>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "generators",
        schemars(schema_with = "optional_plain_u32_schema")
    )]
    pub totp_period: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Address {
    pub id: String,
    pub street: String,
    pub city: String,
    pub state: String,
    pub zip: String,
    pub country: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhoneNumber {
    pub id: String,
    pub label: String,
    pub number: String,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize, Zeroize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IdentityItemData {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub middle_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub addresses: Vec<Address>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub phone_numbers: Vec<PhoneNumber>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ssn: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passport_number: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drivers_license: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity_card_number: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_of_birth: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_fields: Vec<CustomField>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totp_secret: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totp_issuer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totp_account_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[zeroize(skip)]
    pub totp_algorithm: Option<TotpAlgorithm>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[zeroize(skip)]
    pub totp_digits: Option<TotpDigits>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "generators",
        schemars(schema_with = "optional_plain_u32_schema")
    )]
    pub totp_period: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize, Zeroize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuthenticatorItemData {
    pub title: String,
    pub totp_secret: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totp_issuer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totp_account_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[zeroize(skip)]
    pub totp_algorithm: Option<TotpAlgorithm>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[zeroize(skip)]
    pub totp_digits: Option<TotpDigits>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "generators",
        schemars(schema_with = "optional_plain_u32_schema")
    )]
    pub totp_period: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linked_item_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_fields: Vec<CustomField>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CustomField {
    pub id: String,
    pub label: String,
    pub value: String,
    #[serde(rename = "type")]
    #[zeroize(skip)]
    pub field_type: CustomFieldKind,
}

impl fmt::Debug for CustomField {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CustomField")
            .field("plaintext", &"[redacted]")
            .field("field_type", &self.field_type)
            .finish()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum CustomFieldKind {
    Text,
    Password,
    Email,
    Url,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum RuntimeResponse {
    AccessGiven {
        results: Vec<GivenAccess>,
    },
    FormerMemberHidden {
        user_id: String,
    },
    AccountUnlocked {
        user_id: String,
    },
    WaitingVaultDismissed {
        vault_id: String,
        user_id: String,
    },
    KeyWordsRead {
        words: KeyWords,
    },
    TeamMemberRoleUpdated {
        team_id: String,
        user_id: String,
        role: crate::server_contract::TeamRole,
    },
    TeamLeft {
        team_id: String,
    },
    /// The Member has lost access. The named Vaults, which this Account manages, still need a new
    /// key. The other affected Vaults wait for their own owners and admins.
    MemberRemoved {
        vault_ids_due: Vec<String>,
        #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
        vaults_due_for_others: u32,
        /// One of these Vaults kept its key because somebody is in it who was not in the list when the
        /// person started. They look at the list first and then replace the key.
        members_changed: bool,
    },
    VaultKeyReplaced {
        vault_id: String,
    },
    VaultKeyConfirmed {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        vault_id: String,
    },
    /// Nothing was replaced. The key of this Account does not open some entries, and nobody could
    /// open them after a replacement. Another Member may still be able to.
    VaultKeyLeavesUnreadable {
        vault_id: String,
        #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
        count: u32,
    },
    MyTeamInvitations {
        invitations: Vec<MyTeamInvitation>,
    },
    MyTeamInvitationAccepted {
        team_id: String,
        team_name: String,
    },
    /// The Server confirmed acceptance, but Core has not installed fresh Vault authority.
    MyTeamInvitationAcceptRefreshRequired {
        team_id: String,
        team_name: String,
    },
    MyTeamInvitationDeclined,
    /// A lost reply never proves a mutation's result, even when later reads show absence.
    MyTeamInvitationUncertain {
        action: MyInvitationAction,
        invitation_id: String,
        pending: Option<bool>,
        current_team_id: Option<String>,
    },
    TeamInvitationCreated {
        invitation_id: String,
        /// Everything that the person needs: the whole address of the Server and the token.
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        link: crate::SecretString,
    },
    TeamInvitationVaultsSet {
        invitation_id: String,
    },
    /// The answer was lost. The list of Invitations says whether there is a new one.
    TeamInvitationUncertain,
    TeamInvitationCancelled {
        invitation_id: String,
    },
    TeamInvitationResent {
        invitation_id: String,
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        link: crate::SecretString,
    },
    TeamInvitationAdminUncertain {
        action: InvitationAdminAction,
        invitation_id: String,
        pending: Option<bool>,
    },
    TeamPage {
        page: Box<TeamPageData>,
    },
    CurrentUser {
        user: CurrentUserData,
    },
    NameChanged,
    EmergencyKitChecked {
        is_right: bool,
    },
    PasswordMade {
        made: crate::NewPassword,
    },
    #[cfg(feature = "mobile")]
    #[cfg_attr(feature = "generators", schemars(extend("x-mobile" = true)))]
    PasswordRated {
        strength: crate::NewPasswordStrength,
    },
    ItemTotp {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        code: crate::SecretString,
    },
    ItemTotpKey {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        key: crate::SecretString,
    },
    /// Where the Item is now, and under which ID.
    ItemMovedToAccount {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
    },
    EmergencyKitWritten {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        text: crate::SecretString,
    },
    /// `None` when the text is no Emergency Kit.
    EmergencyKitRead {
        kit: Option<EmergencyKit>,
    },
    DeviceSessions {
        sessions: Vec<DeviceSession>,
    },
    DeviceSessionRenamed {
        session_id: String,
        device_name: String,
    },
    DeviceSessionRevoked {
        session_id: String,
    },
    /// Core never revokes the Session it holds for this Account: `SignOut` is its only path.
    CurrentDeviceSessionRevokeRefused {
        session_id: String,
    },
    TeamAdmin {
        admin: Box<TeamAdminData>,
    },
    TeamMemberAccess {
        access: Box<TeamMemberAccess>,
    },
    AuditLog {
        log: Box<AuditLogData>,
    },
    /// The Server confirmed the change; the host invalidates its Team reads.
    TeamUpdated {
        team_id: String,
    },
    /// It has the secret part, so a page shows it only to somebody who asks for it.
    ServerAddress {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        address: crate::SecretString,
        share_links_open: bool,
    },
    ShareLinksOpenSet,
    /// How the test mail went.
    TestMail {
        outcome: crate::server_contract::TestMailOutcome,
    },
    /// The Server confirmed a new picture or type. The Vault itself changes through Sync.
    VaultChanged {
        vault_id: String,
    },
    VaultMemberRoleUpdated {
        vault_id: String,
        user_id: String,
        role: crate::server_contract::VaultRole,
    },
    TravelMode {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        result: TravelModeCommandResult,
    },
    ActivityRecorded,
    NetworkReturnNoted,
    LanguageSet,
    DeviceRechecked {
        /// An Account was added, replaced, signed out or removed elsewhere. This Runtime no longer
        /// holds its keys, and only a new one can show what is stored now.
        restart_required: bool,
    },
    LocalSecuritySettings {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        #[serde(with = "decimal_i64")]
        #[cfg_attr(
            feature = "generators",
            schemars(schema_with = "decimal_i64::json_schema")
        )]
        inactivity_timeout_ms: i64,
        #[serde(with = "decimal_i64")]
        #[cfg_attr(
            feature = "generators",
            schemars(schema_with = "decimal_i64::json_schema")
        )]
        master_password_reentry_period_ms: i64,
    },
    DeviceSetup {
        disclosure: DeviceSetupDisclosure,
    },
    VaultsExported {
        export: VaultExport,
    },
    AccountsUnlocked {
        accounts: Vec<AccountUnlockResult>,
    },
    BiometricAvailability {
        hardware: BiometricHardware,
        accounts: Vec<BiometricAccountAvailability>,
        #[serde(with = "decimal_i64")]
        #[cfg_attr(
            feature = "generators",
            schemars(schema_with = "decimal_i64::json_schema")
        )]
        master_password_reentry_period_ms: i64,
    },
    BiometricEnabled {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        enabled: bool,
    },
    BiometricUnlock {
        accounts: Vec<BiometricAccountUnlock>,
    },
    /// The host passes these on to the desktop app.
    UnlockKeysRequested {
        requests: Vec<UnlockKeyRequest>,
    },
    AccountsRequested {
        request: AccountsRequest,
    },
    AccountsTaken {
        #[cfg_attr(feature = "generators", schemars(with = "Vec<String>"))]
        account_ids: Vec<AccountId>,
    },
    MasterPasswordReentryPeriod {
        #[serde(with = "decimal_i64")]
        #[cfg_attr(
            feature = "generators",
            schemars(schema_with = "decimal_i64::json_schema")
        )]
        period_ms: i64,
    },
    LocalData {
        accounts: Vec<LocalDataAccount>,
    },
    /// Everything local is gone. A reset that did not finish is an error instead.
    LocalDataReset,
    LostChangesAcknowledged {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    /// The answer is an ordinary edit and waits to be sent like any other.
    VersionChosen {
        item_id: String,
    },
    UnsavedChangeDismissed {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        operation_id: String,
    },
    /// How many Items. They wait to be sent like any other change. The rest stays among the changes that
    /// were not saved.
    NewerItemsSaved {
        #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
        saved: u32,
        #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
        left: u32,
    },
    ServerSearched {
        answer: ServerSearch,
    },
    SecretKeyHintRead {
        /// Absent when the Server says none.
        hint: Option<String>,
    },
    SignedIn {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        user_id: String,
    },
    SignupPrepared {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        secret_key: crate::SecretString,
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        recovery_key: crate::SecretString,
    },
    /// The Account exists. Without an `account_id` this Device could not open it, and the person has
    /// to sign in.
    SignupCompleted {
        #[cfg_attr(feature = "generators", schemars(with = "Option<String>"))]
        account_id: Option<AccountId>,
    },
    RecoveryCodeSent,
    RecoveryCodeChecked {
        accepted: bool,
    },
    /// This Recovery Key does not open the Account. The recovery goes on with another one.
    RecoveryKeyRejected,
    RecoveryPrepared {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        secret_key: crate::SecretString,
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        recovery_key: crate::SecretString,
    },
    /// The Account has the new credentials. `account_id` as in `SignupCompleted`.
    AccountRecovered {
        #[cfg_attr(feature = "generators", schemars(with = "Option<String>"))]
        account_id: Option<AccountId>,
    },
    AccountSetupDiscarded,
    AccountKeyPrepared {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        key: crate::SecretString,
        /// The whole sheet. A new Recovery Key stands on it beside the Secret Key that stays.
        kit: EmergencyKit,
    },
    /// Without `code_required` the Server sends no mail, and the change needs no code. The answer never
    /// tells whether another Account has the address.
    EmailChangePrepared {
        code_required: bool,
    },
    /// The Server has the new credentials. Without `unlocked` this Device could not open the Account
    /// with them and has locked it.
    CredentialsChanged {
        unlocked: bool,
    },
    /// The Account access state this Device holds after a `Lock` or `SignOut`. An Account this
    /// Device does not have answers `SignedOut`, because that is what it is.
    AccessChanged {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        access: AccountAccessState,
    },
    AccountDeletion {
        outcome: AccountDeletionOutcome,
    },
    VaultDeletionAccepted {
        operation_id: String,
        vault_id: String,
        #[serde(with = "decimal_u64")]
        #[cfg_attr(
            feature = "generators",
            schemars(schema_with = "decimal_u64::json_schema")
        )]
        replica_revision: u64,
    },
    VaultUpdateAccepted {
        operation_id: String,
        vault_id: String,
        #[serde(with = "decimal_u64")]
        #[cfg_attr(
            feature = "generators",
            schemars(schema_with = "decimal_u64::json_schema")
        )]
        replica_revision: u64,
    },
    VaultCreationAccepted {
        operation_id: String,
        vault_id: String,
        #[serde(with = "decimal_u64")]
        #[cfg_attr(
            feature = "generators",
            schemars(schema_with = "decimal_u64::json_schema")
        )]
        replica_revision: u64,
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
    /// The Item says something else by now than the form showed. Nothing was overwritten, and what the
    /// person typed is kept as a change that was not saved.
    ItemEditNotSaved {
        operation_id: String,
        rejection_code: String,
    },
    /// A line of the form cannot be right. Nothing was saved, so the form stays open.
    ItemDraftRefused {
        field: ItemDraftField,
    },
    /// Every line can be saved like this.
    ItemDraftFits,
    ImportBatchAccepted {
        operation_id: String,
        vault_id: String,
        item_ids: Vec<String>,
        #[serde(with = "decimal_u64")]
        #[cfg_attr(
            feature = "generators",
            schemars(schema_with = "decimal_u64::json_schema")
        )]
        replica_revision: u64,
    },
    ShareLinkCreated {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
        link: CreatedShareLink,
    },
    /// The Server decided against the link. Nothing was created.
    ShareLinkRefused {
        reason: ShareRefusal,
    },
    ItemShareLinks {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
        links: Vec<ShareLinkSummary>,
        base_share_url: String,
    },
    /// This Device remembers it.
    Noted,
    MadePasswords {
        passwords: Vec<MadePassword>,
    },
    #[cfg(feature = "mobile")]
    #[cfg_attr(feature = "generators", schemars(extend("x-mobile" = true)))]
    LoginSuggestions {
        suggestions: Vec<LoginSuggestion>,
    },
    QuietWebsites {
        websites: Vec<String>,
    },
    ShownForms {
        forms: Vec<ShownForm>,
    },
    ServerLogins {
        answer: ServerLogins,
    },
    ServerSignIns {
        own: Vec<ServerSignIn>,
    },
    FilledIn {
        /// Only what was asked for and what the Item has.
        values: Vec<FilledValue>,
        /// Something of the Login is still to come, see `FillInNext`.
        has_more: bool,
    },
    ItemsFound {
        found: ItemSearchResult,
    },
    ItemValueRead {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        value: crate::SecretString,
    },
    ItemValuesSuggested {
        suggestions: ItemSuggestions,
    },
    VaultIconSuggested {
        icon: String,
    },
    PasswordsSeenCounted {
        #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
        count: u32,
    },
    DraftRead {
        /// Nothing if nobody was writing.
        draft: Option<FormDraft>,
    },
    VaultItemsCounted {
        /// Without those in the Trash.
        #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
        items: u32,
        #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
        trashed: u32,
    },
    TwinsCounted {
        #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
        count: u32,
    },
    TotpLinkRead {
        /// Nothing if the text sets up no codes.
        setup: Option<TotpSetup>,
    },
    LoginsFound {
        logins: LoginsForPage,
    },
    WhatToSave {
        answer: WhatToSave,
    },
    PasskeyChoices {
        choices: Vec<PasskeyChoice>,
    },
    #[cfg(feature = "mobile")]
    #[cfg_attr(feature = "generators", schemars(extend("x-mobile" = true)))]
    PersonRequired,
    PasskeyUsed {
        assertion: PasskeyAssertion,
    },
    PasskeyCreated {
        created: CreatedPasskey,
    },
    /// One of the excluded passkeys is here already. Nothing was created.
    PasskeyExists,
    /// The newest first.
    OwnShareLinks {
        links: Vec<OwnShareLink>,
    },
    ShareAccessLogs {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        link_id: String,
        logs: Vec<ShareAccessLog>,
    },
    ShareLinkRevoked {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        link_id: String,
    },
    AttachmentRenamed {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        attachment_id: String,
    },
    AttachmentDeleted {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        attachment_id: String,
    },
    AttachmentDownloaded {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        attachment_id: String,
    },
    AttachmentUploaded {
        attachment_id: String,
        #[serde(with = "decimal_u64")]
        #[cfg_attr(
            feature = "generators",
            schemars(schema_with = "decimal_u64::json_schema")
        )]
        replica_revision: u64,
    },
    Teardown {
        scope: TeardownScope,
        status: TeardownStatus,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(feature = "generators", schemars(length(max = 2)))]
        failures: Vec<TeardownPhase>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum TeardownScope {
    Account {
        #[cfg_attr(
            feature = "generators",
            schemars(with = "String", regex(pattern = "^[\\s\\S]+$"))
        )]
        account_id: AccountId,
    },
    Device,
}

impl TeardownScope {
    pub(crate) fn covers(&self, account_id: &AccountId) -> bool {
        match self {
            Self::Account { account_id: scoped } => scoped == account_id,
            Self::Device => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum TeardownStatus {
    Complete,
    Incomplete,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum AccountDeletionOutcome {
    /// The Server has deleted the Account. `failures` names what may still be on this Device, and
    /// `RemoveAccount` repeats that part.
    Deleted {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(feature = "generators", schemars(length(max = 2)))]
        failures: Vec<TeardownPhase>,
    },
    ConfirmationEmailMismatch,
    /// The Account owns a Team that others still use.
    Blocked,
}

/// Closed, bounded failure vocabulary. It deliberately carries no host detail or identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum TeardownPhase {
    PlatformStorage,
    Replica,
}

/// The declared envelope every external Runtime request answers with.
///
/// Serde would otherwise emit its externally tagged `Result` spelling, an implicit wire shape no
/// contract describes. This adjacent tagging matches `RuntimeProjection`, and it keeps the
/// success payload intact: `RuntimeResponse` is itself internally tagged on `type`, so an
/// internally tagged envelope would collide with it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum RuntimeOutcome {
    Succeeded(RuntimeResponse),
    Failed(RuntimeError),
}

impl From<Result<RuntimeResponse, RuntimeError>> for RuntimeOutcome {
    fn from(value: Result<RuntimeResponse, RuntimeError>) -> Self {
        match value {
            Ok(response) => Self::Succeeded(response),
            Err(error) => Self::Failed(error),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ObservationRequest {
    TravelMode {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    WritableVaultCatalog,
    Items {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    /// The same Items as a list in its order, without anything secret. It is for a host that opens
    /// one of them at a time.
    ItemList {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        place: ItemPlace,
        /// Absent as long as nobody has chosen one.
        sorting: Option<ItemSorting>,
        /// Days begin at midnight where the person is.
        #[cfg_attr(feature = "generators", schemars(schema_with = "plain_i32_schema"))]
        utc_offset_minutes: i32,
    },
    /// The Vaults and tags that lead to a list.
    ItemPlaces {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    /// Which passwords somebody should change, and what matters most.
    #[cfg(feature = "mobile")]
    #[cfg_attr(feature = "generators", schemars(extend("x-mobile" = true)))]
    PasswordReport {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    /// One Item with everything in it.
    OpenItem {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
        item_id: String,
    },
    Operations {
        #[cfg_attr(feature = "generators", schemars(with = "String"))]
        account_id: AccountId,
    },
    RuntimeStatus {
        #[cfg_attr(feature = "generators", schemars(with = "Option<String>"))]
        account_id: Option<AccountId>,
    },
}

impl ObservationRequest {
    /// The Account whose open Items this shows.
    pub(crate) fn shows_items_of(&self) -> Option<&AccountId> {
        match self {
            Self::Items { account_id }
            | Self::ItemList { account_id, .. }
            | Self::ItemPlaces { account_id }
            | Self::OpenItem { account_id, .. } => Some(account_id),
            #[cfg(feature = "mobile")]
            Self::PasswordReport { account_id } => Some(account_id),
            Self::TravelMode { .. }
            | Self::WritableVaultCatalog
            | Self::Operations { .. }
            | Self::RuntimeStatus { .. } => None,
        }
    }

    pub fn account_id(&self) -> Option<&AccountId> {
        match self {
            Self::TravelMode { account_id }
            | Self::Items { account_id }
            | Self::ItemList { account_id, .. }
            | Self::ItemPlaces { account_id }
            | Self::OpenItem { account_id, .. }
            | Self::Operations { account_id } => Some(account_id),
            #[cfg(feature = "mobile")]
            Self::PasswordReport { account_id } => Some(account_id),
            Self::RuntimeStatus { account_id } => account_id.as_ref(),
            Self::WritableVaultCatalog => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TravelModeProjection {
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub account_id: AccountId,
    #[serde(with = "decimal_u64")]
    #[cfg_attr(
        feature = "generators",
        schemars(schema_with = "decimal_u64::json_schema")
    )]
    pub revision: u64,
    /// Nothing says which Vaults are missing, or how many.
    pub is_on: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum TravelModeCommandResult {
    Confirmed,
    /// The Server says something else than what was asked, so the person has to ask again.
    RetryRequired,
    /// Nobody can say. Core finds out with the next answer of the Server.
    Uncertain,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum RuntimeProjection {
    TravelMode(TravelModeProjection),
    WritableVaultCatalog(WritableVaultCatalogProjection),
    Items(ItemsProjection),
    ItemsUpdate(ItemsUpdate),
    ItemList(ItemListProjection),
    ItemPlaces(ItemPlacesProjection),
    #[cfg(feature = "mobile")]
    #[cfg_attr(feature = "generators", schemars(extend("x-mobile" = true)))]
    PasswordReport(PasswordReportProjection),
    OpenItem(Box<OpenItemProjection>),
    Operations(OperationsProjection),
    RuntimeStatus(RuntimeStatusProjection),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct WritableVaultCatalogProjection {
    #[serde(with = "decimal_u64")]
    #[cfg_attr(
        feature = "generators",
        schemars(schema_with = "decimal_u64::json_schema")
    )]
    pub revision: u64,
    pub vaults: Vec<WritableVaultProjection>,
}

/// Non-secret authority metadata for every currently unlocked writable Vault on this Device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct WritableVaultProjection {
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub account_id: AccountId,
    pub vault_id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_form: Option<String>,
    pub color: VaultColor,
    pub vault_type: VaultProjectionType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_url: Option<String>,
    pub role: VaultProjectionRole,
    pub members: Vec<VaultMemberProjection>,
}

/// A new share link. `share_url` opens the shared Item, and no other copy of it exists.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct CreatedShareLink {
    pub share_link_id: String,
    pub share_url: String,
    pub expires_at: String,
}

impl fmt::Debug for CreatedShareLink {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CreatedShareLink")
            .field("share_link_id", &self.share_link_id)
            .field("share_url", &"[redacted]")
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum ShareRefusal {
    ItemMissing,
    ReadOnly,
    /// An Authenticator without its secret says nothing.
    NothingToShare,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ItemsProjection {
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub account_id: AccountId,
    #[serde(with = "decimal_u64")]
    #[cfg_attr(
        feature = "generators",
        schemars(schema_with = "decimal_u64::json_schema")
    )]
    pub replica_revision: u64,
    pub items: Vec<ItemProjection>,
    /// Items that no key of this Device opens, although everything here is up to date.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unreadable: Vec<UnreadableItem>,
    /// Changes that the Server refused, until the person has decided about them. Also those that no
    /// Item in the list shows, such as a change in a Vault that is gone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unsaved: Vec<UnsavedChange>,
    /// The Vaults these Items live in, and who is in them.
    pub vaults: Vec<VaultProjection>,
    /// The colour that a new Vault gets when nobody chooses one: the one that is used least.
    pub next_vault_color: VaultColor,
    pub last_used: LastUsed,
    /// Who could see passwords that still count. The one who left last comes first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub former_members: Vec<FormerMember>,
    /// Absent while the check is off.
    #[serde(default, skip_serializing_if = "LeakCheck::is_off")]
    pub leak_check: LeakCheck,
}

/// Any later frame of an `Items` observation. It names only what is different from the frame before:
/// with many Vaults and people those are large, and a copied password changes no Item.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ItemsUpdate {
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub account_id: AccountId,
    #[serde(with = "decimal_u64")]
    #[cfg_attr(
        feature = "generators",
        schemars(schema_with = "decimal_u64::json_schema")
    )]
    pub replica_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<ItemProjection>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unreadable: Option<Vec<UnreadableItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unsaved: Option<Vec<UnsavedChange>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vaults: Option<Vec<VaultProjection>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_vault_color: Option<VaultColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_used: Option<LastUsed>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub former_members: Option<Vec<FormerMember>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leak_check: Option<LeakCheck>,
}

/// Which passwords are in a known data leak. A Login with a password that stands in neither list was
/// checked and is in none.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LeakCheck {
    pub is_on: bool,
    /// By Item.
    pub leaked: Vec<String>,
    /// Items whose password has no answer yet, whatever the reason is.
    pub unchecked: Vec<String>,
    /// When the last answer came.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked_at: Option<String>,
}

impl LeakCheck {
    fn is_off(&self) -> bool {
        !self.is_on
    }
}

/// Somebody who lost access to Vaults that this person manages. They could see these passwords. Whether
/// they looked at one or copied it, nobody knows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FormerMember {
    pub user_id: String,
    /// The name at the time when the access ended.
    pub name: String,
    /// The last one first.
    pub vaults: Vec<EndedAccess>,
    /// What still opens something. A changed password leaves the list by itself.
    pub passwords: Vec<SeenPassword>,
    /// How many were changed since then or ticked off.
    #[cfg_attr(
        feature = "generators",
        schemars(schema_with = "team_page::integer_schema")
    )]
    pub handled: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EndedAccess {
    pub vault_id: String,
    pub ended_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SeenPassword {
    pub item_id: String,
    /// The person could not see this Item, but this one, which had the same password.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_as: Option<String>,
}

/// When this person used something on this Device, in the spelling of the other dates. Nobody else
/// learns it, and another Device has its own.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LastUsed {
    /// By Item. One that was never used here is not in it.
    pub items: BTreeMap<String, String>,
    /// By Vault: when it was opened, or when an Item in it was used, whichever is later.
    pub vaults: BTreeMap<String, String>,
}

/// Everything in some Vaults in the clear.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultExport {
    pub vaults: Vec<VaultProjection>,
    pub items: Vec<VaultExportItem>,
}

impl fmt::Debug for VaultExport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("VaultExport([redacted])")
    }
}

impl Drop for VaultExport {
    fn drop(&mut self) {
        for item in &mut self.items {
            item.data.zeroize();
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultExportItem {
    pub item_id: String,
    pub vault_id: String,
    pub data: ItemDraft,
    pub favorite: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<AttachmentProjection>,
    pub created_at: String,
    pub updated_at: String,
}

/// One Vault as an Items reader needs it: enough to label it and to know what may be written.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct VaultProjection {
    pub vault_id: String,
    pub name: String,
    /// The short form of a customer, for example. Two Vaults may have the same one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_form: Option<String>,
    pub color: VaultColor,
    pub vault_type: VaultProjectionType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_url: Option<String>,
    /// This Account's membership in the Vault. A host derives "may I write an Item here"
    /// from it (anything but `ReadOnly`), and the manage affordances an Owner or Admin has
    /// and a Member does not. The first slice's narrower create rule filters on the Vault
    /// type as well.
    pub role: VaultProjectionRole,
    /// Somebody lost access since the last new key. Owners and admins can replace it.
    pub key_rotation_due: bool,
    /// Set while the Vault has a key that Core could not check. The Vault can be read, and
    /// nothing is saved or shared in it until `ConfirmVaultKey` names this key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unconfirmed_key_id: Option<String>,
    /// Why the person is asked about that key. The request is the same for both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unconfirmed_key_reason: Option<UnconfirmedKeyReason>,
    /// Everybody who can open the Vault, in the order they joined. It is empty for a moment after
    /// this person made the Vault.
    pub members: Vec<VaultMemberProjection>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum UnconfirmedKeyReason {
    /// Somebody who manages the Vault may have replaced its key. The person can ask them.
    Replaced,
    /// The Vault belongs to the person, and still somebody else made its key. That is right only if they
    /// took it over from somebody who left, or if somebody who manages it with them replaced the key. There
    /// may be nobody to ask but themselves.
    NotMadeByYou,
}

/// Somebody who can open a Vault.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultMemberProjection {
    pub user_id: String,
    pub name: String,
    pub email: String,
    pub role: VaultProjectionRole,
    /// This is the person who looks at it.
    pub is_you: bool,
}

/// Who changed an Item last.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum ItemAuthor {
    You,
    Member {
        name: String,
    },
    /// They are not in the Vault any more, so nobody says their name.
    FormerMember,
}

/// One Account's membership in one Vault.
///
/// The values are the Server's own closed `VaultRole` set, spelled the way the Server spells
/// them, so a host that already renders a role does not need a second vocabulary and a
/// translation table between the two.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum VaultProjectionRole {
    Owner,
    Admin,
    Member,
    ReadOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum VaultProjectionType {
    Personal,
    Team,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ItemProjection {
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub account_id: AccountId,
    pub item_id: String,
    pub vault_id: String,
    pub data: PublicItemDraft,
    /// It makes one-time codes. `data` lacks their key, and `ItemTotp` answers with a code.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_totp: bool,
    pub favorite: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<AttachmentProjection>,
    pub created_at: String,
    /// When it was changed last, and by whom.
    pub updated_at: String,
    pub changed_by: ItemAuthor,
    pub status: ItemProjectionStatus,
    /// Only for a change that was not saved. It is then about this change and not about an Item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unsaved: Option<UnsavedMark>,
    /// Two people changed this Item. The entry shows the version of the Server, and this one of the
    /// person waits until they say which counts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_version: Option<OwnVersion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edit_guard: Option<ItemEditGuard>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duplicate_source_guard: Option<ItemDuplicateGuard>,
}

/// Which change was not saved, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnsavedMark {
    pub operation_id: String,
    pub rejection_code: String,
    /// How many Items belong to this change. A decision about it is one about all of them.
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
    pub item_count: u32,
}

/// What this person wrote at the same time as somebody else.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnVersion {
    pub operation_id: String,
    pub changed_at: String,
    pub data: PublicItemDraft,
    /// It makes one-time codes. `data` lacks their key, like the entry.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_totp: bool,
    /// The names of the fields that say something else than the entry. There is at least one, and it may
    /// be the key that `data` lacks.
    pub differs: Vec<String>,
}

impl fmt::Debug for OwnVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("OwnVersion")
            .field("operation_id", &self.operation_id)
            .field("data", &"[redacted]")
            .field("differs", &self.differs)
            .finish()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum VersionToKeep {
    Own,
    Theirs,
}

/// An Item of which nothing can be shown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnreadableItem {
    pub item_id: String,
    pub vault_id: String,
}

/// What a form showed when it was opened. An edit builds on this and on nothing else.
///
/// The number of a version is not enough: two people can both have a version 2. So this names the
/// content itself, which is also the same when the Vault gets a new key or somebody marks the Item.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemEditGuard {
    pub item_id: String,
    pub vault_id: String,
    pub content_id: String,
}

/// Selection evidence for same-Vault Duplicate. This names either one confirmed Item version
/// or one exact locally accepted encrypted overlay, never a synthetic confirmed authority row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemDuplicateGuard {
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub account_id: AccountId,
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub incarnation_id: Incarnation,
    #[serde(with = "decimal_u64")]
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub lock_epoch: u64,
    pub source_item_id: String,
    pub vault_id: String,
    pub source: DuplicateSourceGuard,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum DuplicateSourceGuard {
    Authoritative {
        #[cfg_attr(feature = "generators", schemars(schema_with = "plain_i32_schema"))]
        item_version: i32,
    },
    AcceptedOverlay {
        operation_id: String,
    },
}

#[cfg(test)]
mod duplicate_source_guard_tests {
    use super::DuplicateSourceGuard;

    #[test]
    fn nested_guard_fields_use_the_generated_camel_case_wire_contract() {
        assert_eq!(
            serde_json::to_value(DuplicateSourceGuard::Authoritative { item_version: 2 }).unwrap(),
            serde_json::json!({"type":"authoritative","itemVersion":2})
        );
        assert_eq!(
            serde_json::to_value(DuplicateSourceGuard::AcceptedOverlay {
                operation_id: "operation-1".into(),
            })
            .unwrap(),
            serde_json::json!({"type":"acceptedOverlay","operationId":"operation-1"})
        );
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct AttachmentProjection {
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub account_id: AccountId,
    pub attachment_id: String,
    pub item_id: String,
    pub vault_id: String,
    pub name: String,
    pub content_type: String,
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_i32_schema"))]
    pub file_size: i32,
    pub uploaded_by: String,
    pub created_at: String,
}

#[cfg(feature = "generators")]
fn plain_i32_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({
        "type": "integer",
        "minimum": i32::MIN,
        "maximum": i32::MAX
    })
}

#[cfg(feature = "generators")]
fn plain_u32_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({ "type": "integer", "minimum": 0, "maximum": u32::MAX })
}

#[cfg(feature = "generators")]
fn optional_plain_u32_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({ "type": ["integer", "null"], "minimum": 0, "maximum": u32::MAX })
}

impl fmt::Debug for AttachmentProjection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AttachmentProjection")
            .field("account_id", &self.account_id)
            .field("attachment_id", &self.attachment_id)
            .field("item_id", &self.item_id)
            .field("vault_id", &self.vault_id)
            .field("plaintext", &"[redacted]")
            .finish()
    }
}

impl fmt::Debug for ItemProjection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ItemProjection")
            .field("account_id", &self.account_id)
            .field("item_id", &self.item_id)
            .field("vault_id", &self.vault_id)
            .field("plaintext", &"[redacted]")
            .field("status", &self.status)
            .finish()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum ItemProjectionStatus {
    Pending,
    Authoritative,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct RuntimeStatusProjection {
    #[cfg_attr(feature = "generators", schemars(with = "Option<String>"))]
    pub account_id: Option<AccountId>,
    #[serde(with = "decimal_u64")]
    #[cfg_attr(
        feature = "generators",
        schemars(schema_with = "decimal_u64::json_schema")
    )]
    pub revision: u64,
    pub accounts: Vec<AccountStatus>,
    pub closed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct AccountStatus {
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub account_id: AccountId,
    #[serde(with = "decimal_u64")]
    #[cfg_attr(
        feature = "generators",
        schemars(schema_with = "decimal_u64::json_schema")
    )]
    pub replica_revision: u64,
    pub access: AccountAccessState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_identity: Option<AccountDisplayIdentity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiting_reason: Option<AccountWaitingReason>,
    /// Unsent changes that could not be read any more, until the person has seen the notice.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
    pub lost_changes: u32,
    /// Refused changes that the person still has to decide about. `ItemsProjection` says which.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
    pub unsaved_changes: u32,
    /// Accepted changes that the Server does not have yet. A Sign out loses them, and `unsaved_changes`.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
    pub unsent_changes: u32,
    /// Set while the Server does not answer. On a Device that never had anything of the Account also while the
    /// Server cannot give it. Until one of the two is clear, its Items are not shown as empty: no answer about
    /// them comes at all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offline: Option<OfflineStatus>,
    /// Set in the browser extension while the desktop app has this Account and can be reached. Then the
    /// app decides whether it is open, and nobody types a master password here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_desktop_app: Option<AccountAccessState>,
}

/// The person sees what was complete at some time. A change after that may be missing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OfflineStatus {
    /// `None` when this Device never had everything.
    pub complete_at: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct AccountUnlockResult {
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub account_id: AccountId,
    pub failure: Option<RuntimeErrorCode>,
}

pub(crate) fn is_zero(count: &u32) -> bool {
    *count == 0
}

/// One Account as "Reset local data" names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LocalDataAccount {
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub account_id: AccountId,
    pub display_identity: Option<AccountDisplayIdentity>,
    /// Absent when the stored changes cannot be counted.
    #[cfg_attr(
        feature = "generators",
        schemars(schema_with = "optional_plain_u32_schema")
    )]
    pub unsent_changes: Option<u32>,
}

/// The non-secret identity a host may render for one installed Account.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct AccountDisplayIdentity {
    pub email: String,
    pub name: String,
    pub team_name: Option<String>,
    pub team_avatar_url: Option<String>,
    /// Without its secret part, so that it can be shown.
    pub server_url: String,
    /// Behind the address of the sign of a website: `<server_url>/favicon/<host>?k=<picture_key>`. It
    /// opens pictures and nothing else. Absent where a cookie does it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture_key: Option<String>,
    pub secret_key_hint: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum AccountWaitingReason {
    ReauthenticationRequired,
    /// Somebody signed this Device out on another one, so nothing of the Account is left here.
    DeviceSignedOut,
    /// The person is not in the Team any more, so nothing of the Account is left here.
    RemovedFromTeam,
    /// The person deleted the Account on another Device, so nothing of it is left here. Nobody can sign in
    /// to it again.
    AccountDeleted,
    /// The Server wants the secret part of its address, which is a new one now. Everything here stays,
    /// and a sign-in with the whole address goes on.
    ServerClosed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum BiometricKind {
    TouchId,
    FaceId,
    WindowsHello,
    Fingerprint,
    Face,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct BiometricHardware {
    pub has_hardware: bool,
    pub is_enrolled: bool,
    pub kind: Option<BiometricKind>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum BiometricFailure {
    Unavailable,
    NotEnrolled,
    NotEnabled,
    PasswordRequired,
    Cancelled,
    Failed,
    LockedOut,
    /// Another finger or face was added, so the system gave up the key. Biometric unlock is off now.
    EnrollmentChanged,
    AccountChanged,
    TravelUnverified,
    StorageUnavailable,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct BiometricAccountAvailability {
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub account_id: AccountId,
    pub enabled: bool,
    pub failure: Option<BiometricFailure>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct BiometricAccountUnlock {
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub account_id: AccountId,
    /// None means the explicitly requested Account unlocked successfully.
    pub failure: Option<BiometricFailure>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum AccountAccessState {
    SignedOut,
    Locked,
    Unlocked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RuntimeErrorCode {
    /// The Server names another key for a person than this Device saw first. Nothing is shared with it.
    RecipientKeyChanged,
    RuntimeClosed,
    Cancelled,
    AccountMissing,
    AccountAlreadyInstalled,
    AuthenticationRequired,
    AuthenticationUnavailable,
    /// These are not the credentials of an Account. The Server does not say which part is wrong, or
    /// whether the email has an Account.
    CredentialsRejected,
    /// The password was right, and an administrator has locked the Account. This Device then keeps
    /// nothing of it.
    AccountLocked,
    /// The Server has deleted the Account. This Device then removes it as well.
    AccountDeleted,
    /// The answer to a request was lost, and the Server then proved that it did not apply it.
    NotApplied,
    /// The answer to a request was lost, and Core could not find out whether the Server applied it.
    OutcomeUnknown,
    CredentialUnavailable,
    StorageUnavailable,
    RetryableTransport,
    /// The Server refused this because there were too many requests, and it did nothing. The problem says
    /// after how many seconds it works again, if the Server knows.
    RateLimited,
    /// An online-only foreground read or command could not reach the Server. Nothing is queued;
    /// the host shows it as unavailable offline, distinct from a failed or absent answer.
    ConnectionRequired,
    VersionEvidenceUnavailable,
    AuthorityMissing,
    AccessDenied,
    /// The Server answers only people who have its whole address. It looked at nothing else.
    ServerClosed,
    ReadOnly,
    /// The Server holds a newer key of the Vault. It changed nothing.
    VaultKeySuperseded,
    /// Somebody is in the Vault who was not in the list when the person started. Its key stays.
    VaultMembersChanged,
    /// The Vault has a new key that this Device could not check. Nothing is sealed or shared under
    /// it until the person confirms it.
    VaultKeyUnconfirmed,
    /// New credentials have to reach every Vault, and Travel mode hides some.
    TravelModeOn,
    QuotaExceeded,
    SizeRejected,
    SourceFailure,
    SinkFailure,
    InvariantViolation,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[error("{code:?}: {message}")]
pub struct RuntimeError {
    pub code: RuntimeErrorCode,
    pub message: String,
    #[serde(
        default,
        rename = "teamPageProblem",
        skip_serializing_if = "Option::is_none"
    )]
    pub team_page_problem: Option<Box<TeamPageProblem>>,
}

impl RuntimeError {
    pub(crate) fn new(code: RuntimeErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            team_page_problem: None,
        }
    }

    /// The Server refused the request before it looked at it, so it has certainly done nothing.
    pub(crate) fn proves_nothing_was_done(&self) -> bool {
        matches!(
            self.code,
            RuntimeErrorCode::RateLimited | RuntimeErrorCode::ServerClosed
        )
    }
}

#[cfg(feature = "generators")]
#[derive(schemars::JsonSchema)]
struct RuntimeProtocolContract {
    request: RuntimeRequest,
    outcome: RuntimeOutcome,
    observation: ObservationRequest,
    projection: RuntimeProjection,
    // Between the desktop app and the browser extension. The generator loses the name of a type under a doc comment.
    to_desktop_app: ToDesktopApp,
    from_desktop_app: FromDesktopApp,
}

#[cfg(feature = "generators")]
#[doc(hidden)]
pub fn runtime_protocol_contract_schema() -> schemars::Schema {
    let mut settings = schemars::generate::SchemaSettings::draft2020_12();
    settings.contract = schemars::generate::Contract::Serialize;
    settings
        .into_generator()
        .into_root_schema_for::<RuntimeProtocolContract>()
}

/// Where a host gets what it observes. The Runtime calls this in one step with its last look at the
/// Session, so it must neither wait nor call the Runtime.
pub trait ObservationSink: Send + Sync + 'static {
    fn publish(&self, projection: RuntimeProjection);
    /// Whatever was published here and not handed on yet is void.
    fn retract(&self);
}

struct CancellationState {
    cancelled: AtomicBool,
    changed: watch::Sender<bool>,
}

#[derive(Clone)]
pub struct RequestCancellation(Arc<CancellationState>);

impl Default for RequestCancellation {
    fn default() -> Self {
        let (changed, _) = watch::channel(false);
        Self(Arc::new(CancellationState {
            cancelled: AtomicBool::new(false),
            changed,
        }))
    }
}

impl RequestCancellation {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        if !self.0.cancelled.swap(true, Ordering::SeqCst) {
            self.0.changed.send_replace(true);
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.cancelled.load(Ordering::SeqCst)
    }

    pub async fn cancelled(&self) {
        let mut changed = self.0.changed.subscribe();
        while !*changed.borrow_and_update() {
            if changed.changed().await.is_err() {
                return;
            }
        }
    }
}

/// Non-secret progress of accepted Operations. An applied one is named until the Runtime ends.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct OperationsProjection {
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub account_id: AccountId,
    #[serde(with = "decimal_u64")]
    #[cfg_attr(
        feature = "generators",
        schemars(schema_with = "decimal_u64::json_schema")
    )]
    pub replica_revision: u64,
    pub operations: Vec<OperationProjection>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct OperationProjection {
    pub operation_id: String,
    pub kind: OperationProjectionKind,
    pub resolution: OperationResolution,
    #[cfg_attr(
        feature = "generators",
        schemars(schema_with = "optional_import_count_schema")
    )]
    pub imported_count: Option<u16>,
    pub rejection_code: Option<String>,
}

/// A change that the Server refused for good. It is only on this Device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnsavedChange {
    pub operation_id: String,
    pub kind: OperationProjectionKind,
    pub vault_id: String,
    pub accepted_at: String,
    pub rejection_code: String,
    /// Whether the person wrote something that exists only here. Then it can be saved as new.
    pub has_content: bool,
    /// Empty when the change is about the Vault itself.
    pub items: Vec<UnsavedItem>,
    /// The person is asked at the Item which version counts. See `ItemProjection::own_version`.
    pub is_question: bool,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnsavedItem {
    pub item_id: String,
    /// Absent when no key on this Device opens the content.
    pub title: Option<String>,
}

impl fmt::Debug for UnsavedItem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("UnsavedItem")
            .field("item_id", &self.item_id)
            .field("title", &"[redacted]")
            .finish()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum OperationResolution {
    Pending,
    Applied,
    Rejected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum OperationProjectionKind {
    CreateVault,
    UpdateVault,
    DeleteVault,
    CreateItem,
    UpdateItem,
    SetItemFavorite,
    TrashItem,
    RestoreItem,
    MoveItem,
    PermanentlyDeleteItem,
    ImportItems,
}

impl From<crate::replica::OperationKind> for OperationProjectionKind {
    fn from(value: crate::replica::OperationKind) -> Self {
        match value {
            crate::replica::OperationKind::CreateVault => Self::CreateVault,
            crate::replica::OperationKind::UpdateVault => Self::UpdateVault,
            crate::replica::OperationKind::DeleteVault => Self::DeleteVault,
            crate::replica::OperationKind::CreateItem => Self::CreateItem,
            crate::replica::OperationKind::UpdateItem => Self::UpdateItem,
            crate::replica::OperationKind::SetItemFavorite => Self::SetItemFavorite,
            crate::replica::OperationKind::TrashItem => Self::TrashItem,
            crate::replica::OperationKind::RestoreItem => Self::RestoreItem,
            crate::replica::OperationKind::MoveItem => Self::MoveItem,
            crate::replica::OperationKind::PermanentlyDeleteItem => Self::PermanentlyDeleteItem,
            crate::replica::OperationKind::ImportItems => Self::ImportItems,
        }
    }
}

#[cfg(feature = "generators")]
fn optional_import_count_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({ "type": ["integer", "null"], "minimum": 0, "maximum": 200 })
}

#[cfg(feature = "generators")]
fn optional_plain_i32_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({ "type": ["integer", "null"], "minimum": -2147483648_i64, "maximum": 2147483647_i64 })
}

/// Transient setup disclosure: never part of an observation or persisted projection.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeviceSetupDisclosure {
    #[zeroize(skip)]
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub account_id: AccountId,
    pub email: String,
    pub server_url: String,
    pub team_name: Option<String>,
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub secret_key: crate::SecretString,
}
impl fmt::Debug for DeviceSetupDisclosure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("DeviceSetupDisclosure([redacted])")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum ActivityKind {
    Interaction,
    Focus,
    Blur,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_period_keeps_its_sign_and_every_other_spelling_is_refused() {
        for period_ms in [i64::MIN, -1, 0, i64::MAX] {
            let request = RuntimeRequest::SetMasterPasswordReentryPeriod { period_ms };
            let json = serde_json::to_value(&request).unwrap();
            assert_eq!(json["periodMs"], period_ms.to_string());
            let parsed: RuntimeRequest = serde_json::from_value(json).unwrap();
            assert_eq!(parsed, request);
        }
        for invalid in [
            json!(0),
            json!("-0"),
            json!("+1"),
            json!("01"),
            json!("9223372036854775808"),
            json!("-9223372036854775809"),
        ] {
            let request = json!({ "type": "setMasterPasswordReentryPeriod", "periodMs": invalid });
            assert!(serde_json::from_value::<RuntimeRequest>(request).is_err());
        }
    }

    #[test]
    fn nothing_that_an_answer_shows_gets_into_a_log() {
        let secret = "UNIQUE-SECRET";
        let export = VaultExport {
            vaults: Vec::new(),
            items: vec![VaultExportItem {
                item_id: "item".into(),
                vault_id: "vault".into(),
                data: ItemDraft::SecureNote(SecureNoteItemData {
                    title: secret.into(),
                    note: secret.into(),
                    notes: None,
                    custom_fields: Vec::new(),
                    tags: Vec::new(),
                }),
                favorite: false,
                attachments: Vec::new(),
                created_at: String::new(),
                updated_at: String::new(),
            }],
        };
        let disclosure = DeviceSetupDisclosure {
            account_id: "account".into(),
            email: secret.into(),
            server_url: secret.into(),
            team_name: None,
            secret_key: secret.into(),
        };
        for response in [
            RuntimeResponse::VaultsExported { export },
            RuntimeResponse::DeviceSetup { disclosure },
        ] {
            assert!(!format!("{response:?}").contains(secret));
        }
    }
}
