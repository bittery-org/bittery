//! One Account as this Device stores it: what the Server last sent, and what waits to be sent.
use super::work::{AppliedOperation, OperationKind, OperationRecord, RejectionCode, SealedUnder};
use crate::{
    account_keys::is_owner_vault_key, known_keys::KnownBefore, protocol::Incarnation,
    server_contract::VaultColor, AccountId, RuntimeError, RuntimeErrorCode,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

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
    /// The person signed out, or had to. What opens the Account goes after this is stored, and a start finishes
    /// that if it was interrupted. The next sign-in takes it back.
    pub is_signed_out: bool,
    /// Which private key the last unlock got. Another one means new credentials, and whoever still
    /// works with the old ones has to lock.
    pub opened_with: Option<String>,
    /// Up to which change of the Server the Vaults and Items are complete.
    pub cursor: SyncCursor,
    /// The Vaults and Items have to be fetched again as a whole. They stay usable until then.
    pub needs_refresh: bool,
    /// Items and Vaults that are newer here than at the cursor, because this Device has changed them itself. The log
    /// still has to name them. If it says that there is nothing new, the Server was restored from a backup that is
    /// older than the change, and only a refresh finds out what it has lost.
    pub unread: BTreeSet<String>,
    /// Unknown until the Server named it once.
    pub travel_policy: Option<TravelPolicy>,
    /// When nothing was missing here. A few minutes old at most while the Server answers.
    pub complete_at_ms: Option<u64>,
    /// Unsent changes that could not be read any more, until the person has seen the notice.
    pub lost_changes: u32,
    /// The last answers of the Server, for every tab that waits for one.
    pub applied: Vec<AppliedOperation>,
    /// The key this Device trusts for each Vault it ever had. An entry outlives its Vault, so a
    /// Vault that comes back is compared with what it was.
    pub known_keys: BTreeMap<String, KnownKey>,
    /// Who else belongs in each Vault, as far as the person has said so on this Device: they gave them
    /// access, or were shown them. The list of Members comes from the Server, so a new key goes to nobody else.
    pub known_members: BTreeMap<String, BTreeSet<String>>,
    /// The person agreed on this Device that Core asks a service about leaked passwords.
    pub checks_leaks: bool,
    /// The person wants no icons of websites on this Device.
    pub hides_website_icons: bool,
    /// The passwords that Bittery made lately, sealed under the master unlock key.
    pub made_passwords: Option<String>,
    /// Where nobody wants to be asked whether to save a login, sealed the same way.
    pub quiet_websites: Option<String>,
    /// The fields that somebody showed at a page, sealed the same way.
    pub shown_forms: Option<String>,
    /// Which servers get a Login by itself, sealed the same way.
    pub server_sign_ins: Option<String>,
    /// By Vault, so that a Vault that goes takes its part along, also while the Account is locked.
    pub device_notes: BTreeMap<String, Arc<DeviceNotesRecord>>,
    pub vaults: BTreeMap<String, Arc<AuthorityVaultRecord>>,
    /// The Vaults that were made here and that the Server has not confirmed yet. They are not stored: each one
    /// is what its `CreateVault` says, see `with_new_vaults`.
    pub new_vaults: BTreeMap<String, Arc<AuthorityVaultRecord>>,
    pub items: BTreeMap<String, Arc<AuthorityItemRecord>>,
    pub operations: BTreeMap<String, Arc<OperationRecord>>,
}

/// What Travel mode leaves on the Devices of this person.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum TravelPolicy {
    Off,
    /// Nothing of any other Vault may be here, also not of one that somebody shares later.
    Only(BTreeSet<String>),
}

