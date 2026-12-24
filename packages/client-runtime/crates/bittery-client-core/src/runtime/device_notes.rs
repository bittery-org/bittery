//! What is noted on this Device only: when this person used an Item or a Vault, which passwords they
//! ticked off that somebody else could see, and which ones are in a data leak.
//!
//! One record for each Vault, sealed under the master unlock key. So a Vault that goes takes its
//! record along, also while the Account is locked, and nothing here ever needs the Server. A record
//! that does not open belongs to replaced credentials and starts again empty.
use super::changes::AccountScope;
use super::create::rfc3339;
use super::vault_key::VaultKeyMaterial;
use super::*;
use crate::{replica::DeviceNotesRecord, LastUsed};
use bittery_crypto_core::{decrypt_with_aad, encrypt_with_aad, AadContext};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

/// About one Vault. The times of use are in milliseconds.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Notes {
    opened: Option<u64>,
    items: BTreeMap<String, u64>,
    /// By Item: the password is taken care of for everybody who lost access until then.
    handled: BTreeMap<String, String>,
    leaks: BTreeMap<String, LeakAnswer>,
}

/// What the service said about the password of an Item.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct LeakAnswer {
    /// The hash of that password. Another one has no answer yet.
    pub(super) password: String,
    pub(super) at: u64,
    pub(super) is_leaked: bool,
}

fn scope_of(state: &AccountState, vault_id: &str) -> AadContext {
    AadContext {
        vault_id: vault_id.to_owned(),
        entity_id: vault_id.to_owned(),
        entity_type: "device_notes".into(),
        version: 1,
        user_id: state.user_id.clone(),
    }
}

fn open(state: &AccountState, keys: &VaultKeyMaterial, vault_id: &str) -> Notes {
    let record = state.device_notes.get(vault_id);
    let notes = record.and_then(|record| {
        let sealed = serde_json::from_str(&record.sealed).ok()?;
        let key = keys.master_unlock_key.as_slice();
        let notes = decrypt_with_aad(&sealed, key, &scope_of(state, vault_id)).ok()?;
        serde_json::from_str(&Zeroizing::new(notes)).ok()
    });
    notes.unwrap_or_default()
}

fn change(
    state: &mut AccountState,
    keys: &VaultKeyMaterial,
    vault_id: &str,
    change: impl FnOnce(&mut Notes),
) -> Option<()> {
    let mut notes = open(state, keys, vault_id);
    change(&mut notes);
    // Whatever is gone for good needs no time any more.
    let is_here = |item_id: &str| {
        state.items.contains_key(item_id) || state.waiting_change_of(item_id).is_some()
    };
    notes.items.retain(|item_id, _| is_here(item_id));
    notes.handled.retain(|item_id, _| is_here(item_id));
    notes.leaks.retain(|item_id, _| is_here(item_id));
    if notes.opened.is_none()
        && notes.items.is_empty()
        && notes.handled.is_empty()
        && notes.leaks.is_empty()
    {
        state.device_notes.remove(vault_id);
        return Some(());
    }
    let notes = Zeroizing::new(serde_json::to_string(&notes).ok()?);
    let key = keys.master_unlock_key.as_slice();
    let sealed = encrypt_with_aad(&notes, key, &scope_of(state, vault_id)).ok()?;
    let sealed = serde_json::to_string(&sealed).ok()?;
    let record = DeviceNotesRecord {
        vault_id: vault_id.to_owned(),
        sealed,
    };
    state
        .device_notes
        .insert(vault_id.to_owned(), Arc::new(record));
    Some(())
}

/// What was noted about an Item goes with it into another Vault.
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
    let mut before = open(state, keys, &source);
    let (used, handled) = (before.items.remove(item_id), before.handled.remove(item_id));
    let leak = before.leaks.remove(item_id);
    if used.is_none() && handled.is_none() && leak.is_none() {
        return;
    }
    change(state, keys, &source, |notes| {
        notes.items.remove(item_id);
        notes.handled.remove(item_id);
        notes.leaks.remove(item_id);
    });
    change(state, keys, target_vault_id, |notes| {
        notes
            .items
            .extend(used.map(|used| (item_id.to_owned(), used)));
        let handled = handled.map(|until| (item_id.to_owned(), until));
        notes.handled.extend(handled);
        let leak = leak.map(|answer| (item_id.to_owned(), answer));
        notes.leaks.extend(leak);
    });
}

/// The opened records, each beside what it was opened from. A Session keeps them and nobody else.
#[derive(Default)]
pub(super) struct OpenedNotes(BTreeMap<String, (Arc<DeviceNotesRecord>, Notes)>);

