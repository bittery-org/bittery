//! Which passwords are in a known data leak.
//!
//! This Device asks Have I Been Pwned itself. It sends the first five characters of a SHA-1 and nothing
//! else: no name, no cookie, no key. The service answers with every leaked password that begins like
//! that, and Core compares the rest. The Server of the Account never hears of it, because it knows whose
//! passwords these are. Nothing is sent before the person has turned the check on for this Device.
use super::device_notes::{LeakAnswer, OpenedNotes};
use super::worker::{backoff_ms, Link};
use super::*;
use crate::{
    http_transport::{HttpDispatch, HttpHeader, HttpMethod, HttpResponse},
    protocol::{LeakCheck, PublicItemDraft},
    random::Random,
};
use sha1::{Digest, Sha1};
use std::collections::HashSet;

const SERVICE: &str = "https://api.pwnedpasswords.com/range/";
const BEGINNING: usize = 5;
/// An answer has about 2,000 lines.
const MAX_ANSWER_BYTES: u32 = 512 * 1_024;
/// A password that was in no leak may be in one a month later.
pub(super) const VALID_MS: u64 = 30 * 24 * 3_600_000;
/// The requests are spread out, so they tell little about how many passwords there are.
const SHORTEST_PAUSE_MS: u64 = 750;
const LONGEST_EXTRA_PAUSE_MS: usize = 1_500;
/// A Sync may bring new passwords at any time.
const LOOK_MS: u64 = 60_000;

/// The SHA-1 of a password, as the service spells it.
fn hash(password: &str) -> String {
    hex::encode_upper(Sha1::digest(password.as_bytes()))
}

/// Every Login with a password, and the hash of that.
fn passwords(
    items: &[ItemProjection],
) -> impl Iterator<Item = (&ItemProjection, Zeroizing<String>)> {
    items.iter().filter_map(|item| {
        let PublicItemDraft::Login(login) = &item.data else {
            return None;
        };
        let password = login.password.as_deref().filter(|it| !it.is_empty())?;
        let is_here = item.unsaved.is_none() && item.deleted_at.is_none();
        is_here.then(|| (item, Zeroizing::new(hash(password))))
    })
}

/// What is known now. A password without an answer is not checked, whatever the reason is.
pub(super) fn leak_check(
    state: &AccountState,
    items: &[ItemProjection],
    notes: &OpenedNotes,
) -> LeakCheck {
    let mut check = LeakCheck {
        is_on: state.checks_leaks,
        ..LeakCheck::default()
    };
    if !check.is_on {
        return check;
    }
    let mut last = None;
    for (item, hash) in passwords(items) {
        match notes.leak_answer(&item.vault_id, &item.item_id, &hash) {
            Some(answer) => {
                last = last.max(Some(answer.at));
                if answer.is_leaked {
                    check.leaked.push(item.item_id.clone());
                }
            }
            None => check.unchecked.push(item.item_id.clone()),
        }
    }
    check.checked_at = last.and_then(|at| super::create::rfc3339(at).ok());
    check
}

/// The leaked passwords of an answer, without the characters that were sent. `None` when this is no
/// answer of the service, such as the page of a hotel network.
fn read_answer(body: &[u8]) -> Option<HashSet<String>> {
    let lines = std::str::from_utf8(body).ok()?.lines();
    let mut leaked = HashSet::new();
    let mut is_empty = true;
    for line in lines.map(str::trim).filter(|line| !line.is_empty()) {
        let (rest, count) = line.split_once(':')?;
        let is_a_rest =
            rest.len() == 40 - BEGINNING && rest.bytes().all(|it| it.is_ascii_hexdigit());
        let count: u64 = count.parse().ok().filter(|_| is_a_rest)?;
        is_empty = false;
        // The others only fill the answer up, so that its size says nothing.
        if count > 0 {
            leaked.insert(rest.to_ascii_uppercase());
        }
    }
    (!is_empty).then_some(leaked)
}

