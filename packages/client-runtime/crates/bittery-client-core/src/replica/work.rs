//! Accepted work: one row with the request that is sent, what the person sees of it, and the key it
//! is sealed under.
use super::account::{
    AuthorityAttachmentRecord, AuthorityItemCategory, AuthorityVaultRecord, AuthorityVaultRole,
    AuthorityVaultType,
};
use crate::{
    http_transport::{HttpHeader, HttpMethod},
    wire::{decimal_u64, import::ImportRequestBody},
};
use serde::{Deserialize, Serialize};

/// The most Items one Import batch may ever carry.
pub(crate) const MAX_IMPORT_ITEMS: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct OperationRecord {
    pub operation_id: String,
    /// The identity the host was given, when this work has been sealed again since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_as: Option<String>,
    /// Refused together with this one, because they belong to the same Item. The last content of the
    /// person is here, so this row answers for all of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stands_for: Vec<String>,
    pub accepted_at: String,
    /// The order in which the person made the changes of this Account. It stays when work is sealed
    /// again.
    #[serde(with = "decimal_u64")]
    pub position: u64,
    pub kind: OperationKind,
    /// The Vaults that the Item leaves with what the person wrote, in this Move or in a refused one before
    /// this. A Move without any brings nothing new, and everything about it follows the Item.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub came_from: Vec<String>,
    pub target: ResourceRef,
    pub request: ImmutableHttpRequest,
    /// The Item as the person sees it until the Server has answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlay: Option<ItemOverlay>,
    /// Absent when nothing in the request is sealed or wrapped, and once this Device may no longer
    /// open the Vault.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sealed_under: Option<SealedUnder>,
    /// The Server will never store these bytes. They wait to be sealed under the current key.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub superseded: bool,
    /// The Server applied this, and what it changed is not here yet. The row ends together with the
    /// refresh that brings it, whichever tab does that. Until then it shows what the person saved.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub applied: bool,
    /// The final answer. The row stays until the person decides what happens to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rejected: Option<RejectionCode>,
}

/// The closed set of changes that are stored before they are sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum OperationKind {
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

/// What an Operation is about. A Move names the Vault it goes to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum ResourceRef {
    Item { item_id: String, vault_id: String },
    Vault { vault_id: String },
    ImportBatch { vault_id: String },
}

/// The exact bytes an Operation sends, however often. The Session is added when it is sent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ImmutableHttpRequest {
    pub method: HttpMethod,
    pub path: String,
    pub headers: Vec<HttpHeader>,
    pub body: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ItemOverlay {
    pub category: AuthorityItemCategory,
    pub encrypted_data: String,
    pub encryption_iv: String,
    pub encryption_algorithm: String,
    pub encryption_version: i32,
    pub encrypted_by_user_id: String,
    pub version: i32,
    /// In the RFC 3339 spelling of the Server, so one list can sort both.
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub attachments: Vec<AuthorityAttachmentRecord>,
    pub permanently_deleted: bool,
}

/// The key of the Vault that content is sealed under, wrapped for this Account's own public key. It
/// opens the content whatever happens to the Vault, and it survives a password change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SealedUnder {
    pub key_version: i32,
    pub encrypted_vault_key: String,
}

impl SealedUnder {
    /// Vaults count from one.
    pub(crate) const A_KEY_OF_ITS_OWN: i32 = 0;
}

/// Accepted work that the Server applied. Its row is gone, and a host may still wait for the answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AppliedOperation {
    pub given_id: String,
    pub kind: OperationKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub imported_count: Option<u16>,
}

/// Why accepted work was refused, in the spelling of the Server.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RejectionCode {
    InvalidCiphertext,
    VaultAccessDenied,
    VaultReadOnly,
    ItemIdConflict,
    ItemNotFound,
    ItemVersionConflict,
    ItemTrashed,
    ItemNotTrashed,
    SourceVaultMismatch,
    TargetVaultAccessDenied,
    TargetVaultReadOnly,
    AttachmentStateConflict,
    /// Sealed under a Vault key that has been replaced. The same bytes are never stored.
    VaultKeySuperseded,
    VaultIdConflict,
    /// There is more in it than the person has confirmed, so it was not deleted.
    VaultHasChanged,
    TeamMembershipRequired,
    /// The Vault or its owner has as much as fits, or the person has as many Vaults.
    LimitReached,
    /// Not from the Server: it only has an older version than this Device, or none any more.
    ServerIsOlder,
    /// Not from the Server and not final: the Vault has a new key, and the change waits until the person
    /// confirms it.
    VaultKeyUnconfirmed,
    /// Not from the Server: it refused the new Vault that this lies in, so there never was one.
    VaultNotCreated,
    /// The Server took none of it and gave no reason of its own.
    Refused,
}

