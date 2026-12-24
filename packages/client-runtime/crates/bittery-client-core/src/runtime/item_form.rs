//! What somebody wrote in the form of an Item, as it is stored.
//!
//! Only a form that somebody saves comes through here. What an import brought along stays as it came.
//! Whatever somebody did not touch stays as it is too, even if nobody could write it like that today.
use super::create::{content_id, ExistingItemIntent};
use super::naming::is_website;
use super::versions::current_content;
use super::*;
use crate::{
    protocol::{ItemDraftField, LoginItemData},
    ItemDraft,
};

/// How one line is written and stored.
struct Line {
    /// Without what only makes it easier to read. Two texts with the same one say the same.
    plain: fn(&str) -> String,
    /// Whether this can be right, once it is plain.
    is_right: fn(&str) -> bool,
}

const CARD_NUMBER: Line = Line {
    plain: |text| {
        let is_gap = |sign: &char| sign.is_whitespace() || *sign == '-';
        text.chars().filter(|sign| !is_gap(sign)).collect()
    },
    is_right: is_card_number,
};
const EXPIRY_DATE: Line = Line {
    plain: |text| {
        let text = without_spaces(text);
        month_and_year(&text).unwrap_or(text)
    },
    is_right: |text| month_and_year(text).is_some(),
};
/// The host turns the way in which people write a date in their language into `1984-05-14`.
const DATE_OF_BIRTH: Line = Line {
    plain: |text| text.trim().to_owned(),
    is_right: is_day,
};
const TOTP_KEY: Line = Line {
    plain: |text| without_spaces(text).to_uppercase(),
    is_right: |text| {
        let text = text.trim_end_matches('=');
        let is_known = |sign| matches!(sign, 'A'..='Z' | '2'..='7');
        !text.is_empty() && text.chars().all(is_known)
    },
};

impl Line {
    fn is_same(&self, one: &str, other: &str) -> bool {
        one == other || (self.plain)(one) == (self.plain)(other)
    }

    fn rewrite(&self, now: &mut String, before: Option<&str>) {
        if let Some(before) = before.filter(|before| self.is_same(now, before)) {
            *now = before.to_owned();
            return;
        }
        let plain = (self.plain)(now);
        if plain.is_empty() || (self.is_right)(&plain) {
            *now = plain;
        }
    }

    /// A line that nobody touched is never wrong.
    fn is_wrong(&self, now: Option<&str>, before: Option<&str>) -> bool {
        let now = now.unwrap_or_default();
        let is_touched = before.is_none_or(|before| !self.is_same(now, before));
        is_touched && !(self.is_right)(&(self.plain)(now))
    }
}

/// The key of one-time codes as it is stored, if it can be one.
pub(super) fn totp_key(text: &str) -> Option<String> {
    Some((TOTP_KEY.plain)(text)).filter(|key| (TOTP_KEY.is_right)(key))
}

fn without_spaces(text: &str) -> String {
    text.chars().filter(|it| !it.is_whitespace()).collect()
}

/// The last digit of a card number checks the others.
fn is_card_number(text: &str) -> bool {
    let digits: Option<Vec<u32>> = text.chars().map(|sign| sign.to_digit(10)).collect();
    let digits = digits.filter(|digits| (13..=19).contains(&digits.len()));
    digits.is_some_and(|digits| {
        let every_second = |(place, digit): (usize, &u32)| match (place % 2, digit * 2) {
            (0, _) => *digit,
            (_, twice) if twice > 9 => twice - 9,
            (_, twice) => twice,
        };
        let sum: u32 = digits.iter().rev().enumerate().map(every_second).sum();
        sum.is_multiple_of(10)
    })
}

/// `08/29` for `8/29`, `0829` and `08/2029`.
fn month_and_year(text: &str) -> Option<String> {
    let (month, year) = match text.split_once('/') {
        Some(parts) => parts,
        None => text.split_at_checked(if text.len() == 3 { 1 } else { 2 })?,
    };
    let is_number = |part: &str| !part.is_empty() && part.bytes().all(|it| it.is_ascii_digit());
    if month.len() > 2 || !is_number(month) || !is_number(year) {
        return None;
    }
    let month: u8 = month.parse().ok().filter(|it| (1..=12).contains(it))?;
    let year = year
        .strip_prefix("20")
        .filter(|it| it.len() == 2)
        .unwrap_or(year);
    (year.len() == 2).then(|| format!("{month:02}/{year}"))
}

