//! Shared Client Runtime policy.
//!
//! This crate deliberately knows no host framework or binding generator. Platform crates translate
//! its closed protocol and execute primitive ports; they do not own Runtime behavior.

mod http_transport;
mod platform_storage;
// Ticket 19 keeps Server authentication policy behind one typed Rust-owned HTTP seam.
mod account_keys;
mod auth_http;
// Ticket 19 keeps the complete unchanged SRP/KDF ceremony behind one private deep module.
mod authentication;
// Ticket 19 keeps compatibility wrapping and time conversion private until Account installation.
mod authentication_installation;
// Ticket 21 slice B needs a wall clock the Runtime can wait on, not only read.
mod device_timer;
mod emergency_kit;
mod found_text;
mod new_password;
#[cfg(feature = "mobile")]
mod password_rating;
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
pub use words::WordLanguage;

pub mod server_contract {
    include!("generated/server.rs");
}

#[doc(hidden)]
pub use auth_http::{normalize_server_url, AuthClientConfig, ClientPlatform};
#[cfg(not(target_arch = "wasm32"))]
#[doc(hidden)]
pub use device_timer::elapsed_ms;
#[cfg(feature = "generators")]
#[doc(hidden)]
pub use http_transport::http_transport_contract_schema;
#[doc(hidden)]
pub use http_transport::SerializedHttpExecutor;
#[doc(hidden)]
pub use http_transport::{
    HttpHeader, HttpMethod, HttpRequest, HttpResponse, HttpStreamCommand, HttpStreamResponse,
};
#[doc(hidden)]
pub use server_address::{server_and_door, DoorHeader};

#[cfg(feature = "generators")]
#[doc(hidden)]
pub use platform_storage::platform_storage_contract_schema;
#[doc(hidden)]
pub use platform_storage::SerializedPlatformStorageExecutor;
#[doc(hidden)]
pub use platform_storage::{
    PlatformStorageArea, PlatformStorageRequest, PlatformStorageResponse, SecretString,
};
#[cfg(feature = "generators")]
#[doc(hidden)]
pub use protocol::runtime_protocol_contract_schema;
pub use protocol::{
    AccountAccessState, AccountDeletionOutcome, AccountDisplayIdentity, AccountId, AccountKeyKind,
    AccountStatus, AccountUnlockResult, AccountWaitingReason, AccountsRequest, ActivityKind,
    Address, AppColors, AttachmentProjection, AuthenticatorItemData, BiometricAccountAvailability,
    BiometricAccountUnlock, BiometricFailure, BiometricHardware, BiometricKind, CreateShareDraft,
    CreateVaultType, CreatedShareLink, CredentialChange, CreditCardItemData, CustomField,
    CustomFieldKind, DesktopAppAccount, DeviceSetupDisclosure, DuplicateSourceGuard,
    EditableItemDraft, EditableLoginItemData, EmergencyKit, EndedAccess, FormerMember,
    FromDesktopApp, GivenAccess, IdentityItemData, ImportItemDraft, Incarnation,
    InvitationAdminAction, InvitationToken, ItemAuthor, ItemCategory, ItemDetail, ItemDraft,
    ItemDuplicateGuard, ItemEditGuard, ItemHeading, ItemListProjection, ItemPlace, ItemProjection,
    ItemProjectionStatus, ItemSection, ItemSorting, ItemStep, ItemsProjection, ItemsUpdate,
    KeyWords, LastUsed, LeakCheck, ListedItem, LocalDataAccount, LoginItemData, MyInvitationAction,
    MyTeamInvitation, NamedVaultAccess, ObservationRequest, ObservationSink, OfflineStatus,
    OperationProjection, OperationProjectionKind, OperationResolution, OperationsProjection,
    OwnShareLink, Passkey, PasskeyStatus, PasskeyStatusReason, PasswordHistoryEntry, PhoneNumber,
    PublicItemDraft, PublicLoginItemData, PublicPasskey, RequestCancellation, RuntimeError,
    RuntimeErrorCode, RuntimeOutcome, RuntimeProjection, RuntimeRequest, RuntimeResponse,
    RuntimeStatusProjection, SealedAccounts, SealedUnlockKey, SecureNoteItemData, SeenPassword,
    ServerSearch, ShareAccessLog, ShareAccessMode, ShareExpiration, ShareLinkStatus,
    ShareLinkSummary, ShareRefusal, SharedItemName, TeardownPhase, TeardownScope, TeardownStatus,
    ToDesktopApp, TotpAlgorithm, TotpDigits, TravelModeCommandResult, TravelModeProjection,
    UnconfirmedKeyReason, UnlockKeyRequest, UnreadableItem, UnsavedChange, UnsavedItem,
    UnsavedMark, VaultAccess, VaultExport, VaultExportItem, VaultMemberProjection, VaultProjection,
    VaultProjectionRole, VaultProjectionType, VaultTextPatch, WritableVaultCatalogProjection,
    WritableVaultProjection,
};

#[cfg(feature = "generators")]
#[doc(hidden)]
pub use replica::persistence_contract_schema;
#[doc(hidden)]
pub use replica::SerializedReplicaExecutor;
#[cfg(not(target_arch = "wasm32"))]
#[doc(hidden)]
pub use replica::SqliteReplica;
pub use runtime::{open_shared_item, ObservationHandle, Runtime};
#[doc(hidden)]
pub use runtime::{
    FileSource, FileTarget, LocalDatabases, ObjectDownload, ObjectStorage, ObjectUpload,
    ObjectUploadOutcome, RequestFile, TransferFailed, Turn,
};

pub use runtime::{BiometricPort, BiometricPromptResult, HandedAccounts, PersonProof};

mod known_keys;