impl From<crate::server_contract::TravelModeResponse> for TravelPolicy {
    fn from(answer: crate::server_contract::TravelModeResponse) -> Self {
        if answer.enabled {
            Self::Only(answer.staying_vault_ids.into_iter().collect())
        } else {
            Self::Off
        }
    }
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
    pub short_form: Option<String>,
    pub color: Option<VaultColor>,
    pub encrypted_vault_key: String,
    pub role: AuthorityVaultRole,
    pub key_version: i32,
    pub key_rotation_due: bool,
    /// Everybody who can open it, in the order they joined. Empty until the Server has named them.
    pub members: Vec<VaultMember>,
    /// Who lost access to it, for those who manage it. Everybody else gets nobody.
    pub former_members: Vec<FormerMemberRecord>,
    /// Another key that the Server names, until the person says yes to it or it proves itself. The Vault keeps
    /// the key and the Items that it had, because whoever made up a key can make up Items for it too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offered_key: Option<OfferedKey>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct OfferedKey {
    pub key_version: i32,
    pub encrypted_vault_key: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct FormerMemberRecord {
    pub user_id: String,
    /// The name at the time when the access ended.
    pub name: String,
    pub access_ended_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct VaultMember {
    pub user_id: String,
    pub name: String,
    pub email: String,
    pub role: AuthorityVaultRole,
}

const COLORS: [VaultColor; 8] = [
    VaultColor::Teal,
    VaultColor::Blue,
    VaultColor::Green,
    VaultColor::Ochre,
    VaultColor::Orange,
    VaultColor::Red,
    VaultColor::Pink,
    VaultColor::Gray,
];

impl AuthorityVaultRecord {
    /// Everybody sees the same one, also when nobody has chosen any.
    pub(crate) fn shown_color(&self) -> VaultColor {
        self.color.unwrap_or(COLORS[0])
    }

    /// Tells one wrapped key from another. It opens nothing.
    pub(crate) fn key_id(&self) -> String {
        key_id(&self.encrypted_vault_key)
    }

    /// Whether this is the person's own Vault with a key that somebody else has wrapped. What the person
    /// makes is wrapped under their own master unlock key. So this is right only if they took the Vault over
    /// from an owner who left, or if somebody who manages it with them replaced the key.
    pub(crate) fn has_a_foreign_key(&self, user_id: &str) -> bool {
        let mut members = self.members.iter();
        let belongs_to_another = self.vault_type == AuthorityVaultType::Team
            && members.any(|it| it.user_id != user_id && it.role == AuthorityVaultRole::Owner);
        !belongs_to_another && !is_owner_vault_key(&self.encrypted_vault_key)
    }

    /// The wrapped key that the Server has for it, and its version.
    fn key_at_the_server(&self) -> (&str, i32) {
        match &self.offered_key {
            Some(offered) => (&offered.encrypted_vault_key, offered.key_version),
            None => (&self.encrypted_vault_key, self.key_version),
        }
    }

    /// The Vault with the key that the person is asked about.
    pub(crate) fn as_offered(&self) -> Self {
        let (encrypted_vault_key, key_version) = self.key_at_the_server();
        Self {
            encrypted_vault_key: encrypted_vault_key.to_owned(),
            key_version,
            offered_key: None,
            ..self.clone()
        }
    }

    /// What the Server says about the Vault, under the key that it has here.
    pub(crate) fn with_the_key_of(self, here: &Self, offered_key: Option<OfferedKey>) -> Self {
        Self {
            encrypted_vault_key: here.encrypted_vault_key.clone(),
            key_version: here.key_version,
            offered_key,
            ..self
        }
    }
}

fn key_id(encrypted_vault_key: &str) -> String {
    hex::encode(Sha256::digest(encrypted_vault_key))
}

/// A Vault key has 256 random bits, so nobody finds it from this.
fn key_digest(vault_key: &[u8]) -> String {
    let labelled = Sha256::new_with_prefix(b"bittery-known-vault-key-v1\0");
    hex::encode(labelled.chain_update(vault_key).finalize())
}

/// The first key this Device got for a Vault, or the last replacement that it confirmed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct KnownKey {
    pub key_version: i32,
    pub key_id: String,
    /// Tells one key from another whatever wraps it, because new credentials wrap the same key again. `None`
    /// until the key was opened here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_digest: Option<String>,
    /// The trust does not rest on the Server alone: the person made this key, said yes to it, or it opened
    /// the same Items as such a key.
    #[serde(default)]
    pub is_vouched_for: bool,
    /// The most Items the Vault had here since this key is trusted. Items that went away still count when a
    /// replacement is compared. `None` once Travel mode has hidden the Vault: the number is deleted then, and
    /// counting again would let a few Items speak for all.
    pub item_count: Option<usize>,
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
    /// Starred by this person. Nobody else sees it, and it is no change of the Item.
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
    /// A Move begins it again.
    pub in_vault_since: String,
    pub deleted_at: Option<String>,
    pub attachments: Vec<AuthorityAttachmentRecord>,
}

impl AuthorityItemRecord {
    /// The Server counts the versions as it likes. The content is bound to its own one, so an old content is
    /// still an old one under a new number.
    pub(crate) fn is_older_than(&self, version: i32, encryption_version: i32) -> bool {
        self.version < version || self.encryption_version < encryption_version
    }

    /// Another content under the numbers that `encrypted_data` had. Under the same key an honest Server never has that,
    /// because it takes one change of a version and refuses the others.
    pub(crate) fn is_another_under(
        &self,
        version: i32,
        encryption_version: i32,
        encrypted_data: &str,
    ) -> bool {
        self.version == version
            && self.encryption_version == encryption_version
            && self.encrypted_data != encrypted_data
    }

    /// This Item with what the Server says about it now, apart from the content. That is sealed under a key that
    /// nobody has confirmed.
    pub(crate) fn with_the_marks_of(&self, now: &Self) -> Self {
        let mut item = self.clone();
        item.favorite = now.favorite;
        item.deleted_at.clone_from(&now.deleted_at);
        let is_there = |id: &String| now.attachments.iter().any(|file| file.id == *id);
        item.attachments.retain(|file| is_there(&file.id));
        // The next change names the version that it builds on. It must not build on one that nobody saw here.
        if now.encryption_version == self.encryption_version && now.version > self.version {
            item.version = now.version;
            item.updated_at.clone_from(&now.updated_at);
            item.last_modified_by.clone_from(&now.last_modified_by);
        }
        item
    }
}

/// What this person noted about a Vault and its Items on this Device, sealed under the master unlock
/// key. It is never sent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct DeviceNotesRecord {
    pub vault_id: String,
    pub sealed: String,
}