fn is_day(text: &str) -> bool {
    let parts: Vec<_> = text.split('-').collect();
    let [year, month, day] = parts[..] else {
        return false;
    };
    let number = |part: &str, length: usize| {
        let is_number = part.len() == length && part.bytes().all(|it| it.is_ascii_digit());
        is_number.then(|| part.parse::<u16>().ok()).flatten()
    };
    let date = (|| {
        let month = u8::try_from(number(month, 2)?).ok()?;
        let day = u8::try_from(number(day, 2)?).ok()?;
        let month = time::Month::try_from(month).ok()?;
        time::Date::from_calendar_date(number(year, 4)?.into(), month, day).ok()
    })();
    date.is_some()
}

/// Lists and forms show a website without what every address has.
fn short_website(address: &str) -> &str {
    let address = address.trim();
    let short = address.strip_prefix("https://").unwrap_or(address);
    let host = short.strip_suffix('/').unwrap_or(short);
    if host.contains('/') {
        short
    } else {
        host
    }
}

/// Whatever opens a website, or fills something in there, looks for the whole address.
fn rewrite_website<'a>(now: &mut String, before: impl IntoIterator<Item = &'a String>) {
    let is_it = |before: &&String| short_website(before) == short_website(now);
    if let Some(before) = before.into_iter().find(is_it) {
        *now = before.clone();
        return;
    }
    let address = now.trim();
    let has_scheme = ["http://", "https://"].iter().any(|scheme| {
        let start = address.get(..scheme.len());
        start.is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    });
    *now = if is_website(address) && !has_scheme {
        format!("https://{address}")
    } else {
        address.to_owned()
    };
}

/// The lines with a text that an Item can do without. The same ones for each category.
fn texts(draft: &mut ItemDraft) -> Vec<&mut Option<String>> {
    match draft {
        ItemDraft::Login(it) => vec![
            &mut it.url,
            &mut it.username,
            &mut it.password,
            &mut it.notes,
            &mut it.note,
            &mut it.totp_issuer,
            &mut it.totp_account_name,
        ],
        ItemDraft::SecureNote(it) => vec![&mut it.notes],
        ItemDraft::CreditCard(it) => vec![
            &mut it.cardholder_name,
            &mut it.card_number,
            &mut it.cvv,
            &mut it.pin,
            &mut it.expiry_date,
            &mut it.billing_address,
            &mut it.notes,
        ],
        ItemDraft::Identity(it) => vec![
            &mut it.first_name,
            &mut it.middle_name,
            &mut it.last_name,
            &mut it.email,
            &mut it.ssn,
            &mut it.passport_number,
            &mut it.drivers_license,
            &mut it.identity_card_number,
            &mut it.date_of_birth,
            &mut it.notes,
        ],
        ItemDraft::Authenticator(it) => vec![
            &mut it.totp_issuer,
            &mut it.totp_account_name,
            &mut it.notes,
        ],
    }
}

fn title(draft: &mut ItemDraft) -> &mut String {
    match draft {
        ItemDraft::Login(it) => &mut it.title,
        ItemDraft::SecureNote(it) => &mut it.title,
        ItemDraft::CreditCard(it) => &mut it.title,
        ItemDraft::Identity(it) => &mut it.title,
        ItemDraft::Authenticator(it) => &mut it.title,
    }
}

fn custom_fields(draft: &mut ItemDraft) -> &mut Vec<crate::CustomField> {
    match draft {
        ItemDraft::Login(it) => &mut it.custom_fields,
        ItemDraft::SecureNote(it) => &mut it.custom_fields,
        ItemDraft::CreditCard(it) => &mut it.custom_fields,
        ItemDraft::Identity(it) => &mut it.custom_fields,
        ItemDraft::Authenticator(it) => &mut it.custom_fields,
    }
}

