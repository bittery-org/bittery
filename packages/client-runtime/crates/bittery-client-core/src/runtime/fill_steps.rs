//! A sign-in over several pages. The person chooses a Login once, and the password and the one-time code
//! come by themselves on the pages after that.
//!
//! What was chosen counts for one place, such as a tab, for three minutes and until the next Lock. It ends
//! as soon as the page is not one that the Login was chosen for.
use super::inactivity::Moment;
use super::logins::{is_here, values_of};
use super::*;
use crate::{
    protocol::{PageValue, PublicItemDraft, PublicLoginItemData},
    websites::{fit, has_encryption, page, Fit},
};
use std::collections::BTreeMap;
use url::Url;

const TIME_MS: u64 = 3 * 60 * 1_000;

/// By place. In the Session, so that a Lock takes it away.
#[derive(Default)]
pub(super) struct FillSteps(Mutex<BTreeMap<String, Chosen>>);

struct Chosen {
    item_id: String,
    at: Moment,
    /// Where it was chosen. For a Login of another website only this counts.
    first: Url,
    is_foreign: bool,
    given: Vec<PageValue>,
}

fn best_fit(login: &PublicLoginItemData, page: &Url) -> Option<Fit> {
    let addresses = login.url.iter().chain(&login.urls);
    addresses.filter_map(|address| fit(address, page)).min()
}

impl Chosen {
    fn fits(&self, login: &PublicLoginItemData, page: &Url) -> bool {
        if has_encryption(&self.first) && !has_encryption(page) {
            return false;
        }
        if self.is_foreign {
            return self.first.origin() == page.origin();
        }
        let (first, now) = (best_fit(login, &self.first), best_fit(login, page));
        now.is_some_and(|now| first.is_some_and(|first| now <= first))
    }

    /// Every value comes once. A page that asks for the password again has refused it.
    fn has_more(&self, item: &ItemProjection, login: &PublicLoginItemData) -> bool {
        let has_password = login.password.as_ref().is_some_and(|it| !it.is_empty());
        let is_left = |value| !self.given.contains(&value);
        (has_password && is_left(PageValue::Password))
            || (item.has_totp && is_left(PageValue::OneTimeCode))
    }
}

impl FillSteps {
    fn chosen(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Chosen>> {
        self.0.lock().expect("fill steps lock poisoned")
    }

    /// Answers whether something of this Login is still to come.
    pub(super) fn begin(
        &self,
        place: String,
        item: &ItemProjection,
        first: Url,
        is_foreign: bool,
        given: Vec<PageValue>,
        at: Moment,
    ) -> bool {
        let mut chosen = self.chosen();
        chosen.remove(&place);
        let PublicItemDraft::Login(login) = &item.data else {
            return false;
        };
        let next = Chosen {
            item_id: item.item_id.clone(),
            at,
            first,
            is_foreign,
            given,
        };
        let has_more = next.has_more(item, login);
        if has_more {
            chosen.insert(place, next);
        }
        has_more
    }

    pub(super) fn end(&self, place: &str) {
        self.chosen().remove(place);
    }
}

impl Runtime {
    /// The next page of a sign-in. `user_name` is the one that the page shows, if it shows one.
    pub(super) fn fill_in_next(
        &self,
        place: &str,
        address: &str,
        user_name: Option<&str>,
        wanted: &[PageValue],
    ) -> Answer {
        let nothing = RuntimeResponse::FilledIn {
            values: Vec::new(),
            has_more: false,
        };
        let sessions = self.unlocked_accounts().into_iter();
        let mut sessions = sessions.filter_map(|account_id| self.opened(&account_id));
        let session = sessions.find(|session| session.steps.chosen().contains_key(place));
        let Some(session) = session else {
            return Answer::from(Ok(nothing));
        };
        let outcome = self.next_values(&session, place, address, user_name, wanted, None);
        let outcome = match outcome {
            Ok(Some(filled)) => Ok(filled),
            other => {
                session.steps.end(place);
                other.map(|_| nothing)
            }
        };
        Answer {
            outcome,
            belongs_to: vec![session.alive.clone()],
        }
    }

    /// `None` when it ends here.
    pub(super) fn next_values(
        &self,
        session: &Session,
        place: &str,
        address: &str,
        user_name: Option<&str>,
        wanted: &[PageValue],
        selected: Option<&crate::ItemEditGuard>,
    ) -> Result<Option<RuntimeResponse>, RuntimeError> {
        let now = self.moment()?;
        let shown = session.shown();
        let mut chosen = session.steps.chosen();
        let Some(chosen) = chosen.get_mut(place) else {
            return Ok(None);
        };
        let mut items = shown.items.iter().filter(|item| is_here(item));
        let item = items.find(|item| item.item_id == chosen.item_id);
        let (Some(item), Some(page)) = (item, page(address)) else {
            return Ok(None);
        };
        // Match the exact choice while holding the same lock used to take the next step.
        if selected.is_some_and(|guard| {
            item.edit_guard.as_ref() != Some(guard)
                || crate::websites::website(&chosen.first) != address
        }) {
            return Err(logins::not_here());
        }
        let PublicItemDraft::Login(login) = &item.data else {
            return Ok(None);
        };
        let plain = |name: &str| name.trim().to_lowercase();
        let own = plain(login.username.as_deref().unwrap_or_default());
        let is_somebody_else =
            user_name.is_some_and(|name| !plain(name).is_empty() && plain(name) != own);
        if chosen.at.until(now) >= TIME_MS || !chosen.fits(login, &page) || is_somebody_else {
            return Ok(None);
        }
        let is_next = |value: &PageValue| {
            matches!(value, PageValue::Password | PageValue::OneTimeCode)
                && !chosen.given.contains(value)
        };
        let wanted: Vec<_> = wanted.iter().copied().filter(is_next).collect();
        let values = values_of(&shown, session, item, &wanted, now.clock_ms);
        chosen
            .given
            .extend(values.iter().map(|filled| filled.value));
        // The last value still goes out, and after it there is nothing left to remember.
        let has_more = chosen.has_more(item, login);
        if values.is_empty() && !has_more {
            return Ok(None);
        }
        Ok(Some(RuntimeResponse::FilledIn { values, has_more }))
    }
}