impl AccountState {
    pub(crate) fn new(account_id: AccountId, user_id: String, incarnation: Incarnation) -> Self {
        Self {
            account_id,
            user_id,
            incarnation,
            revision: 0,
            lock_epoch: 0,
            is_signed_out: false,
            opened_with: None,
            cursor: SyncCursor::Cold,
            needs_refresh: true,
            unread: BTreeSet::new(),
            travel_policy: None,
            complete_at_ms: None,
            lost_changes: 0,
            applied: Vec::new(),
            known_keys: BTreeMap::new(),
            known_members: BTreeMap::new(),
            checks_leaks: false,
            hides_website_icons: false,
            made_passwords: None,
            quiet_websites: None,
            shown_forms: None,
            server_sign_ins: None,
            device_notes: BTreeMap::new(),
            vaults: BTreeMap::new(),
            new_vaults: BTreeMap::new(),
            items: BTreeMap::new(),
            operations: BTreeMap::new(),
        }
    }

    /// A Vault as the person sees it, also one that the Server has not confirmed yet.
    pub(crate) fn vault(&self, vault_id: &str) -> Option<&AuthorityVaultRecord> {
        let vault = self.vaults.get(vault_id);
        vault
            .or_else(|| self.new_vaults.get(vault_id))
            .map(Arc::as_ref)
    }

