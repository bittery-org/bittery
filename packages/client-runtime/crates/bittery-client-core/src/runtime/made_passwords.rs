//! The passwords that Bittery made lately. Whoever sets one on a website and is locked out before it is
//! saved finds it here again, and the Item that waits for it says so.
//!
//! They are on this Device only, sealed under the master unlock key like every other note. A new master
//! password makes them unreadable, and then the list starts again empty.
use super::vault_key::VaultKeyMaterial;
use super::*;
use crate::{protocol::MadePassword, websites, PublicItemDraft, SecretString};
use bittery_crypto_core::{decrypt_with_aad, encrypt_with_aad, AadContext};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const MOST: usize = 20;
const DAYS_30_MS: u64 = 30 * 24 * 60 * 60 * 1_000;
/// More than any recipe makes, and little enough to store.
const LONGEST: usize = 1_000;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Note {
    password: SecretString,
    /// When somebody used or copied it.
    at: u64,
    website: Option<String>,
    waits: Option<Waits>,
}

/// The website may have the password already, and the Item has another one.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Waits {
    item_id: String,
    /// The hash of what the Item had then. Once that is gone, nothing waits any more.
    instead: String,
}

/// `None` for an Item that is not here or has no password to change.
fn password_of(session: &Session, item_id: &str) -> Option<String> {
    let shown = session.shown();
    let item = shown.items.iter().find(|item| item.item_id == item_id)?;
    let PublicItemDraft::Login(login) = &item.data else {
        return None;
    };
    let password = login.password.as_deref().unwrap_or_default();
    Some(hex::encode(Sha256::digest(password)))
}

fn scope_of(state: &AccountState) -> AadContext {
    AadContext {
        vault_id: String::new(),
        entity_id: state.account_id.as_str().into(),
        entity_type: "made_passwords".into(),
        version: 1,
        user_id: state.user_id.clone(),
    }
}

/// The newest first, without what is too old. Another setting of the clock keeps them longer.
fn open(state: &AccountState, keys: &VaultKeyMaterial, now: u64) -> Vec<Note> {
    let notes = state.made_passwords.as_ref().and_then(|sealed| {
        let sealed = serde_json::from_str(sealed).ok()?;
        let key = keys.master_unlock_key.as_slice();
        let notes = decrypt_with_aad(&sealed, key, &scope_of(state)).ok()?;
        serde_json::from_str::<Vec<Note>>(&Zeroizing::new(notes)).ok()
    });
    let mut notes = notes.unwrap_or_default();
    notes.retain(|note| now.saturating_sub(note.at) < DAYS_30_MS);
    notes
}

fn seal(state: &AccountState, keys: &VaultKeyMaterial, notes: &[Note]) -> Option<String> {
    let notes = Zeroizing::new(serde_json::to_string(notes).ok()?);
    let key = keys.master_unlock_key.as_slice();
    let sealed = encrypt_with_aad(&notes, key, &scope_of(state)).ok()?;
    serde_json::to_string(&sealed).ok()
}

impl Runtime {
    /// For one that somebody takes along. The others were only tried. `waits_for` is the Item that it is
    /// meant for, and without it nothing waits, also not any more.
    pub(super) async fn note_made_password(
        &self,
        session: &Session,
        password: SecretString,
        address: Option<&str>,
        waits_for: Option<String>,
    ) -> Result<RuntimeResponse, RuntimeError> {
        if password.is_empty() || password.len() > LONGEST {
            return Err(startup_invariant("this is no made password"));
        }
        let now = self.clock.now_ms()?;
        // The website is enough, and what stands behind it can say more than anybody wants to keep.
        let website = address.and_then(|address| {
            let page = websites::page(address);
            // In a form it stands as somebody wrote it.
            let page = page.or_else(|| websites::page(&format!("https://{}", address.trim())));
            page.map(|page| websites::website(&page))
        });
        let waits = waits_for.and_then(|item_id| {
            let instead = password_of(session, &item_id)?;
            Some(Waits { item_id, instead })
        });
        self.change_account(&session.scope, |state| {
            let mut notes = open(state, &session.keys, now);
            let same = notes.iter().position(|note| *note.password == *password);
            let known = same.map(|at| notes.remove(at));
            // An Item waits for the last one that was made for it.
            if let Some(waits) = &waits {
                let is_same = |note: &Waits| note.item_id == waits.item_id;
                for note in &mut notes {
                    note.waits.take_if(|waits| is_same(waits));
                }
            }
            let known = known.and_then(|note| note.website);
            let note = Note {
                password: password.clone(),
                at: now,
                website: website.clone().or(known),
                waits: waits.clone(),
            };
            notes.insert(0, note);
            // Whoever changes many passwords in one go must not lose the first of them.
            let is_waiting = |waits: &Waits| {
                password_of(session, &waits.item_id).is_none_or(|now| now == waits.instead)
            };
            let mut others = 0;
            notes.retain(|note| {
                note.waits.as_ref().is_some_and(is_waiting) || {
                    others += 1;
                    others <= MOST
                }
            });
            let sealed = seal(state, &session.keys, &notes);
            state.made_passwords =
                Some(sealed.ok_or_else(|| startup_invariant("a note was not sealed"))?);
            Ok(())
        })
        .await?;
        Ok(RuntimeResponse::Noted)
    }

    pub(super) fn made_passwords(
        &self,
        session: &Session,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let state = self.require_snapshot(&session.scope.account_id)?;
        let notes = open(&state, &session.keys, self.clock.now_ms()?);
        let passwords = notes.into_iter().filter_map(|note| {
            let waits = note.waits.filter(|waits| {
                let now = password_of(session, &waits.item_id);
                now.as_ref() == Some(&waits.instead)
            });
            // Nobody can say of the others whether they belong into a Vault that Travel mode hides.
            if state.is_travelling() && waits.is_none() {
                return None;
            }
            Some((note.password, note.at, note.website, waits))
        });
        let passwords = passwords.map(|(password, at, website, waits)| {
            Ok(MadePassword {
                password,
                used_at: super::create::rfc3339(at)?,
                website,
                waits_for: waits.map(|waits| waits.item_id),
            })
        });
        let passwords = passwords.collect::<Result<_, RuntimeError>>()?;
        Ok(RuntimeResponse::MadePasswords { passwords })
    }
}
