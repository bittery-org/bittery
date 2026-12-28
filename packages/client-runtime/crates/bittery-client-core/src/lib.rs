//! Shared Client Runtime policy.
//!
//! This crate deliberately knows no host framework or binding generator. Platform crates translate
//! its closed protocol and execute primitive ports; they do not own Runtime behavior.

mod account_keys;
mod auth_http;
mod authentication;
mod authentication_installation;
mod device_timer;
mod emergency_kit;
mod found_text;
mod http_transport;
mod new_password;
#[cfg(feature = "mobile")]
mod password_rating;
mod platform_storage;
mod random;
mod vault_icon;
mod words;
#[cfg(feature = "binding-test-harness")]
#[doc(hidden)]
pub use device_timer::sleep_device_timer_for_test;
mod ports;
mod protocol;
mod replica;
mod runtime;
mod server_address;
#[cfg(not(target_arch = "wasm32"))]
mod sqlite_file;
#[cfg(not(target_arch = "wasm32"))]
mod sqlite_schema;
#[cfg(not(target_arch = "wasm32"))]
#[doc(hidden)]
pub use sqlite_schema::validate as validate_native_sqlite_schema;
mod websites;
mod wire;

#[cfg(any(test, feature = "binding-test-harness"))]
mod test_fixtures;
#[cfg(test)]
mod tests;

pub use new_password::{NewPassword, NewPasswordStrength, PasswordRecipe};
pub use wire::secret_json;
pub use words::WordLanguage;

pub mod server_contract {
    include!("generated/server.rs");
}

#[doc(hidden)]
pub use auth_http::{normalize_server_url, AuthClientConfig, ClientPlatform};
#[cfg(not(target_arch = "wasm32"))]
#[doc(hidden)]
pub use device_timer::elapsed_ms;
#[doc(hidden)]
pub use http_transport::SerializedHttpExecutor;
#[doc(hidden)]
pub use http_transport::{
    HttpHeader, HttpMethod, HttpRequest, HttpResponse, HttpStreamCommand, HttpStreamResponse,
};
#[doc(hidden)]
pub use runtime::DirectRoutes;
#[doc(hidden)]
pub use server_address::{ServerAddress, TlsPin, LOCAL_ORIGIN};

#[doc(hidden)]
pub use platform_storage::SerializedPlatformStorageExecutor;
#[doc(hidden)]
pub use platform_storage::{
    PlatformStorageArea, PlatformStorageRequest, PlatformStorageResponse, SecretString,
};
pub use protocol::{
    AccountAccessState, AccountDeletionOutcome, AccountDisplayIdentity, AccountId, AccountKeyKind,
    AccountStatus, AccountUnlockResult, AccountWaitingReason, Address, AppColors,
    AttachmentProjection, AuthenticatorItemData, BiometricAccountAvailability,
    BiometricAccountUnlock, BiometricFailure, BiometricHardware, BiometricKind, BrowserAccount,
    BrowserAction, BrowserAnswer, BrowserPage, BrowserPasskey, BrowserPasskeyChoice,
    CreateShareDraft, CreateVaultType, CreatedShareLink, CredentialChange, CreditCardItemData,
    CustomField, CustomFieldKind, DuplicateSourceGuard, EditableItemDraft, EditableLoginItemData,
    EmergencyKit, EndedAccess, FormerMember, FromDesktopApp, GivenAccess, IdentityItemData,
    ImportItemDraft, Incarnation, InvitationAdminAction, ItemAuthor, ItemCategory, ItemDetail,
    ItemDraft, ItemDuplicateGuard, ItemEditGuard, ItemHeading, ItemListProjection, ItemPlace,
    ItemProjection, ItemProjectionStatus, ItemSection, ItemSorting, ItemStep, ItemsProjection,
    ItemsUpdate, KeyWords, LastUsed, LeakCheck, ListedItem, LocalDataAccount, LoginItemData,
    MyInvitationAction, MyTeamInvitation, NamedVaultAccess, ObservationRequest, ObservationSink,
    OfflineStatus, OperationProjection, OperationProjectionKind, OperationResolution,
    OperationsProjection, OwnShareLink, Passkey, PasskeyStatus, PasskeyStatusReason,
    PasswordHistoryEntry, PhoneNumber, PublicItemDraft, PublicLoginItemData, PublicPasskey,
    RequestCancellation, RuntimeError, RuntimeErrorCode, RuntimeOutcome, RuntimeProjection,
    RuntimeRequest, RuntimeResponse, RuntimeStatusProjection, SavePlace, SecureNoteItemData,
    SeenPassword, ServerSearch, ShareAccessLog, ShareExpiration, ShareLinkSummary, ShareRefusal,
    SharedItemName, TeardownPhase, TeardownScope, TeardownStatus, ToDesktopApp, TotpAlgorithm,
    TotpDigits, TravelModeCommandResult, TravelModeProjection, UnconfirmedKeyReason,
    UnreadableItem, UnsavedChange, UnsavedItem, UnsavedMark, VaultAccess, VaultExport,
    VaultExportItem, VaultMemberProjection, VaultProjection, VaultProjectionType, VaultTextPatch,
    VersionToKeep, WritableVaultCatalogProjection, WritableVaultProjection,
};

#[doc(hidden)]
pub use replica::SerializedReplicaExecutor;
#[cfg(not(target_arch = "wasm32"))]
#[doc(hidden)]
pub use replica::SqliteReplica;
pub use runtime::{open_shared_item, ObservationHandle, Runtime};
#[doc(hidden)]
pub use runtime::{
    DesktopPublication, FileSource, FileTarget, LocalDatabases, ObjectDownload, ObjectStorage,
    ObjectUpload, ObjectUploadOutcome, RequestFile, TransferFailed, Turn,
};

pub use runtime::{BiometricPort, BiometricPromptResult, BrowserAccess, BrowserGrant, PersonProof};

mod known_keys;

/// The schema of a contract with the hosts, for `scripts/generate-contract.mjs`.
#[cfg(feature = "generators")]
#[doc(hidden)]
pub fn contract_schema(contract: &str) -> schemars::Schema {
    fn schema_of<T: schemars::JsonSchema>() -> schemars::Schema {
        let mut settings = schemars::generate::SchemaSettings::draft2020_12();
        settings.contract = schemars::generate::Contract::Serialize;
        settings.into_generator().into_root_schema_for::<T>()
    }
    match contract {
        "http-transport" => schema_of::<http_transport::HttpTransportContract>(),
        "persistence" => schema_of::<replica::ReplicaPersistenceContract>(),
        "platform-storage" => schema_of::<platform_storage::PlatformStorageContract>(),
        "runtime-protocol" => schema_of::<protocol::RuntimeProtocolContract>(),
        other => panic!("there is no contract {other}"),
    }
}

#[cfg(feature = "generators")]
pub fn import_limits() -> serde_json::Value {
    use runtime::import_formats::{MAX_ARCHIVE, MAX_INPUT, MAX_KEY_FILE};
    serde_json::json!({"input":MAX_INPUT,"archive":MAX_ARCHIVE,"keyFile":MAX_KEY_FILE})
}