    /// Everything about a new Vault was made here, so it can be used before the Server has it.
    pub(crate) fn with_new_vaults(mut self) -> Self {
        let created = self.waiting().filter_map(|work| work.created_vault());
        let created = created.filter(|vault| !self.vaults.contains_key(&vault.id));
        let created = created.map(|vault| (vault.id.clone(), Arc::new(vault)));
        self.new_vaults = created.collect();
        self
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

    /// The last change of an Item that the Server has not answered yet. A star is none.
    pub(crate) fn waiting_change_of(&self, item_id: &str) -> Option<&Arc<OperationRecord>> {
        self.waiting()
            .filter(|operation| operation.changes_item(item_id))
            .max_by_key(|operation| operation.position)
    }

    /// The stars that wait to be sent. The last one of an Item counts.
    pub(crate) fn waiting_favorites(&self) -> BTreeMap<&str, bool> {
        let stars = self.waiting().filter_map(|work| {
            let item_id = work.target.item_id()?;
            Some((work.position, item_id, work.favorite()?))
        });
        let mut stars: Vec<_> = stars.collect();
        stars.sort_unstable();
        let stars = stars.into_iter();
        stars
            .map(|(_, item_id, favorite)| (item_id, favorite))
            .collect()
    }

    /// An Item as the person sees it: what the Server confirmed, with every change on top that waits.
    /// The next change builds on this. The key is that of the content, when the Vault has a newer one.
    pub(crate) fn current_item(
        &self,
        item_id: &str,
    ) -> Option<(AuthorityItemRecord, Option<SealedUnder>)> {
        let Some(change) = self.waiting_change_of(item_id) else {
            return Some((self.item(item_id)?.clone(), None));
        };
        let item = self.item_after(change)?;
        Some((item, change.sealed_under.clone()))
    }

    /// The Item as this change leaves it. `None` when it is gone then.
    fn item_after(&self, change: &OperationRecord) -> Option<AuthorityItemRecord> {
        let item_id = change.target.item_id()?;
        let overlay = change.overlay.as_ref()?;
        if overlay.permanently_deleted {
            return None;
        }
        Some(AuthorityItemRecord {
            id: item_id.to_owned(),
            vault_id: change.vault_id().to_owned(),
            category: overlay.category.clone(),
            favorite: self.item(item_id).is_some_and(|item| item.favorite),
            encrypted_data: overlay.encrypted_data.clone(),
            encryption_iv: overlay.encryption_iv.clone(),
            encryption_algorithm: overlay.encryption_algorithm.clone(),
            version: overlay.version,
            encryption_version: overlay.encryption_version,
            encrypted_by_user_id: overlay.encrypted_by_user_id.clone(),
            last_modified_by: self.user_id.clone(),
            created_at: overlay.created_at.clone(),
            updated_at: overlay.updated_at.clone(),
            in_vault_since: overlay.created_at.clone(),
            deleted_at: overlay.deleted_at.clone(),
            attachments: overlay.attachments.clone(),
        })
    }

    /// The Server will never take this change. Whatever the person did to the same Item afterwards
    /// builds on it, so it ends as well. One row stays, with the content as the person saw it last.
    pub(crate) fn refuse(&mut self, operation_id: &str, code: RejectionCode) {
        let refused = self.waiting().find(|it| it.operation_id == operation_id);
        let Some(refused) = refused.cloned() else {
            return;
        };
        if refused.kind == OperationKind::CreateVault {
            let vault_id = refused.vault_id().to_owned();
            self.change_waiting(operation_id, |work| work.rejected = Some(code));
            return self.refuse_everything_for(&vault_id);
        }
        if refused.favorite().is_some() {
            // The Item or its Vault is gone for this person, so there is nothing to decide about.
            self.operations.remove(operation_id);
            return;
        }
        let item_id = refused.target.item_id();
        // An Item that was never created has no stars. Otherwise they do not build on its content.
        let ends_stars = refused.kind == OperationKind::CreateItem;
        let mut later: Vec<_> = self
            .waiting()
            .filter(|it| it.position > refused.position)
            .filter(|it| ends_stars || it.favorite().is_none())
            .filter(|it| item_id.is_some() && it.target.item_id() == item_id)
            .cloned()
            .collect();
        later.sort_by_key(|it| it.position);
        let last_content = later.iter().rfind(|it| it.has_content());
        let mut kept = OperationRecord::clone(last_content.unwrap_or(&refused));
        let before = later.iter().chain([&refused]);
        let before = before.filter(|it| it.position < kept.position);
        let mut left: Vec<_> = before.flat_map(|it| it.vault_ids()).collect();
        left.retain(|vault_id| vault_id != kept.vault_id());
        kept.came_from.extend(left);
        for ended in later.iter().chain([&refused]) {
            self.operations.remove(&ended.operation_id);
            if ended.operation_id != kept.operation_id {
                kept.stands_for.push(ended.given_id().to_owned());
            }
        }
        kept.superseded = false;
        kept.rejected = Some(code);
        self.operations
            .insert(kept.operation_id.clone(), Arc::new(kept));
    }

    /// This Vault was never created. What somebody put into it has nowhere to go, so the person decides about
    /// that as well, and nothing of it is sent.
    fn refuse_everything_for(&mut self, vault_id: &str) {
        let names_it = |work: &OperationRecord| work.vault_ids().iter().any(|id| id == vault_id);
        let ends = self.waiting().filter(|work| names_it(work));
        let mut ends: Vec<_> = ends.cloned().collect();
        ends.sort_by_key(|work| work.position);
        for work in ends {
            match work.kind {
                OperationKind::UpdateVault | OperationKind::DeleteVault => {
                    self.operations.remove(&work.operation_id);
                }
                _ => self.refuse(&work.operation_id, RejectionCode::VaultNotCreated),
            }
        }
        // Now everything that names it is refused, some of it already with another new Vault.
        for work in self.operations.values_mut() {
            if work.kind == OperationKind::CreateVault || !names_it(work) {
                continue;
            }
            let work = Arc::make_mut(work);
            if work.vault_id() == vault_id {
                work.rejected = Some(RejectionCode::VaultNotCreated);
                continue;
            }
            // An Item that had left it again did not come from anywhere. What the person wrote about it is like
            // any other refused change of the Vault where it was going.
            work.came_from.retain(|id| id != vault_id);
            let item_id = work.target.item_id();
            work.kind = match item_id.is_some_and(|id| self.items.contains_key(id)) {
                true => OperationKind::UpdateItem,
                false => OperationKind::CreateItem,
            };
            work.rejected = Some(RejectionCode::Refused);
        }
    }

    /// Whether the Vault of this work is a new one that the Server does not have: it waits to be created, or it
    /// was refused and the person has not decided yet about it or what is in it.
    fn is_for_a_vault_only_here(work: &OperationRecord) -> bool {
        work.kind == OperationKind::CreateVault
            || work.rejected == Some(RejectionCode::VaultNotCreated)
    }

    pub(crate) fn has_vaults_only_here(&self) -> bool {
        let mut works = self.operations.values();
        works.any(|work| {
            Self::is_for_a_vault_only_here(work) && !self.vaults.contains_key(work.vault_id())
        })
    }

    /// Whether an earlier change has to arrive at the Server first. Changes of one Item, and those of a
    /// Vault and what is in it or leaves it, keep their order. A new Vault comes before everything in it.
    pub(crate) fn waits_for_another(&self, operation: &OperationRecord) -> bool {
        let concerns_a_vault = |operation: &OperationRecord| {
            matches!(
                operation.kind,
                OperationKind::CreateVault
                    | OperationKind::UpdateVault
                    | OperationKind::DeleteVault
            )
        };
        let share_a_vault = |one: &OperationRecord, other: &OperationRecord| {
            let of_the_other = other.vault_ids();
            one.vault_ids().iter().any(|id| of_the_other.contains(id))
        };
        self.waiting().any(|earlier| {
            !earlier.applied
                && earlier.position < operation.position
                && match (earlier.target.item_id(), operation.target.item_id()) {
                    (Some(earlier), Some(item)) if earlier == item => true,
                    _ => {
                        (concerns_a_vault(earlier) || concerns_a_vault(operation))
                            && share_a_vault(earlier, operation)
                    }
                }
        })
    }

    /// The Server applied this work. Whoever waits for it finds the answer here.
    pub(crate) fn end_applied(&mut self, operation_id: &str) {
        const KEPT_ANSWERS: usize = 100;
        let Some(operation) = self.operations.remove(operation_id) else {
            return;
        };
        self.keep_own_content(&operation);
        self.applied.push(AppliedOperation {
            given_id: operation.given_id().to_owned(),
            kind: operation.kind,
            imported_count: operation.imported_count(),
        });
        let surplus = self.applied.len().saturating_sub(KEPT_ANSWERS);
        self.applied.drain(..surplus);
    }

    /// The Server has this content under a key that nobody has confirmed. The person wrote it, and here it is
    /// under the key that the Vault still has.
    fn keep_own_content(&mut self, operation: &OperationRecord) {
        let key_version = operation.sealed_under.as_ref().map(|key| key.key_version);
        let vault = self.vaults.get(operation.vault_id());
        let waits = vault.is_some_and(|vault| {
            vault.offered_key.is_some() && key_version == Some(vault.key_version)
        });
        if let Some(item) = self.item_after(operation).filter(|_| waits) {
            self.items.insert(item.id.clone(), Arc::new(item));
        }
    }

    pub(crate) fn is_travelling(&self) -> bool {
        matches!(self.travel_policy, Some(TravelPolicy::Only(_)))
    }

    /// Whether anything of this Vault may be here. A Vault that the person creates on the way stays, also
    /// before the Server knows it, and if the Server refuses it, until the person has decided.
    pub(crate) fn stays(&self, vault_id: &str) -> bool {
        let Some(TravelPolicy::Only(staying)) = &self.travel_policy else {
            return true;
        };
        let mut works = self.operations.values();
        staying.contains(vault_id)
            || works.any(|work| work.vault_id() == vault_id && Self::is_for_a_vault_only_here(work))
    }

    /// Refused changes, until the person has decided about them. A Vault that does not stay has none.
    pub(crate) fn unsaved(&self) -> impl Iterator<Item = &Arc<OperationRecord>> {
        let operations = self.operations.values();
        operations.filter(|operation| operation.rejected.is_some() && !self.is_hidden(operation))
    }

    /// Whether this waits for the person: its Vault has a new key that nobody has confirmed. It is sent
    /// by itself once somebody does. Until then it can be saved somewhere else or let go.
    pub(crate) fn waits_for_a_key(&self, operation: &OperationRecord) -> bool {
        let vault = self.vault(operation.vault_id());
        operation.superseded
            && operation.rejected.is_none()
            && !self.is_hidden(operation)
            && vault.is_some_and(|vault| !self.is_key_confirmed(vault))
    }

    /// Everything that is not saved until the person decides.
    pub(crate) fn undecided(&self) -> impl Iterator<Item = &Arc<OperationRecord>> {
        let waiting = self.waiting().filter(|work| self.waits_for_a_key(work));
        self.unsaved().chain(waiting)
    }

    /// Whether Travel mode hides any Vault of this work. Then nothing of it may be shown.
    pub(crate) fn is_hidden(&self, operation: &OperationRecord) -> bool {
        operation.vault_ids().iter().any(|id| !self.stays(id))
    }

    /// How many Items are in a Vault, and how many of it lie in the Trash. Also what waits to be sent and what
    /// does not open here.
    pub(crate) fn count_content(&self, vault_id: &str) -> (u32, u32) {
        // The last change of an Item says where it is.
        let mut changes: Vec<_> = self.waiting().collect();
        changes.sort_by_key(|change| change.position);
        let changes: BTreeMap<_, _> = changes
            .into_iter()
            .filter(|change| change.overlay.is_some())
            .filter_map(|change| Some((change.target.item_id()?, change)))
            .collect();
        let settled = self.items.values().filter(|item| item.vault_id == vault_id);
        let settled = settled
            .filter(|item| !changes.contains_key(item.id.as_str()))
            .map(|item| item.deleted_at.is_some());
        let changed = changes.values().filter(|it| it.vault_id() == vault_id);
        let changed = changed.filter_map(|change| {
            let overlay = change.overlay.as_ref()?;
            (!overlay.permanently_deleted).then_some(overlay.deleted_at.is_some())
        });
        // The Server takes an Import as a whole. So if one of its Items is known here, only the answer was lost, and
        // one that is not here is gone since. If another Device has brought that Item, this counts too few, and the
        // Server refuses. Too many would delete what nobody has seen.
        let is_known = |id: &str| self.items.contains_key(id) || changes.contains_key(id);
        let imports = self.waiting().filter(|it| it.vault_id() == vault_id);
        let imports = imports.filter_map(|it| Some(it.imported()?.items));
        let imported: usize = imports
            .filter(|items| !items.iter().any(|item| is_known(&item.item_id)))
            .map(|items| items.len())
            .sum();
        let (trashed, items): (Vec<_>, Vec<_>) =
            settled.chain(changed).partition(|is_trashed| *is_trashed);
        (
            u32::try_from(items.len() + imported).unwrap_or(u32::MAX),
            u32::try_from(trashed.len()).unwrap_or(u32::MAX),
        )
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
    /// Device trusts, or a newer wrapped key of the person's own. Nobody else can make one of those, and it
    /// names its version, so opening it is the rest of the proof. The same key in a new wrapping is trusted
    /// by the refresh that brings it, because only an opened key tells.
    ///
    /// In the person's own Vault it is not enough that a key was the first one: whose Vault it is, is only
    /// what the Server says at that moment.
    pub(crate) fn is_key_confirmed(&self, vault: &AuthorityVaultRecord) -> bool {
        vault.offered_key.is_none() && self.is_key_trusted(vault)
    }

    /// Whether the key that the Vault has here is confirmed, whatever the Server offers since then.
    pub(crate) fn is_key_trusted(&self, vault: &AuthorityVaultRecord) -> bool {
        self.known_keys.get(&vault.id).is_some_and(|known| {
            if known.key_id == vault.key_id() {
                known.is_vouched_for || !vault.has_a_foreign_key(&self.user_id)
            } else {
                is_owner_vault_key(&vault.encrypted_vault_key)
                    && vault.key_version > known.key_version
            }
        })
    }

    /// Whether Bittery may propose this Vault for something new. Its name and who is in it come from the Server,
    /// so the key has to rest on more than that, and the person has to know everybody who gets it.
    pub(crate) fn may_be_suggested(&self, vault: &AuthorityVaultRecord) -> bool {
        let known = self.known_keys.get(&vault.id);
        let mut members = vault.members.iter();
        known.is_some_and(|known| known.is_vouched_for)
            && self.is_key_confirmed(vault)
            && members.all(|member| self.is_member_confirmed(&vault.id, &member.user_id))
    }

    /// Whether the person has said on this Device that this User belongs in the Vault.
    pub(crate) fn is_member_confirmed(&self, vault_id: &str, user_id: &str) -> bool {
        let known = self.known_members.get(vault_id);
        user_id == self.user_id || known.is_some_and(|known| known.contains(user_id))
    }

    pub(crate) fn confirm_members(
        &mut self,
        vault_id: &str,
        user_ids: impl IntoIterator<Item = String>,
    ) {
        let known = self.known_members.entry(vault_id.to_owned());
        known.or_default().extend(user_ids);
    }

    /// The person took the access away, whatever the Server lists from now on.
    pub(crate) fn forget_member(&mut self, vault_id: &str, user_id: &str) {
        if let Some(known) = self.known_members.get_mut(vault_id) {
            known.remove(user_id);
        }
    }

    /// Whoever is not in a Vault any more is asked about again if they come back.
    fn forget_former_members(&mut self) {
        let vaults = &self.vaults;
        self.known_members.retain(|vault_id, known| {
            let members = vaults.get(vault_id).map(|vault| &vault.members);
            known.retain(|id| members.is_some_and(|all| all.iter().any(|it| it.user_id == *id)));
            !known.is_empty()
        });
    }

    /// The colour that the fewest Vaults have, those included that wait to be created.
    pub(crate) fn least_used_color(&self) -> VaultColor {
        let waiting = self.waiting().filter_map(|work| work.created_vault());
        let waiting = waiting.map(|vault| vault.shown_color());
        let used: Vec<_> = self
            .vaults
            .values()
            .map(|vault| vault.shown_color())
            .chain(waiting)
            .collect();
        let count = |color: &&VaultColor| used.iter().filter(|used| *used == *color).count();
        *COLORS.iter().min_by_key(count).expect("there are colours")
    }

    /// Which key this Device trusts for each Vault, without what changes with every new Item.
    pub(crate) fn trusted_keys(&self) -> impl Iterator<Item = (&String, i32, &String, bool)> {
        let known = self.known_keys.iter();
        known.map(|(vault_id, known)| {
            let is_vouched_for = known.is_vouched_for;
            (vault_id, known.key_version, &known.key_id, is_vouched_for)
        })
    }

    /// From now on this is the key that this Device trusts for the Vault, as much as the one before.
    pub(crate) fn trust_key(&mut self, vault: &AuthorityVaultRecord) {
        let before = self.known_keys.remove(&vault.id);
        self.remember(vault);
        let now = self.known_keys.get_mut(&vault.id);
        if let Some((before, now)) = before.zip(now) {
            now.is_vouched_for |= before.is_vouched_for;
            now.item_count = before.item_count.and(now.item_count);
        }
    }

    /// The person was asked about this key and said yes. What the Vault has with it counts from now on.
    pub(crate) fn confirm_key(&mut self, vault: &AuthorityVaultRecord) {
        self.known_keys.remove(&vault.id);
        self.remember(vault);
        let here = self.vaults.get(&vault.id);
        let is_to_come = here.is_some_and(|here| here.offered_key.is_some());
        let known = self.known_keys.get_mut(&vault.id);
        let known = known.expect("it was remembered just now");
        known.is_vouched_for = true;
        if is_to_come {
            known.item_count = Some(0);
            self.needs_refresh = true;
        }
    }

    /// A key that this person made or just opened with their own master unlock key. The Server cannot
    /// name another one for this Vault after that.
    pub(crate) fn remember_own_key(&mut self, vault_id: &str, key_version: i32, wrapped: &str) {
        let known = self.known_keys.entry(vault_id.to_owned());
        known.or_insert_with(|| KnownKey {
            key_version,
            key_id: key_id(wrapped),
            key_digest: None,
            is_vouched_for: true,
            item_count: Some(0),
        });
    }

    /// Whether a key that the person's own master unlock key opens may be the current one: nothing here is
    /// newer, and it is no other key under the number of the one that this Device trusts. The Server can
    /// still have such keys, from a replacement that never came to its end.
    pub(crate) fn takes_own_key(&self, vault_id: &str, key_version: i32, vault_key: &[u8]) -> bool {
        self.known_keys.get(vault_id).is_none_or(|known| {
            let digest = known.key_digest.as_ref();
            let is_the_same = || digest.is_none_or(|digest| *digest == key_digest(vault_key));
            key_version > known.key_version || key_version == known.key_version && is_the_same()
        })
    }

    /// The trusted key is wrapped under new credentials now. The caller has opened it and compared.
    pub(crate) fn note_new_wrapping(&mut self, vault_id: &str, key_version: i32, wrapped: &str) {
        let known = self.known_keys.get_mut(vault_id);
        if let Some(known) = known.filter(|known| known.key_version == key_version) {
            known.key_id = key_id(wrapped);
        }
    }

    /// This Device has replaced the key. Whatever the Server hands out from now on, nothing is sealed under
    /// an older one. The refresh that brings the new one follows.
    pub(crate) fn trust_new_key(
        &mut self,
        vault_id: &str,
        key_version: i32,
        wrapped: &str,
        vault_key: &[u8],
    ) {
        let Some(known) = self.known_keys.get_mut(vault_id) else {
            return;
        };
        // Somebody else may have replaced it once more since then.
        if known.key_version <= key_version {
            known.key_version = key_version;
            known.key_id = key_id(wrapped);
            known.key_digest = Some(key_digest(vault_key));
            known.is_vouched_for = true;
            self.needs_refresh = true;
        }
    }

    /// Whether the next refresh brings a key that is trusted already: this Device has replaced it a moment ago,
    /// or the person has just said yes to it.
    pub(crate) fn awaits_new_key(&self, vault: &AuthorityVaultRecord) -> bool {
        let known = self.known_keys.get(&vault.id);
        self.needs_refresh
            && known.is_some_and(|known| {
                known.key_version > vault.key_version || known.key_id == vault.as_offered().key_id()
            })
    }

    /// The Server said that the Account was deleted, and the person has signed in to it again. A recovery may
    /// have brought keys already, and an older one does not count.
    pub(crate) fn restore_known(&mut self, before: &KnownBefore) {
        for (vault_id, before) in &before.vault_keys {
            let known = self.known_keys.entry(vault_id.clone());
            let known = known.or_insert_with(|| before.clone());
            if known.key_version < before.key_version {
                known.clone_from(before);
            } else if known.key_version == before.key_version {
                known.key_digest.clone_from(&before.key_digest);
                known.item_count = before.item_count;
            }
        }
        self.known_members.clone_from(&before.members);
    }

    /// The trusted keys that nobody has opened here yet.
    pub(crate) fn keys_without_digest(&self) -> Vec<Arc<AuthorityVaultRecord>> {
        let vaults = self.vaults.values().filter(|vault| {
            let known = self.known_keys.get(&vault.id);
            known.is_some_and(|it| it.key_digest.is_none() && it.key_id == vault.key_id())
        });
        vaults.cloned().collect()
    }

    pub(crate) fn note_key_digest(&mut self, vault_id: &str, vault_key: &[u8]) {
        if let Some(known) = self.known_keys.get_mut(vault_id) {
            known.key_digest = Some(key_digest(vault_key));
        }
    }

    /// Trusts the first key of a Vault, and counts its Items.
    fn remember(&mut self, vault: &AuthorityVaultRecord) {
        let items = self.items.values();
        let item_count = items.filter(|item| item.vault_id == vault.id).count();
        let known = self.known_keys.entry(vault.id.clone());
        let known = known.or_insert_with(|| KnownKey {
            key_version: vault.key_version,
            key_id: vault.key_id(),
            key_digest: None,
            is_vouched_for: is_owner_vault_key(&vault.encrypted_vault_key),
            item_count: Some(item_count),
        });
        known.item_count = known.item_count.map(|most| most.max(item_count));
    }

    /// Takes responsibility for a change. Several of one Item arrive one after the other.
    pub(crate) fn accept(&mut self, mut operation: OperationRecord) -> Result<(), RuntimeError> {
        self.require_vault_accepting_work(operation.vault_id())?;
        let last = self.operations.values().map(|it| it.position).max();
        operation.position = last.unwrap_or(0) + 1;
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

    /// Stores an Item that the Server just sent, unless its Vault is not here. A Server that sends an
    /// older one than before has lost something, and the refresh deals with that.
    pub(crate) fn put_item(&mut self, item: AuthorityItemRecord) {
        if self.item(&item.id) == Some(&item) {
            // The same row stays the same object, so nobody opens it again.
            return;
        }
        let stored = self.item(&item.id);
        // Under a key that nobody has confirmed the same content looks different.
        let has_the_same_key = stored.is_some_and(|stored| {
            let vault = self.vaults.get(&item.vault_id);
            stored.vault_id == item.vault_id && vault.is_some_and(|it| it.offered_key.is_none())
        });
        let is_older = stored.is_some_and(|stored| {
            let (version, encryption_version) = (stored.version, stored.encryption_version);
            item.is_older_than(version, encryption_version)
                || has_the_same_key
                    && item.is_another_under(version, encryption_version, &stored.encrypted_data)
        });
        self.needs_refresh |= is_older;
        let Some(vault) = self.vaults.get(&item.vault_id).filter(|_| !is_older) else {
            return;
        };
        let vault = Arc::clone(vault);
        if vault.offered_key.is_some() {
            // Only what was in the Vault before is here until its key is confirmed.
            let stored = self.item(&item.id);
            let stored = stored.filter(|stored| stored.vault_id == item.vault_id);
            match stored.map(|stored| stored.with_the_marks_of(&item)) {
                Some(stored) => self.items.insert(item.id, Arc::new(stored)),
                None => self.items.remove(&item.id),
            };
            return;
        }
        if self.items.insert(item.id.clone(), Arc::new(item)).is_none() {
            self.remember(&vault);
        }
    }

    /// Whether these are the Vaults that are here, with the same keys. Then their Items fit as well.
    pub(crate) fn has_vaults(&self, vaults: &[AuthorityVaultRecord]) -> bool {
        let is_here = |vault: &AuthorityVaultRecord| {
            self.vault(&vault.id)
                .is_some_and(|here| here.key_at_the_server() == vault.key_at_the_server())
        };
        let mut staying = vaults.iter().filter(|vault| self.stays(&vault.id));
        staying.clone().count() == self.vaults.len() && staying.all(is_here)
    }

    pub(crate) fn replace_vaults(&mut self, mut vaults: Vec<AuthorityVaultRecord>) {
        vaults.retain(|vault| self.stays(&vault.id));
        let vaults = vaults.into_iter().map(|vault| {
            let here = self.vaults.get(&vault.id);
            match here.filter(|here| here.offered_key.is_some()) {
                Some(here) => vault.with_the_key_of(here, here.offered_key.clone()),
                None => vault,
            }
        });
        self.vaults = shared(vaults.collect(), &self.vaults, |vault| &vault.id);
        self.forget_former_members();
    }

    /// Replaces everything that came from the Server at once, and leaves the waiting work alone.
    pub(crate) fn replace_cache(
        &mut self,
        vaults: Vec<AuthorityVaultRecord>,
        items: Vec<AuthorityItemRecord>,
        cursor: SyncCursor,
    ) {
        self.vaults = shared(vaults, &self.vaults, |vault| &vault.id);
        self.forget_former_members();
        self.items = shared(items, &self.items, |item| &item.id);
        self.items
            .retain(|_, item| self.vaults.contains_key(&item.vault_id));
        let (vaults, new_vaults) = (&self.vaults, &self.new_vaults);
        self.device_notes.retain(|vault_id, _| {
            vaults.contains_key(vault_id) || new_vaults.contains_key(vault_id)
        });
        for vault in self.vaults.values().cloned().collect::<Vec<_>>() {
            self.remember(&vault);
        }
        self.cursor = cursor;
        self.needs_refresh = false;
    }

    /// Stores the Travel policy and removes in the same step whatever does not stay, with every key that
    /// opens it. Encrypted work of another Vault remains and is still sent. A refused change that only its
    /// own key opens goes as well, because nobody could ever read it again.
    pub(crate) fn apply_travel_policy(&mut self, policy: TravelPolicy) {
        self.needs_refresh |= match (&self.travel_policy, &policy) {
            (Some(TravelPolicy::Only(_)), TravelPolicy::Off) => true,
            (Some(TravelPolicy::Only(before)), TravelPolicy::Only(now)) => !now.is_subset(before),
            _ => false,
        };
        // Nobody can say of a made password whether it is for something that has to go. What is made on the
        // way belongs to what stays.
        let begins = match (&self.travel_policy, &policy) {
            (_, TravelPolicy::Off) => false,
            (Some(TravelPolicy::Only(before)), TravelPolicy::Only(now)) => !before.is_subset(now),
            _ => true,
        };
        if begins {
            self.made_passwords = None;
            self.quiet_websites = None;
            self.shown_forms = None;
            self.server_sign_ins = None;
        }
        self.travel_policy = Some(policy);
        if !self.is_travelling() {
            return;
        }
        let vaults = self.vaults.keys().chain(self.device_notes.keys());
        let vaults = vaults.chain(self.items.values().map(|item| &item.vault_id));
        let goes: BTreeSet<_> = vaults.filter(|id| !self.stays(id)).cloned().collect();
        let only_here = |work: &OperationRecord| {
            let sealed_under = work.sealed_under.as_ref();
            sealed_under.is_some_and(|key| {
                key.key_version == SealedUnder::A_KEY_OF_ITS_OWN
                    || !self.vaults.contains_key(work.vault_id())
            })
        };
        let lost = self.operations.values().filter(|work| {
            work.rejected.is_some() && !self.stays(work.vault_id()) && only_here(work)
        });
        let lost: Vec<_> = lost.map(|work| work.operation_id.clone()).collect();
        self.operations.retain(|id, _| !lost.contains(id));
        self.vaults.retain(|id, _| !goes.contains(id));
        self.forget_former_members();
        self.device_notes.retain(|id, _| !goes.contains(id));
        self.items.retain(|_, item| !goes.contains(&item.vault_id));
        let away = self.known_keys.keys().filter(|id| !self.stays(id));
        for id in away.cloned().collect::<Vec<_>>() {
            // The key is enough to compare a Vault that comes back. If it has another one then, the person is asked.
            let known = self.known_keys.get_mut(&id);
            known.expect("it was listed just now").item_count = None;
        }
        let hidden = self
            .operations
            .values()
            .filter(|work| !self.stays(work.vault_id()));
        let hidden: Vec<_> = hidden.map(|work| work.operation_id.clone()).collect();
        for id in hidden {
            let work = self
                .operations
                .get_mut(&id)
                .expect("it was listed just now");
            if work.sealed_under.is_some() {
                Arc::make_mut(work).sealed_under = None;
            }
        }
    }

    /// What a Sign out leaves of an Account: its name, the settings of this Device, which Vault keys it
    /// trusts, and the IDs of whom it knows in them. After the next sign-in everything is fetched again.
    pub(crate) fn forget_everything(&mut self) {
        self.is_signed_out = true;
        self.made_passwords = None;
        self.quiet_websites = None;
        self.shown_forms = None;
        self.server_sign_ins = None;
        self.device_notes.clear();
        self.vaults.clear();
        self.items.clear();
        self.operations.clear();
        self.applied.clear();
        self.unread.clear();
        self.lost_changes = 0;
        self.complete_at_ms = None;
        self.cursor = SyncCursor::Cold;
        self.needs_refresh = true;
    }
}

impl AccountState {
    /// Another tab may have changed one row. All others stay the objects that they are here.
    pub(super) fn sharing_with(mut self, held: &Self) -> Self {
        fn keep<T: PartialEq>(
            rows: &mut BTreeMap<String, Arc<T>>,
            held: &BTreeMap<String, Arc<T>>,
        ) {
            for (id, row) in rows {
                if let Some(same) = held.get(id).filter(|same| *same == row) {
                    *row = Arc::clone(same);
                }
            }
        }
        keep(&mut self.items, &held.items);
        keep(&mut self.operations, &held.operations);
        self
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