impl OpenedNotes {
    /// Opens what is not the same as before.
    pub(super) fn follow(mut self, state: &AccountState, keys: &VaultKeyMaterial) -> Self {
        let record = |(vault_id, record): (&String, &Arc<DeviceNotesRecord>)| {
            let known = self.0.remove(vault_id);
            let known = known.filter(|(opened_from, _)| Arc::ptr_eq(opened_from, record));
            let opened = known.unwrap_or_else(|| (record.clone(), open(state, keys, vault_id)));
            (vault_id.clone(), opened)
        };
        Self(state.device_notes.iter().map(record).collect())
    }

    pub(super) fn of_item(&self, item_id: &str) -> Option<u64> {
        let times = self
            .0
            .values()
            .filter_map(|(_, lines)| lines.items.get(item_id));
        times.max().copied()
    }

    /// Only about what is shown. An Item may be in a Vault by now that nobody may see here.
    pub(super) fn last_used(&self, shown: &[ItemProjection]) -> LastUsed {
        let mut items: BTreeMap<&str, u64> = BTreeMap::new();
        let mut vaults: BTreeMap<&str, u64> = BTreeMap::new();
        for (vault_id, (_, notes)) in &self.0 {
            vaults.extend(notes.opened.map(|opened| (vault_id.as_str(), opened)));
            for (item_id, used) in &notes.items {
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

/// Vault, Item and the answer about its password.
pub(super) type NewLeakAnswer = (String, String, LeakAnswer);

pub(super) fn note_leaks(state: &mut AccountState, keys: &VaultKeyMaterial, new: &[NewLeakAnswer]) {
    let mut by_vault: BTreeMap<&str, Vec<_>> = BTreeMap::new();
    for (vault_id, item_id, answer) in new {
        let answers = by_vault.entry(vault_id).or_default();
        answers.push((item_id.clone(), answer.clone()));
    }
    for (vault_id, answers) in by_vault {
        if state.vault(vault_id).is_some() {
            change(state, keys, vault_id, |notes| notes.leaks.extend(answers));
        }
    }
}

pub(super) fn forget_leaks(state: &mut AccountState, keys: &VaultKeyMaterial) {
    for vault_id in state.device_notes.keys().cloned().collect::<Vec<_>>() {
        change(state, keys, &vault_id, |notes| notes.leaks.clear());
    }
}

/// Which passwords are ticked off, and for everybody who lost access until when.
#[derive(Default)]
pub(super) struct Handled<'a>(BTreeMap<&'a str, OffsetDateTime>);

impl Handled<'_> {
    pub(super) fn covers(&self, item_id: &str, ended: OffsetDateTime) -> bool {
        self.0.get(item_id).is_some_and(|until| *until >= ended)
    }
}

impl OpenedNotes {
    /// What is known about this password. The answer about an earlier one says nothing.
    pub(super) fn leak_answer(
        &self,
        vault_id: &str,
        item_id: &str,
        password: &str,
    ) -> Option<&LeakAnswer> {
        let (_, notes) = self.0.get(vault_id)?;
        let answer = notes.leaks.get(item_id)?;
        (answer.password == password).then_some(answer)
    }

    pub(super) fn handled(&self) -> Handled<'_> {
        let notes = self.0.values().flat_map(|(_, notes)| &notes.handled);
        let handled = notes.filter_map(|(item_id, until)| {
            Some((
                item_id.as_str(),
                OffsetDateTime::parse(until, &Rfc3339).ok()?,
            ))
        });
        Handled(handled.collect())
    }
}

impl Runtime {
    /// Whoever loses access later has seen the password as it is then, so this says nothing about them.
    pub(super) async fn note_password_handled(
        &self,
        account_id: AccountId,
        item_id: &str,
        is_handled: bool,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.note(&account_id, |state, _| {
            let item = state.current_item(item_id)?.0;
            let until = former_members::last_ending(state)?.format(&Rfc3339).ok()?;
            let note = move |notes: &mut Notes| {
                if is_handled {
                    notes.handled.insert(item.id, until);
                } else {
                    notes.handled.remove(&item.id);
                }
            };
            Some((item.vault_id, Box::new(note)))
        })
        .await
    }

    pub(super) async fn note_item_used(
        &self,
        account_id: AccountId,
        item_id: &str,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.note(&account_id, |state, now| {
            let item = state.current_item(item_id)?.0;
            let note = move |notes: &mut Notes| {
                notes.items.insert(item.id, now);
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
        self.note(&account_id, |_, now| {
            let note = move |notes: &mut Notes| notes.opened = Some(now);
            Some((vault_id.to_owned(), Box::new(note)))
        })
        .await
    }

    async fn note(
        &self,
        account_id: &AccountId,
        mut note: impl FnMut(&AccountState, u64) -> Option<(String, Box<dyn FnOnce(&mut Notes)>)>,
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
        Ok(RuntimeResponse::Noted)
    }
}