impl ResourceRef {
    pub(crate) fn item_id(&self) -> Option<&str> {
        match self {
            Self::Item { item_id, .. } => Some(item_id),
            Self::Vault { .. } | Self::ImportBatch { .. } => None,
        }
    }

    pub(crate) fn vault_id(&self) -> &str {
        match self {
            Self::Item { vault_id, .. }
            | Self::Vault { vault_id }
            | Self::ImportBatch { vault_id } => vault_id,
        }
    }
}

impl OperationRecord {
    /// Whether it changes what this Item says or where it is. A star does neither.
    pub(crate) fn changes_item(&self, item_id: &str) -> bool {
        self.target.item_id() == Some(item_id) && self.overlay.is_some()
    }

    /// Whether it creates, changes or fills one of these Vaults itself.
    pub(crate) fn changes_the_vault(&self, vault_id: &str) -> bool {
        self.target.item_id().is_none() && self.vault_id() == vault_id
    }

    pub(crate) fn changes_a_vault(&self, vaults: &[crate::VaultAccess]) -> bool {
        let mut vaults = vaults.iter();
        vaults.any(|vault| self.changes_the_vault(&vault.vault_id))
    }

    pub(crate) fn vault_id(&self) -> &str {
        self.target.vault_id()
    }

    /// The identity that hosts follow. It stays when the work is sealed again.
    pub(crate) fn given_id(&self) -> &str {
        self.accepted_as.as_ref().unwrap_or(&self.operation_id)
    }

    /// Everything that a host may still ask about by its identity.
    pub(crate) fn answers_for(&self, given_id: &str) -> bool {
        self.given_id() == given_id || self.stands_for.iter().any(|id| id == given_id)
    }

    /// Whether the person stars the Item with this, if it is about that.
    pub(crate) fn favorite(&self) -> Option<bool> {
        if self.kind != OperationKind::SetItemFavorite {
            return None;
        }
        let body: crate::server_contract::FavoriteBody =
            serde_json::from_slice(&self.request.body).ok()?;
        Some(body.favorite)
    }

    /// Whether the person wrote something that exists nowhere else when this is refused.
    pub(crate) fn has_content(&self) -> bool {
        !self.came_from.is_empty()
            || matches!(
                self.kind,
                OperationKind::CreateItem | OperationKind::UpdateItem | OperationKind::ImportItems
            )
    }

    /// Every Vault this is about: its own, and each one that its content comes from.
    pub(crate) fn vault_ids(&self) -> Vec<String> {
        let mut vault_ids = vec![self.vault_id().to_owned()];
        vault_ids.extend(self.came_from.iter().cloned());
        if self.kind == OperationKind::MoveItem {
            let body = serde_json::from_slice::<crate::server_contract::MoveItemBody>;
            vault_ids.extend(body(&self.request.body).map(|body| body.source_vault_id));
        }
        vault_ids
    }

    /// The Vault that this creates, as its owner gets it from the Server.
    pub(crate) fn created_vault(&self) -> Option<AuthorityVaultRecord> {
        if self.kind != OperationKind::CreateVault {
            return None;
        }
        let body: serde_json::Value = serde_json::from_slice(&self.request.body).ok()?;
        let text = |name: &str| body[name].as_str().map(str::to_owned);
        Some(AuthorityVaultRecord {
            id: self.vault_id().to_owned(),
            name: text("name")?,
            vault_type: match text("vaultType")?.as_str() {
                "team" => AuthorityVaultType::Team,
                _ => AuthorityVaultType::Personal,
            },
            icon: text("icon"),
            image_url: None,
            short_form: text("shortForm"),
            color: serde_json::from_value(body["color"].clone()).ok(),
            encrypted_vault_key: text("encryptedVaultKey")?,
            role: AuthorityVaultRole::Owner,
            key_version: 1,
            key_rotation_due: false,
            members: Vec::new(),
            former_members: Vec::new(),
            offered_key: None,
        })
    }

    /// The Items of an Import, which has no overlays while it waits.
    pub(crate) fn imported(&self) -> Option<ImportRequestBody> {
        (self.kind == OperationKind::ImportItems)
            .then(|| serde_json::from_slice(&self.request.body).ok())
            .flatten()
    }

    /// How many Items an Import has. It is asked for with every change of a large one, so it only counts.
    pub(crate) fn imported_count(&self) -> Option<u16> {
        #[derive(Deserialize)]
        struct Counted {
            items: Vec<serde::de::IgnoredAny>,
        }
        if self.kind != OperationKind::ImportItems {
            return None;
        }
        let body: Counted = serde_json::from_slice(&self.request.body).ok()?;
        u16::try_from(body.items.len()).ok()
    }
}
