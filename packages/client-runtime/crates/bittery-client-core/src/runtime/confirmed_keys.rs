//! Which Vault keys this Device trusts.
//!
//! Nobody can check the first key a Device gets for a Vault. Every later one has to be confirmed
//! before anything is sealed or shared under it, because a Member's wrapped key comes from the Server
//! as it is. An owner's wrapped key is authenticated and names its version. A Member's has to open
//! Items this Device already had, to the same content. A refresh compares them, because only then
//! both are here. Without that proof the person decides.
//!
//! The person's own Vault has a key that they wrapped themselves. Another one needs their word or the same
//! proof, also when it is the first (`AuthorityVaultRecord::has_a_foreign_key`).
//!
//! `vault_key::sealing_key` is the one place that asks for the result.
use super::item_content::{open_sealed_item, SealedItem};
use super::vault_key::{outdated_here, unwrap_vault_key, VaultKeyMaterial};
use super::*;
use crate::account_keys::is_owner_vault_key;
use crate::replica::{AuthorityItemRecord, AuthorityVaultRecord};

/// Trusts the fetched keys that prove themselves. Runs before the fetched rows replace the old ones.
///
/// Without the keys of an unlocked Account nothing can be compared. Then a Vault with another key
/// keeps its old rows, and the answer is that a refresh is still needed after the unlock.
pub(super) fn confirm_keys(
    state: &mut AccountState,
    vaults: &mut [AuthorityVaultRecord],
    items: &mut Vec<AuthorityItemRecord>,
    material: Option<&VaultKeyMaterial>,
) -> bool {
    let mut waits_for_unlock = false;
    for vault in vaults {
        let known = state.known_keys.get(&vault.id);
        if known.is_none_or(|known| known.key_id == vault.key_id()) {
            continue;
        }
        if let Some(material) = material {
            if proves_itself(state, vault, items, material) {
                state.trust_key(vault);
            }
            continue;
        }
        waits_for_unlock = true;
        if let Some(stored) = state.vault(&vault.id) {
            let stored_items = state.items.values().map(Arc::as_ref);
            items.retain(|item| item.vault_id != vault.id);
            items.extend(
                stored_items
                    .filter(|item| item.vault_id == vault.id)
                    .cloned(),
            );
            *vault = stored.clone();
        }
    }
    waits_for_unlock
}

/// Remembers the trusted keys themselves, as soon as they can be opened.
pub(super) fn note_opened_keys(state: &mut AccountState, material: Option<&VaultKeyMaterial>) {
    let Some(material) = material else { return };
    for vault in state.keys_without_digest() {
        if let Ok(key) = unwrap_vault_key(&vault, &state.user_id, material) {
            state.note_key_digest(&vault.id, &key);
        }
    }
}

fn proves_itself(
    state: &AccountState,
    fetched: &AuthorityVaultRecord,
    items: &[AuthorityItemRecord],
    material: &VaultKeyMaterial,
) -> bool {
    let open = |vault| unwrap_vault_key(vault, &state.user_id, material);
    let Ok(new) = open(fetched) else {
        return false;
    };
    if is_owner_vault_key(&fetched.encrypted_vault_key) {
        return state.takes_own_key(&fetched.id, fetched.key_version, &new);
    }
    let stored = state.vault(&fetched.id);
    let Some(stored) = stored.filter(|stored| state.is_key_confirmed(stored)) else {
        return false;
    };
    open(stored).is_ok_and(|old| {
        *old == *new
            || (fetched.key_version > stored.key_version
                && opens_the_same_items(state, items, &fetched.id, &old, &new))
    })
}

/// Whether the new key says the same as the old one about the Items that this Device had. One
/// difference is a refusal. An Item that is gone or was edited says nothing, so enough others have to
/// agree: at least half of all, and never only one.
fn opens_the_same_items(
    state: &AccountState,
    items: &[AuthorityItemRecord],
    vault_id: &str,
    old: &[u8],
    new: &[u8],
) -> bool {
    let fetched = items.iter().filter(|item| item.vault_id == vault_id);
    let fetched: HashMap<_, _> = fetched.map(|item| (item.id.as_str(), item)).collect();
    let (mut had, mut same) = (0, 0);
    for before in state
        .items
        .values()
        .filter(|item| item.vault_id == vault_id)
    {
        had += 1;
        let Some(now) = fetched
            .get(before.id.as_str())
            .filter(|now| now.encryption_version == before.encryption_version)
        else {
            continue;
        };
        let Ok(content) = open_sealed_item(old, &SealedItem::from_authority(before)) else {
            continue;
        };
        match open_sealed_item(new, &SealedItem::from_authority(now)) {
            Ok(current) if current == content => same += 1,
            _ => return false,
        }
    }
    let known = state.known_keys.get(vault_id);
    let had = known.map_or(had, |known| known.item_count.max(had));
    same >= 2 && same * 2 >= had
}

impl Runtime {
    /// The person asked whoever manages the Vault. This confirms the key they were shown, and work
    /// that waited for it goes on.
    pub(super) async fn confirm_vault_key(
        &self,
        account_id: AccountId,
        vault_id: String,
        key_id: String,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let _storage = self.storage_of(&account_id).await?;
        let session = self.session(&account_id)?;
        self.change_account(&session.scope, |state| {
            let vault = state.vault(&vault_id).cloned();
            let vault = vault.filter(|vault| vault.key_id() == key_id);
            state.confirm_key(&vault.ok_or_else(outdated_here)?);
            self.seal_waiting_work_again(state, Some(&session.keys));
            Ok(())
        })
        .await?;
        self.wake_workers();
        Ok(RuntimeResponse::VaultKeyConfirmed {
            account_id,
            vault_id,
        })
    }

    /// The person looked at who is in the Vault. Whoever came into it since has to be shown first.
    pub(super) async fn confirm_vault_members(
        &self,
        account_id: AccountId,
        vault_id: String,
        user_ids: Vec<String>,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let _storage = self.storage_of(&account_id).await?;
        let session = self.session(&account_id)?;
        self.change_account(&session.scope, |state| {
            let vault = state.vault(&vault_id).ok_or_else(outdated_here)?;
            let members = vault.members.iter().map(|member| &member.user_id);
            let members: Vec<_> = members.cloned().collect();
            let is_shown =
                |id: &String| state.is_member_confirmed(&vault_id, id) || user_ids.contains(id);
            if !members.iter().all(is_shown) {
                return Err(super::rotation::members_changed());
            }
            state.confirm_members(&vault_id, members);
            Ok(())
        })
        .await?;
        Ok(RuntimeResponse::VaultMembersConfirmed {
            account_id,
            vault_id,
        })
    }
}
