//! When this person used an Item or a Vault, on this Device only.
//!
//! One record for each Vault, sealed under the master unlock key. So a Vault that goes takes its
//! record along, also while the Account is locked, and nothing here ever needs the Server. A record
//! that does not open belongs to replaced credentials and starts again empty.
use super::changes::AccountScope;
use super::create::rfc3339;
use super::vault_key::VaultKeyMaterial;
use super::*;
use crate::{replica::LastUsedRecord, LastUsed};
use bittery_crypto_core::{decrypt_with_aad, encrypt_with_aad, AadContext};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The times of one Vault, in milliseconds.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Lines {
    opened: Option<u64>,
    items: BTreeMap<String, u64>,
}

fn scope_of(state: &AccountState, vault_id: &str) -> AadContext {
    AadContext {
        vault_id: vault_id.to_owned(),
        entity_id: vault_id.to_owned(),
        entity_type: "last_used".into(),
        version: 1,
        user_id: state.user_id.clone(),
    }
}

fn open(state: &AccountState, keys: &VaultKeyMaterial, vault_id: &str) -> Lines {
    let record = state.last_used.get(vault_id);
    let lines = record.and_then(|record| {
        let sealed = serde_json::from_str(&record.sealed).ok()?;
        let key = keys.master_unlock_key.as_slice();
        let lines = decrypt_with_aad(&sealed, key, &scope_of(state, vault_id)).ok()?;
        serde_json::from_str(&Zeroizing::new(lines)).ok()
    });
    lines.unwrap_or_default()
}

fn change(
    state: &mut AccountState,
    keys: &VaultKeyMaterial,
    vault_id: &str,
    change: impl FnOnce(&mut Lines),
) -> Option<()> {
    let mut lines = open(state, keys, vault_id);
    change(&mut lines);
    // Whatever is gone for good needs no time any more.
    let is_here = |item_id: &str| {
        state.items.contains_key(item_id) || state.waiting_change_of(item_id).is_some()
    };
    lines.items.retain(|item_id, _| is_here(item_id));
    if lines.opened.is_none() && lines.items.is_empty() {
        state.last_used.remove(vault_id);
        return Some(());
    }
    let lines = Zeroizing::new(serde_json::to_string(&lines).ok()?);
    let key = keys.master_unlock_key.as_slice();
    let sealed = encrypt_with_aad(&lines, key, &scope_of(state, vault_id)).ok()?;
    let sealed = serde_json::to_string(&sealed).ok()?;
    let record = LastUsedRecord {
        vault_id: vault_id.to_owned(),
        sealed,
    };
    state
        .last_used
        .insert(vault_id.to_owned(), Arc::new(record));
    Some(())
}

/// The time of an Item goes with it into another Vault.
pub(super) fn follow_item(
    state: &mut AccountState,
    keys: &VaultKeyMaterial,
    item_id: &str,
    target_vault_id: &str,
) {
    let source = state.current_item(item_id).map(|(item, _)| item.vault_id);
    let Some(source) = source.filter(|source| source != target_vault_id) else {
        return;
    };
    let Some(used) = open(state, keys, &source).items.remove(item_id) else {
        return;
    };
    change(state, keys, &source, |lines| {
        lines.items.remove(item_id);
    });
    change(state, keys, target_vault_id, |lines| {
        lines.items.insert(item_id.to_owned(), used);
    });
}

/// The opened records, each beside what it was opened from. A Session keeps them and nobody else.
#[derive(Default)]
pub(super) struct UsedLines(BTreeMap<String, (Arc<LastUsedRecord>, Lines)>);

impl UsedLines {
    /// Opens what is not the same as before.
    pub(super) fn follow(mut self, state: &AccountState, keys: &VaultKeyMaterial) -> Self {
        let record = |(vault_id, record): (&String, &Arc<LastUsedRecord>)| {
            let known = self.0.remove(vault_id);
            let known = known.filter(|(opened_from, _)| Arc::ptr_eq(opened_from, record));
            let opened = known.unwrap_or_else(|| (record.clone(), open(state, keys, vault_id)));
            (vault_id.clone(), opened)
        };
        Self(state.last_used.iter().map(record).collect())
    }

    pub(super) fn of_item(&self, item_id: &str) -> Option<u64> {
        let times = self
            .0
            .values()
            .filter_map(|(_, lines)| lines.items.get(item_id));
        times.max().copied()
    }

    /// Only about what is shown. An Item may be in a Vault by now that nobody may see here.
    pub(super) fn of(&self, shown: &[ItemProjection]) -> LastUsed {
        let mut items: BTreeMap<&str, u64> = BTreeMap::new();
        let mut vaults: BTreeMap<&str, u64> = BTreeMap::new();
        for (vault_id, (_, lines)) in &self.0 {
            vaults.extend(lines.opened.map(|opened| (vault_id.as_str(), opened)));
            for (item_id, used) in &lines.items {
                let newest = items.entry(item_id).or_default();
                *newest = (*newest).max(*used);
            }
        }
        let is_shown = |item: &&ItemProjection| item.unsaved.is_none();
        let shown: BTreeMap<_, _> = shown
            .iter()
            .filter(is_shown)
            .map(|item| (item.item_id.as_str(), item.vault_id.as_str()))
            .collect();
        items.retain(|item_id, _| shown.contains_key(item_id));
        for (item_id, used) in &items {
            let newest = vaults.entry(shown[item_id]).or_default();
            *newest = (*newest).max(*used);
        }
        let spelled = |times: BTreeMap<&str, u64>| {
            let times = times.into_iter();
            times
                .filter_map(|(id, used)| Some((id.to_owned(), rfc3339(used).ok()?)))
                .collect()
        };
        LastUsed {
            items: spelled(items),
            vaults: spelled(vaults),
        }
    }
}

impl Runtime {
    pub(super) async fn note_item_used(
        &self,
        account_id: AccountId,
        item_id: &str,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.note_use(&account_id, |state, now| {
            let item = state.current_item(item_id)?.0;
            let note = move |lines: &mut Lines| {
                lines.items.insert(item.id, now);
            };
            Some((item.vault_id, Box::new(note)))
        })
        .await
    }

    pub(super) async fn note_vault_opened(
        &self,
        account_id: AccountId,
        vault_id: &str,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.note_use(&account_id, |_, now| {
            let note = move |lines: &mut Lines| lines.opened = Some(now);
            Some((vault_id.to_owned(), Box::new(note)))
        })
        .await
    }

    async fn note_use(
        &self,
        account_id: &AccountId,
        mut note: impl FnMut(&AccountState, u64) -> Option<(String, Box<dyn FnOnce(&mut Lines)>)>,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let session = self.session(account_id)?;
        let now = self.clock.now_ms()?;
        let scope: AccountScope = session.scope.clone();
        self.change_account(&scope, |state| {
            // Somebody may have used what is gone by now. That is no reason for an error.
            if let Some((vault_id, note)) = note(state, now) {
                if state.vault(&vault_id).is_some() {
                    change(state, &session.keys, &vault_id, note);
                }
            }
            Ok(())
        })
        .await?;
        Ok(RuntimeResponse::UseNoted)
    }
}
