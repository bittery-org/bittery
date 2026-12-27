//! The passwords that Bittery made lately. Whoever sets one on a website and is locked out before it is
//! saved finds it here again, and the Item that waits for it says so.
//!
//! They are on this Device only, see `sealed_notes`.
use super::vault_key::VaultKeyMaterial;
use super::*;
use crate::{protocol::MadePassword, websites, PublicItemDraft, SecretString};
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

const KIND: &str = "made_passwords";

/// The newest first, without what is too old. Another setting of the clock keeps them longer.
fn open(state: &AccountState, keys: &VaultKeyMaterial, now: u64) -> Vec<Note> {
    let mut notes: Vec<Note> = sealed_notes::open(state, keys, KIND, state.made_passwords.as_ref());
    notes.retain(|note| now.saturating_sub(note.at) < DAYS_30_MS);
    notes
}

pub(super) fn made_here(
    state: &AccountState,
    session: &Session,
    now: u64,
    origin: &str,
    password: &str,
) -> bool {
    open(state, &session.keys, now)
        .iter()
        .any(|note| note.website.as_deref() == Some(origin) && *note.password == *password)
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
            return Err(RuntimeError::invariant("this is no made password"));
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
            state.made_passwords = Some(sealed_notes::seal(state, &session.keys, KIND, &notes)?);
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
        let passwords = notes.into_iter().map(|note| {
            let waits = note.waits.filter(|waits| {
                let now = password_of(session, &waits.item_id);
                now.as_ref() == Some(&waits.instead)
            });
            Ok(MadePassword {
                password: note.password,
                used_at: super::create::rfc3339(note.at)?,
                website: note.website,
                waits_for: waits.map(|waits| waits.item_id),
            })
        });
        let passwords = passwords.collect::<Result<_, RuntimeError>>()?;
        Ok(RuntimeResponse::MadePasswords { passwords })
    }
}