/// An entry that somebody added and left empty goes. One that was there like this stays.
fn drop_empty<T: PartialEq>(now: &mut Vec<T>, before: &[T], is_empty: impl Fn(&T) -> bool) {
    now.retain(|entry| !is_empty(entry) || before.contains(entry));
}

fn nothing_like(draft: &ItemDraft) -> ItemDraft {
    match draft {
        ItemDraft::Login(_) => ItemDraft::Login(Default::default()),
        ItemDraft::SecureNote(_) => ItemDraft::SecureNote(Default::default()),
        ItemDraft::CreditCard(_) => ItemDraft::CreditCard(Default::default()),
        ItemDraft::Identity(_) => ItemDraft::Identity(Default::default()),
        ItemDraft::Authenticator(_) => ItemDraft::Authenticator(Default::default()),
    }
}

fn is_blank(text: &str) -> bool {
    text.trim().is_empty()
}

/// Brings what somebody wrote into the form in which it is stored. What cannot be right stays as they
/// wrote it. `before` is the Item as it was, if there is one.
pub(super) fn rewrite(draft: &mut ItemDraft, before: Option<&ItemDraft>) {
    let mut before = before.cloned().unwrap_or_else(|| nothing_like(draft));
    rewrite_lines(draft, &mut before);
    before.zeroize();
}

fn rewrite_lines(draft: &mut ItemDraft, before: &mut ItemDraft) {
    if draft.title() != before.title() {
        *title(draft) = draft.title().trim().to_owned();
    }
    drop_empty(custom_fields(draft), custom_fields(before), |field| {
        is_blank(&field.label) && field.value.is_empty()
    });
    match (&mut *draft, &mut *before) {
        (ItemDraft::Login(now), ItemDraft::Login(before)) => {
            if let Some(url) = &mut now.url {
                rewrite_website(url, &before.url);
            }
            drop_empty(&mut now.urls, &before.urls, |url| is_blank(url));
            for url in &mut now.urls {
                rewrite_website(url, &before.urls);
            }
            rewrite_codes(now, before);
        }
        (ItemDraft::CreditCard(now), ItemDraft::CreditCard(before)) => {
            if let Some(number) = &mut now.card_number {
                CARD_NUMBER.rewrite(number, before.card_number.as_deref());
            }
            if let Some(date) = &mut now.expiry_date {
                EXPIRY_DATE.rewrite(date, before.expiry_date.as_deref());
            }
        }
        (ItemDraft::Identity(now), ItemDraft::Identity(before)) => {
            if let Some(date) = &mut now.date_of_birth {
                DATE_OF_BIRTH.rewrite(date, before.date_of_birth.as_deref());
            }
            drop_empty(&mut now.phone_numbers, &before.phone_numbers, |phone| {
                is_blank(&phone.number)
            });
            drop_empty(&mut now.addresses, &before.addresses, |it| {
                let parts = [&it.street, &it.city, &it.state, &it.zip, &it.country];
                parts.iter().all(|part| is_blank(part))
            });
        }
        (ItemDraft::Authenticator(now), ItemDraft::Authenticator(before)) => {
            TOTP_KEY.rewrite(&mut now.totp_secret, Some(&before.totp_secret));
        }
        _ => {}
    }
    // A line that nobody ever filled in is none. One that somebody emptied stays empty.
    for (now, before) in texts(draft).into_iter().zip(texts(before)) {
        if before.is_none() && now.as_deref() == Some("") {
            *now = None;
        }
    }
}

/// Without a word about the key the stored one stays, and an empty one takes it away. Nothing of the
/// codes is left behind then.
fn rewrite_codes(now: &mut LoginItemData, before: &LoginItemData) {
    let key_before = before.totp_secret.as_deref().filter(|key| !key.is_empty());
    if let Some(key) = &mut now.totp_secret {
        TOTP_KEY.rewrite(key, key_before);
    }
    let has_key = match now.totp_secret.as_deref() {
        None => key_before.is_some(),
        Some(key) => !key.is_empty(),
    };
    if has_key {
        return;
    }
    let had_none = key_before.is_none();
    if had_none {
        now.totp_secret = None;
    }
    now.totp_issuer = before.totp_issuer.clone().filter(|_| had_none);
    now.totp_account_name = before.totp_account_name.clone().filter(|_| had_none);
    now.totp_algorithm = before.totp_algorithm.filter(|_| had_none);
    now.totp_digits = before.totp_digits.filter(|_| had_none);
    now.totp_period = before.totp_period.filter(|_| had_none);
}