impl Runtime {
    /// Turning it off also forgets every answer.
    pub(super) async fn set_leak_check(
        &self,
        account_id: AccountId,
        is_on: bool,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let _storage = self.storage_of(&account_id).await?;
        let session = self.session(&account_id)?;
        self.change_account(&session.scope, |state| {
            state.checks_leaks = is_on;
            if !is_on {
                super::device_notes::forget_leaks(state, &session.keys);
            }
            Ok(())
        })
        .await?;
        self.wake_workers();
        Ok(RuntimeResponse::Noted)
    }

    /// Asks about one beginning after the other for as long as the Account is unlocked. Every answer is
    /// stored at once, so a check goes on where it stopped.
    pub(super) async fn check_leaks(&self, link: &Link<'_>) {
        let mut random = Random::default();
        let mut failures = 0;
        loop {
            let mut wake = std::pin::pin!(self.work.wake.notified());
            wake.as_mut().enable();
            let Some(beginning) = self.next_beginning(&link.scope.account_id, &mut random) else {
                tokio::select! {
                    () = wake => {}
                    () = self.device_timer.sleep_ms(LOOK_MS) => {}
                }
                continue;
            };
            let is_stored = match self.ask_about(&beginning, link).await {
                Some(leaked) => self.note_answer(link, &beginning, &leaked).await.is_ok(),
                None => false,
            };
            failures = if is_stored { 0 } else { failures + 1 };
            let pause = SHORTEST_PAUSE_MS + random.below(LONGEST_EXTRA_PAUSE_MS) as u64;
            self.rest(pause.max(if is_stored { 0 } else { backoff_ms(failures) }))
                .await;
        }
    }

    /// One of the beginnings that have no answer or an old one, at random. Several passwords can have
    /// the same.
    fn next_beginning(&self, account_id: &AccountId, random: &mut Random) -> Option<String> {
        let state = self.replica.snapshot(account_id)?;
        if !state.checks_leaks {
            return None;
        }
        let session = self.opened(account_id)?;
        let shown = session.shown();
        let now = self.now();
        let is_due = |(item, hash): &(&ItemProjection, Zeroizing<String>)| {
            let answer = shown.notes.leak_answer(&item.vault_id, &item.item_id, hash);
            answer.is_none_or(|answer| now.saturating_sub(answer.at) >= VALID_MS)
        };
        let due = passwords(&shown.items).filter(is_due);
        let due: std::collections::BTreeSet<_> =
            due.map(|(_, hash)| hash[..BEGINNING].to_owned()).collect();
        let choice = random.below(due.len().clamp(1, usize::from(u16::MAX)));
        due.into_iter().nth(choice)
    }

    async fn ask_about(&self, beginning: &str, link: &Link<'_>) -> Option<HashSet<String>> {
        let padding = HttpHeader {
            name: "Add-Padding".into(),
            value: "true".into(),
        };
        let request = HttpDispatch::new(
            HttpMethod::Get,
            format!("{SERVICE}{beginning}"),
            vec![padding],
            Vec::new(),
            MAX_ANSWER_BYTES,
        );
        let answer = self
            .http_transport
            .execute(request, link.cancellation.clone());
        match answer.await.ok()? {
            HttpResponse::Completed {
                status: 200, body, ..
            } => read_answer(&body),
            _ => None,
        }
    }

    async fn note_answer(
        &self,
        link: &Link<'_>,
        beginning: &str,
        leaked: &HashSet<String>,
    ) -> Result<(), RuntimeError> {
        let session = self.session(&link.scope.account_id)?;
        let at = self.clock.now_ms()?;
        let answers: Vec<_> = {
            let shown = session.shown();
            let concerned = passwords(&shown.items).filter(|(_, hash)| hash.starts_with(beginning));
            let answer = |(item, hash): (&ItemProjection, Zeroizing<String>)| {
                let is_leaked = leaked.contains(&hash[BEGINNING..]);
                let password = hash.to_string();
                let answer = LeakAnswer {
                    password,
                    at,
                    is_leaked,
                };
                (item.vault_id.clone(), item.item_id.clone(), answer)
            };
            concerned.map(answer).collect()
        };
        self.change_account(&link.scope, |state| {
            // The person may have turned it off while the answer was on its way.
            if state.checks_leaks {
                super::device_notes::note_leaks(state, &session.keys, &answers);
            }
            Ok(())
        })
        .await
    }
}
