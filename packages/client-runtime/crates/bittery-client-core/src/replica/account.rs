//! One Account as this Device stores it: what the Server last sent, and what waits to be sent.
use super::work::OperationRecord;
use crate::{
    account_keys::is_owner_vault_key, platform_storage::VerifiedTravelModePolicy,
    protocol::Incarnation, AccountId, RuntimeError, RuntimeErrorCode,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, sync::Arc};

/// Rows are shared, so a copy of a large Account is cheap and an unchanged row is recognised.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AccountState {
    pub account_id: AccountId,
    pub user_id: String,
    pub incarnation: Incarnation,
    /// Raised by every change that is stored.
    pub revision: u64,
    /// Raised by every Lock, so a tab that missed one can no longer write.
    pub lock_epoch: u64,
    pub failure: Option<RuntimeErrorCode>,
    /// Up to which change of the Server the Vaults and Items are complete.
    pub cursor: SyncCursor,
    /// The Vaults and Items have to be fetched again as a whole. They stay usable until then.
    pub needs_refresh: bool,
    /// Unknown until the Server named it once.
    pub travel_policy: Option<VerifiedTravelModePolicy>,
    /// Unsent changes that could not be read any more, until the person has seen the notice.
    pub lost_changes: u32,
    /// The key this Device trusts for each Vault it ever had. An entry outlives its Vault, so a
    /// Vault that comes back is compared with what it was.
    pub known_keys: BTreeMap<String, KnownKey>,
    pub vaults: BTreeMap<String, Arc<AuthorityVaultRecord>>,
    pub items: BTreeMap<String, Arc<AuthorityItemRecord>>,
    pub operations: BTreeMap<String, Arc<OperationRecord>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum SyncCursor {
    #[default]
    Cold,
    CapturedEmpty,
    CapturedValue {
        id: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum AuthorityVaultType {
    Personal,
    Team,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum AuthorityVaultRole {
    Owner,
    Admin,
    Member,
    ReadOnly,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum AuthorityItemCategory {
    Login,
    SecureNote,
    CreditCard,
    Identity,
    Totp,
}

impl From<crate::server_contract::ItemCategory> for AuthorityItemCategory {
    fn from(category: crate::server_contract::ItemCategory) -> Self {
        use crate::server_contract::ItemCategory;
        match category {
            ItemCategory::Login => Self::Login,
            ItemCategory::SecureNote => Self::SecureNote,
            ItemCategory::CreditCard => Self::CreditCard,
            ItemCategory::Identity => Self::Identity,
            ItemCategory::Totp => Self::Totp,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AuthorityVaultRecord {
    pub id: String,
    pub name: String,
    pub vault_type: AuthorityVaultType,
    pub icon: Option<String>,
    pub image_url: Option<String>,
    pub encrypted_vault_key: String,
    pub role: AuthorityVaultRole,
    pub key_version: i32,
    pub key_rotation_due: bool,
}

impl AuthorityVaultRecord {
    /// Tells one wrapped key from another. It opens nothing.
    pub(crate) fn key_id(&self) -> String {
        hex::encode(Sha256::digest(&self.encrypted_vault_key))
    }
}

/// The first key this Device got for a Vault, or the last replacement that it confirmed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct KnownKey {
    pub key_version: i32,
    pub key_id: String,
    /// The most Items the Vault had here since this key is trusted. Items that went away still count
    /// when a replacement is compared.
    pub item_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AuthorityAttachmentRecord {
    pub id: String,
    pub item_id: String,
    pub vault_id: String,
    /// The Vault the file was uploaded in. Its content stays encrypted for that Vault.
    pub blob_vault_id: String,
    pub storage_key: String,
    pub encrypted_name: String,
    pub encryption_iv: String,
    pub encryption_algorithm: String,
    pub encrypted_attachment_key: String,
    pub attachment_key_iv: String,
    pub attachment_key_algorithm: String,
    pub encrypted_content_type: String,
    pub encrypted_content_type_iv: String,
    pub envelope_version: i32,
    pub file_size: i32,
    pub uploaded_by: String,
    pub created_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AuthorityItemRecord {
    pub id: String,
    pub vault_id: String,
    pub category: AuthorityItemCategory,
    pub favorite: bool,
    pub encrypted_data: String,
    pub encryption_iv: String,
    pub encryption_algorithm: String,
    pub version: i32,
    pub encryption_version: i32,
    pub encrypted_by_user_id: String,
    pub last_modified_by: String,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub attachments: Vec<AuthorityAttachmentRecord>,
}

impl AccountState {
    pub(crate) fn new(account_id: AccountId, user_id: String, incarnation: Incarnation) -> Self {
        Self {
            account_id,
            user_id,
            incarnation,
            revision: 0,
            lock_epoch: 0,
            failure: None,
            cursor: SyncCursor::Cold,
            needs_refresh: true,
            travel_policy: None,
            lost_changes: 0,
            known_keys: BTreeMap::new(),
            vaults: BTreeMap::new(),
            items: BTreeMap::new(),
            operations: BTreeMap::new(),
        }
    }

    pub(crate) fn vault(&self, vault_id: &str) -> Option<&AuthorityVaultRecord> {
        self.vaults.get(vault_id).map(Arc::as_ref)
    }

    pub(crate) fn item(&self, item_id: &str) -> Option<&AuthorityItemRecord> {
        self.items.get(item_id).map(Arc::as_ref)
    }

    pub(crate) fn operation(&self, operation_id: &str) -> Option<&OperationRecord> {
        self.operations.get(operation_id).map(Arc::as_ref)
    }

    /// The work that will still be sent.
    pub(crate) fn waiting(&self) -> impl Iterator<Item = &Arc<OperationRecord>> {
        let operations = self.operations.values();
        operations.filter(|operation| operation.rejected.is_none())
    }

    /// The change of an Item that the Server has not answered yet.
    pub(crate) fn waiting_change_of(&self, item_id: &str) -> Option<&Arc<OperationRecord>> {
        self.waiting()
            .find(|operation| operation.target.item_id() == Some(item_id))
    }

    pub(crate) fn hidden_vault_ids(&self) -> &[String] {
        match &self.travel_policy {
            Some(policy) if policy.enabled => &policy.hidden_vault_ids,
            _ => &[],
        }
    }

    /// Whether Travel mode hides any Vault of this work. Then nothing of it may be shown.
    pub(crate) fn is_hidden(&self, operation: &OperationRecord) -> bool {
        let hidden = self.hidden_vault_ids();
        !hidden.is_empty() && operation.vault_ids().iter().any(|id| hidden.contains(id))
    }

    pub(crate) fn require_vault_accepting_work(&self, vault_id: &str) -> Result<(), RuntimeError> {
        if self.waiting().any(|operation| {
            operation.kind == super::OperationKind::DeleteVault && operation.vault_id() == vault_id
        }) {
            return Err(RuntimeError::new(
                RuntimeErrorCode::AccessDenied,
                "Vault deletion is pending",
            ));
        }
        Ok(())
    }

    /// Whether something may be sealed or shared under the key of this Vault: it is the one this
    /// Device trusts, or a wrapped key of the person's own. Nobody else can make one of those, and it
    /// names its version, so opening it is the rest of the proof.
    pub(crate) fn is_key_confirmed(&self, vault: &AuthorityVaultRecord) -> bool {
        self.known_keys.get(&vault.id).is_some_and(|known| {
            known.key_id == vault.key_id()
                || (is_owner_vault_key(&vault.encrypted_vault_key)
                    && vault.key_version >= known.key_version)
        })
    }

    /// From now on this is the key that this Device trusts for the Vault.
    pub(crate) fn trust_key(&mut self, vault: &AuthorityVaultRecord) {
        self.known_keys.remove(&vault.id);
        self.remember(vault);
    }

    /// Trusts the first key of a Vault, and counts its Items.
    fn remember(&mut self, vault: &AuthorityVaultRecord) {
        let items = self.items.values();
        let item_count = items.filter(|item| item.vault_id == vault.id).count();
        let known = self.known_keys.entry(vault.id.clone());
        let known = known.or_insert_with(|| KnownKey {
            key_version: vault.key_version,
            key_id: vault.key_id(),
            item_count,
        });
        known.item_count = known.item_count.max(item_count);
    }

    /// Takes responsibility for a change. An Item has at most one that waits.
    pub(crate) fn accept(&mut self, operation: OperationRecord) -> Result<(), RuntimeError> {
        self.require_vault_accepting_work(operation.vault_id())?;
        if let Some(item_id) = operation.target.item_id() {
            if self.waiting_change_of(item_id).is_some() {
                return Err(invariant("another change of this Item waits to be sent"));
            }
        }
        if let Some(vault) = operation.created_vault() {
            // Its key was made here, whatever the Server says about the Vault later.
            self.remember(&vault);
        }
        self.operations
            .insert(operation.operation_id.clone(), Arc::new(operation));
        Ok(())
    }

    /// Changes work that still waits. It may be gone, because another tab got its answer.
    pub(crate) fn change_waiting(
        &mut self,
        operation_id: &str,
        change: impl FnOnce(&mut OperationRecord),
    ) -> bool {
        let operation = self.operations.get_mut(operation_id);
        match operation.filter(|operation| operation.rejected.is_none()) {
            Some(operation) => {
                change(Arc::make_mut(operation));
                true
            }
            None => false,
        }
    }

    /// Stores an Item that the Server just sent, unless a newer one is here or its Vault is not.
    pub(crate) fn put_item(&mut self, item: AuthorityItemRecord) {
        let is_older = self
            .item(&item.id)
            .is_some_and(|stored| stored.version > item.version);
        let Some(vault) = self.vaults.get(&item.vault_id).filter(|_| !is_older) else {
            return;
        };
        let vault = Arc::clone(vault);
        if self.items.insert(item.id.clone(), Arc::new(item)).is_none() {
            self.remember(&vault);
        }
    }

    /// Replaces everything that came from the Server at once, and leaves the waiting work alone.
    pub(crate) fn replace_cache(
        &mut self,
        vaults: Vec<AuthorityVaultRecord>,
        items: Vec<AuthorityItemRecord>,
        cursor: SyncCursor,
    ) {
        self.vaults = shared(vaults, &self.vaults, |vault| &vault.id);
        self.items = shared(items, &self.items, |item| &item.id);
        self.items
            .retain(|_, item| self.vaults.contains_key(&item.vault_id));
        for vault in self.vaults.values().cloned().collect::<Vec<_>>() {
            self.remember(&vault);
        }
        self.cursor = cursor;
        self.needs_refresh = false;
    }

    /// Stores the Travel policy and removes in the same step what it hides, with every key that
    /// opens it. Encrypted work of a hidden Vault stays and is still sent.
    pub(crate) fn apply_travel_policy(&mut self, policy: VerifiedTravelModePolicy) {
        let was_hidden = self.hidden_vault_ids().to_vec();
        self.travel_policy = Some(policy);
        let hidden = self.hidden_vault_ids().to_vec();
        self.vaults.retain(|id, _| !hidden.contains(id));
        self.items
            .retain(|_, item| !hidden.contains(&item.vault_id));
        for operation in self.operations.values_mut() {
            if operation.sealed_under.is_some()
                && hidden.iter().any(|id| id == operation.vault_id())
            {
                Arc::make_mut(operation).sealed_under = None;
            }
        }
        if was_hidden.iter().any(|id| !hidden.contains(id)) {
            self.needs_refresh = true;
        }
    }
}

/// Keeps the row that is here already when the Server sent the same one again.
fn shared<T: PartialEq>(
    rows: Vec<T>,
    stored: &BTreeMap<String, Arc<T>>,
    id: impl Fn(&T) -> &String,
) -> BTreeMap<String, Arc<T>> {
    let keep = |row: T| {
        let id = id(&row).clone();
        let row = match stored.get(&id) {
            Some(same) if **same == row => Arc::clone(same),
            _ => Arc::new(row),
        };
        (id, row)
    };
    rows.into_iter().map(keep).collect()
}

pub(super) fn invariant(message: impl Into<String>) -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::InvariantViolation, message)
}