/// The first line that cannot be saved like this.
pub(super) fn wrong_line(draft: &ItemDraft, before: Option<&ItemDraft>) -> Option<ItemDraftField> {
    if is_blank(draft.title()) && before.map(ItemDraft::title) != Some(draft.title()) {
        return Some(ItemDraftField::Title);
    }
    // The same line of the Item as it was, empty if it had none.
    let text = |line: &Option<String>| line.clone().unwrap_or_default();
    match draft {
        ItemDraft::CreditCard(card) => {
            let before = before.and_then(|before| match before {
                ItemDraft::CreditCard(before) => Some(before),
                _ => None,
            });
            let number = before.map(|it| Zeroizing::new(text(&it.card_number)));
            let date = before.map(|it| Zeroizing::new(text(&it.expiry_date)));
            let number = number.as_ref().map(|it| it.as_str());
            let date = date.as_ref().map(|it| it.as_str());
            if CARD_NUMBER.is_wrong(card.card_number.as_deref(), number) {
                Some(ItemDraftField::CardNumber)
            } else if EXPIRY_DATE.is_wrong(card.expiry_date.as_deref(), date) {
                Some(ItemDraftField::ExpiryDate)
            } else {
                None
            }
        }
        ItemDraft::Identity(person) => {
            let date = person.date_of_birth.as_deref()?;
            let before = before.and_then(|before| match before {
                ItemDraft::Identity(before) => before.date_of_birth.as_deref(),
                _ => None,
            });
            let is_wrong = !is_blank(date) && DATE_OF_BIRTH.is_wrong(Some(date), before);
            is_wrong.then_some(ItemDraftField::DateOfBirth)
        }
        ItemDraft::Login(login) => {
            let key = login.totp_secret.as_deref()?;
            let is_wrong = !is_blank(key) && TOTP_KEY.is_wrong(Some(key), key_of(before));
            is_wrong.then_some(ItemDraftField::TotpSecret)
        }
        ItemDraft::Authenticator(code) => {
            let is_untouched = before.is_some() && code.totp_secret.is_empty();
            let is_wrong = TOTP_KEY.is_wrong(Some(&code.totp_secret), key_of(before));
            (is_wrong && !is_untouched).then_some(ItemDraftField::TotpSecret)
        }
        ItemDraft::SecureNote(_) => None,
    }
}

fn key_of(item: Option<&ItemDraft>) -> Option<&str> {
    match item? {
        ItemDraft::Login(login) => login.totp_secret.as_deref(),
        ItemDraft::Authenticator(code) => Some(&code.totp_secret),
        _ => None,
    }
}

impl Runtime {
    /// Reads a changed form that somebody saves, and answers the line that cannot be right. If the Item
    /// says something else by now, nothing is refused: the change is kept, and the person is asked.
    pub(super) fn read_changed_form(
        &self,
        account_id: &AccountId,
        intent: &mut ExistingItemIntent,
    ) -> Result<Option<ItemDraftField>, RuntimeError> {
        let ExistingItemIntent::Update { draft, guard } = intent else {
            return Ok(None);
        };
        let session = self.session(account_id)?;
        let state = self.require_snapshot(account_id)?;
        let before = current_content(&state, &session.keys, &guard.item_id).ok();
        let before = before.filter(|before| before.category() == draft.category());
        rewrite(draft, before.as_ref());
        let Some(mut before) = before else {
            return Ok(None);
        };
        let is_as_shown = content_id(&before) == guard.content_id;
        let wrong = wrong_line(draft, Some(&before)).filter(|_| is_as_shown);
        before.zeroize();
        Ok(wrong)
    }
}
