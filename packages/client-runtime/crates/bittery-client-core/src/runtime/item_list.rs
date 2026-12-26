//! The list of Items in its order, with what stands above and beside each name.
use super::item_search::{ranked_tags, search};
use super::logins::is_here;
use super::shown_items::{ShownItems, ShownVaults};
use super::*;
use crate::{
    found_text::{by_name, in_alphabet, plain, words_in, Name},
    protocol::{
        CardScheme, IdentityItemData, ItemDetail, ItemHeading, ItemListProjection, ItemPlace,
        ItemPlacesProjection, ItemSection, ItemSorting, ItemStep, ListedItem, OpenItemProjection,
        OpenedItem, PublicItemDraft, TagLook,
    },
    ItemCategory, VaultProjection, VaultProjectionType,
};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

/// More than this, and the Vault is what people look for first.
const MANY_ITEMS: usize = 100;
const MANY_VAULTS: usize = 8;
/// From here on a heading for each letter is worth its place.
const FEWEST_FOR_HEADINGS: usize = 5;
const FEWEST_PER_LETTER: usize = 3;

/// What somebody wants to see, as its observation says it.
pub(super) struct Wanted<'a> {
    pub(super) place: &'a ItemPlace,
    pub(super) sorting: Option<ItemSorting>,
    pub(super) utc_offset_minutes: i32,
    pub(super) now_ms: u64,
}

/// When an Item was used and changed as somebody came here. Rows keep their place while people work
/// with them, and only the next visit puts them where they belong now.
#[derive(Clone)]
struct Arrived {
    used: Option<u64>,
    changed: String,
}

#[derive(Default)]
pub(super) struct Visit(HashMap<String, Arrived>);

struct Row<'a> {
    item: &'a ItemProjection,
    arrived: Arrived,
}

pub(super) fn item_list(
    account_id: &AccountId,
    shown: &ShownItems,
    vaults: &[VaultProjection],
    wanted: &Wanted<'_>,
    visit: &mut Visit,
) -> ItemListProjection {
    let present: HashSet<_> = vaults.iter().map(|it| it.vault_id.as_str()).collect();
    let is_listed = |item: &&ItemProjection| present.contains(item.vault_id.as_str());
    let here = || {
        shown
            .items
            .iter()
            .filter(is_listed)
            .filter(|it| is_here(it))
    };
    let titles = Titles::of(here());
    let rows: Vec<_> = shown
        .items
        .iter()
        .filter(is_listed)
        .filter(|item| belongs(item, wanted.place))
        .map(|item| Row {
            item,
            arrived: visit.of(item, shown),
        })
        .collect();
    let sorting = wanted.sorting.unwrap_or(match wanted.place {
        ItemPlace::Vault { .. } => ItemSorting::ByUse,
        ItemPlace::Trash => ItemSorting::ByChange,
        _ if here().count() > MANY_ITEMS || vaults.len() > MANY_VAULTS => ItemSorting::ByVault,
        _ => ItemSorting::ByName,
    });
    let unreadable = shown.unreadable.iter().filter(|item| match wanted.place {
        ItemPlace::Everything => present.contains(item.vault_id.as_str()),
        ItemPlace::Vault { vault_id } => item.vault_id == *vault_id,
        _ => false,
    });
    let unreadable = u32::try_from(unreadable.count()).unwrap_or(u32::MAX);
    let (sections, used_sections) = arrange(rows, sorting, vaults, wanted, &titles);
    ItemListProjection {
        account_id: account_id.clone(),
        sorting,
        sections,
        used_sections,
        unreadable,
    }
}

/// The Vaults and tags that lead to a list.
pub(super) fn item_places(
    account_id: &AccountId,
    shown: &ShownItems,
    vaults: &ShownVaults,
    state: &AccountState,
) -> ItemPlacesProjection {
    let list = &vaults.list;
    let is_in = |item: &&ItemProjection| list.iter().any(|it| it.vault_id == item.vault_id);
    let here = || {
        shown
            .items
            .iter()
            .filter(|item| is_here(item))
            .filter(is_in)
    };
    let used = &shown.last_used.vaults;
    let mut recent: Vec<_> = list
        .iter()
        .filter_map(|vault| Some((used.get(&vault.vault_id)?, &vault.vault_id)))
        .collect();
    recent.sort_by(|one, other| other.cmp(one));
    let tags = ranked_tags(here()).into_iter().map(|name| TagLook {
        color: tag_color(&name),
        name,
    });
    ItemPlacesProjection {
        account_id: account_id.clone(),
        vaults: vaults_in_order(list).cloned().collect(),
        recent_vault_ids: recent.into_iter().map(|(_, id)| id.clone()).collect(),
        tags: tags.collect(),
        item_count: u32::try_from(here().count()).unwrap_or(u32::MAX),
        next_vault_color: vaults.next_color(state),
        unsaved: shown.unsaved.clone(),
    }
}

/// A tag has the colour of its name. The Web counts the same way, so both show the same one.
fn tag_color(tag: &str) -> u32 {
    let small = tag.trim().to_lowercase();
    let sum = small.chars().fold(0_u32, |sum, sign| {
        sum.wrapping_mul(131).wrapping_add(u32::from(sign))
    });
    sum % 10
}

pub(super) fn open_item(
    account_id: &AccountId,
    shown: &ShownItems,
    state: &AccountState,
    item_id: &str,
) -> OpenItemProjection {
    let item = shown.items.iter().find(|item| item.item_id == item_id);
    let item = item.filter(|item| state.vaults.contains_key(&item.vault_id));
    let titles = Titles::of(shown.items.iter().filter(|item| is_here(item)));
    OpenItemProjection {
        account_id: account_id.clone(),
        item: item.map(|item| OpenedItem {
            listed: titles.listed(item),
            content: item.clone(),
            #[cfg(feature = "mobile")]
            apps: shown
                .notes
                .apps_of(item_id)
                .map(super::device_notes::Apps::listed)
                .unwrap_or_default(),
        }),
    }
}

impl Runtime {
    pub(super) fn search_items(
        &self,
        account_id: &AccountId,
        query: &str,
        vault_id: Option<&str>,
    ) -> Answer {
        self.about_the_shown(account_id, |shown, state| {
            let vaults = shown.vaults.list.iter();
            let vaults = vaults.filter(|vault| state.vaults.contains_key(&vault.vault_id));
            let vaults: Vec<_> = vaults.cloned().collect();
            let found = search(shown, &vaults, query, vault_id);
            Ok(RuntimeResponse::ItemsFound { found })
        })
    }

    pub(super) fn read_item_value(
        &self,
        account_id: &AccountId,
        item_id: &str,
        step: ItemStep,
    ) -> Answer {
        self.about_the_shown(account_id, |shown, state| {
            let item = shown.items.iter().find(|item| item.item_id == item_id);
            let item = item.filter(|item| state.vaults.contains_key(&item.vault_id));
            let value = item.and_then(|item| value_of(&item.data, step));
            let value = value.ok_or_else(|| {
                RuntimeError::new(
                    RuntimeErrorCode::AuthorityMissing,
                    "this Item has no such value",
                )
            })?;
            Ok(RuntimeResponse::ItemValueRead {
                value: value.as_str().into(),
            })
        })
    }

    /// Answers from what is open. The answer counts until the next Lock.
    pub(super) fn about_the_shown(
        &self,
        account_id: &AccountId,
        answer: impl FnOnce(&ShownItems, &AccountState) -> Result<RuntimeResponse, RuntimeError>,
    ) -> Answer {
        let opened = self
            .session(account_id)
            .and_then(|session| Ok((session, self.require_snapshot(account_id)?)));
        match opened {
            Ok((session, state)) => Answer {
                outcome: answer(&session.shown(), &state),
                belongs_to: vec![session.alive.clone()],
            },
            Err(error) => Answer::from(Err(error)),
        }
    }
}

/// What the button beside a step copies.
fn value_of(data: &PublicItemDraft, step: ItemStep) -> Option<Zeroizing<String>> {
    let copy = |value: Option<&String>| filled(value).map(|value| Zeroizing::new(value.to_owned()));
    match (data, step) {
        (PublicItemDraft::Login(_), ItemStep::Address) => website(data).map(Zeroizing::new),
        (PublicItemDraft::Login(it), ItemStep::Username) => copy(it.username.as_ref()),
        (PublicItemDraft::Login(it), ItemStep::Password) => copy(it.password.as_ref()),
        (PublicItemDraft::CreditCard(it), ItemStep::Number) => copy(it.card_number.as_ref())
            .map(|number| Zeroizing::new(number.split_whitespace().collect())),
        (PublicItemDraft::CreditCard(it), ItemStep::Expiry) => copy(it.expiry_date.as_ref()),
        (PublicItemDraft::CreditCard(it), ItemStep::Cvv) => copy(it.cvv.as_ref()),
        (PublicItemDraft::SecureNote(it), ItemStep::Note) => copy(Some(&it.note)),
        (PublicItemDraft::Identity(it), ItemStep::PostalAddress) => postal_address(it),
        _ => None,
    }
}

/// An address as it stands on a letter.
fn postal_address(person: &IdentityItemData) -> Option<Zeroizing<String>> {
    let address = person.addresses.first()?;
    let join = |parts: &[Option<&String>], between: &str| {
        let parts: Vec<_> = parts.iter().filter_map(|part| filled(*part)).collect();
        parts.join(between)
    };
    let names = [&person.first_name, &person.middle_name, &person.last_name];
    let lines = [
        join(&names.map(Option::as_ref), " "),
        address.street.clone(),
        join(&[Some(&address.zip), Some(&address.city)], " "),
        join(&[Some(&address.state), Some(&address.country)], ", "),
    ];
    let lines: Vec<_> = lines.into_iter().filter(|line| !line.is_empty()).collect();
    Some(Zeroizing::new(lines.join("\n")))
}

impl Visit {
    fn of(&mut self, item: &ItemProjection, shown: &ShownItems) -> Arrived {
        let arrived = self.0.entry(item.item_id.clone());
        let arrived = arrived.or_insert_with(|| Arrived {
            used: shown.notes.of_item(&item.item_id),
            changed: item.updated_at.clone(),
        });
        arrived.clone()
    }
}

fn belongs(item: &ItemProjection, place: &ItemPlace) -> bool {
    let is_deleted = item.deleted_at.is_some();
    match place {
        ItemPlace::Trash => is_deleted,
        _ if is_deleted => false,
        ItemPlace::Everything => true,
        ItemPlace::Favorites => item.favorite,
        ItemPlace::Vault { vault_id } => item.vault_id == *vault_id,
        ItemPlace::Tag { tag } => tags(&item.data).contains(tag),
    }
}

/// Each name is made ready once, and not again for every comparison.
fn with_name(row: Row<'_>) -> (Name<'_>, Row<'_>) {
    (Name::of(row.item.data.title()), row)
}

/// Puts the rows in order and says what stands above them. The number counts the Vaults with something
/// used, which come first; it is 0 when there are no others.
fn arrange(
    rows: Vec<Row<'_>>,
    sorting: ItemSorting,
    vaults: &[VaultProjection],
    wanted: &Wanted<'_>,
    titles: &Titles,
) -> (Vec<ItemSection>, u32) {
    let mut rows: Vec<_> = rows.into_iter().map(with_name).collect();
    rows.sort_by(|(name, one), (other_name, other)| {
        match sorting {
            ItemSorting::ByName => Ordering::Equal,
            ItemSorting::ByChange => other.arrived.changed.cmp(&one.arrived.changed),
            ItemSorting::ByUse | ItemSorting::ByVault => other.arrived.used.cmp(&one.arrived.used),
        }
        .then_with(|| name.cmp(other_name))
        .then_with(|| one.item.item_id.cmp(&other.item.item_id))
    });
    let rows: Vec<_> = rows.into_iter().map(|(_, row)| row).collect();
    let calendar = Calendar::new(wanted);
    let heading = |row: &Row<'_>| match sorting {
        ItemSorting::ByVault => ItemHeading::InVault {
            vault_id: row.item.vault_id.clone(),
        },
        ItemSorting::ByName => letter(row.item.data.title()),
        ItemSorting::ByUse => row.arrived.used.map_or(ItemHeading::NeverUsed, |used| {
            calendar.heading(used / 1_000)
        }),
        ItemSorting::ByChange => {
            let changed = time::OffsetDateTime::parse(
                &row.arrived.changed,
                &time::format_description::well_known::Rfc3339,
            );
            let changed = changed.map_or(0, time::OffsetDateTime::unix_timestamp);
            calendar.heading(u64::try_from(changed).unwrap_or(0))
        }
    };
    let count = rows.len();
    // Without headings nothing may move, and two sections can take turns in the order of the names.
    let in_order = || rows.iter().map(|row| titles.listed(row.item)).collect();
    let mut sections: Vec<(ItemHeading, Option<u64>, Vec<ListedItem>)> = Vec::new();
    for row in &rows {
        let heading = heading(row);
        let listed = titles.listed(row.item);
        match sections.iter_mut().find(|section| section.0 == heading) {
            Some((_, _, items)) => items.push(listed),
            // The first row of a Vault is the one that was used last.
            None => sections.push((heading, row.arrived.used, vec![listed])),
        }
    }
    if sorting == ItemSorting::ByVault {
        let position = |heading: &ItemHeading| {
            vaults_in_order(vaults).position(|vault| {
                matches!(heading, ItemHeading::InVault { vault_id } if *vault_id == vault.vault_id)
            })
        };
        sections
            .sort_by_cached_key(|(heading, used, _)| (std::cmp::Reverse(*used), position(heading)));
    }
    let used = sections
        .iter()
        .filter(|(_, used, _)| used.is_some())
        .count();
    let is_split = sorting == ItemSorting::ByVault && used < sections.len();
    let used = if is_split { used } else { 0 };
    let has_headings = sorting == ItemSorting::ByVault
        || (count >= FEWEST_FOR_HEADINGS
            && sections.len() > 1
            && (sorting == ItemSorting::ByChange || count >= FEWEST_PER_LETTER * sections.len()));
    let sections = if has_headings {
        let section = |(heading, _, items)| ItemSection {
            heading: Some(heading),
            items,
        };
        sections.into_iter().map(section).collect()
    } else if sections.is_empty() {
        Vec::new()
    } else {
        vec![ItemSection {
            heading: None,
            items: in_order(),
        }]
    };
    (sections, u32::try_from(used).unwrap_or(u32::MAX))
}

fn letter(title: &str) -> ItemHeading {
    let first = in_alphabet(title.trim()).chars().next();
    let first = first.filter(|sign| sign.is_alphabetic()).unwrap_or('#');
    ItemHeading::Letter {
        letter: first.to_uppercase().to_string(),
    }
}

/// The days of the person who looks.
struct Calendar {
    offset: time::UtcOffset,
    today: time::Date,
}

impl Calendar {
    fn new(wanted: &Wanted<'_>) -> Self {
        let offset =
            time::UtcOffset::from_whole_seconds(wanted.utc_offset_minutes.saturating_mul(60));
        let offset = offset.unwrap_or(time::UtcOffset::UTC);
        let mut calendar = Self {
            offset,
            today: time::Date::MIN,
        };
        calendar.today = calendar.day(wanted.now_ms / 1_000);
        calendar
    }

    fn day(&self, seconds: u64) -> time::Date {
        let moment = i64::try_from(seconds).ok();
        let moment = moment.and_then(|at| time::OffsetDateTime::from_unix_timestamp(at).ok());
        let moment = moment.unwrap_or(time::OffsetDateTime::UNIX_EPOCH);
        moment.to_offset(self.offset).date()
    }

    fn heading(&self, seconds: u64) -> ItemHeading {
        let day = self.day(seconds);
        match (self.today - day).whole_days() {
            ..1 => ItemHeading::Today,
            1 => ItemHeading::Yesterday,
            2..8 => ItemHeading::LastWeek,
            _ => ItemHeading::Month {
                year: day.year(),
                month: day.month().into(),
                is_now: (day.year(), day.month()) == (self.today.year(), self.today.month()),
            },
        }
    }
}

/// The Vault that comes with every Account. The Server gives it one of these signs.
fn is_first(vault: &VaultProjection) -> bool {
    vault.vault_type == VaultProjectionType::Personal
        && matches!(vault.icon.as_deref(), Some("lock" | "person"))
}

/// One's own Vaults first, the very first on top, then the shared ones, each by name.
pub(super) fn vaults_in_order(
    vaults: &[VaultProjection],
) -> impl Iterator<Item = &VaultProjection> {
    let mut vaults: Vec<_> = vaults.iter().collect();
    vaults.sort_by(|one, other| {
        let rank = |vault: &VaultProjection| {
            let is_shared = vault.vault_type == VaultProjectionType::Team;
            (!is_first(vault), is_shared)
        };
        let by_rank = rank(one).cmp(&rank(other));
        by_rank.then_with(|| by_name(&one.name, &other.name))
    });
    vaults.into_iter()
}

/// How often each title is there. Several Items called "WordPress" need the one thing that differs.
pub(super) struct Titles(HashMap<String, u32>);

impl Titles {
    pub(super) fn of<'a>(items: impl Iterator<Item = &'a ItemProjection>) -> Self {
        let mut count = HashMap::new();
        for item in items {
            *count.entry(item.data.title().to_lowercase()).or_default() += 1;
        }
        Self(count)
    }

    fn has_twin(&self, title: &str) -> bool {
        self.0.get(&title.to_lowercase()).is_some_and(|it| *it > 1)
    }

    pub(super) fn listed(&self, item: &ItemProjection) -> ListedItem {
        let title = item.data.title();
        let website = website(&item.data);
        ListedItem {
            item_id: item.item_id.clone(),
            vault_id: item.vault_id.clone(),
            category: category(&item.data),
            title: title.to_owned(),
            detail: self.detail(title, &item.data, website.as_deref()),
            website: website.filter(|host| !is_server(host)),
            card: card_scheme(&item.data),
            favorite: item.favorite,
            // What this person wrote waits for an answer, so it is not saved either.
            status: match item.own_version {
                Some(_) => ItemProjectionStatus::Failed,
                None => item.status,
            },
            steps: steps(item),
            deleted_at: item.deleted_at.clone(),
        }
    }

    /// The user name, or the website if it says more than the name does.
    fn detail(
        &self,
        title: &str,
        data: &PublicItemDraft,
        website: Option<&str>,
    ) -> Option<ItemDetail> {
        let says_more = website.filter(|website| {
            let name = plain(title);
            let first = words_in(&name).next().unwrap_or_default();
            !is_service(website) && !plain(website).contains(first)
        });
        if let Some(website) = says_more.filter(|_| self.has_twin(title)) {
            return Some(ItemDetail::Text {
                value: website.to_owned(),
            });
        }
        whose(data).or_else(|| {
            website.map(|website| ItemDetail::Text {
                value: website.to_owned(),
            })
        })
    }
}

/// A server and not a website of its own: its address does not tell whose it is.
fn is_service(host: &str) -> bool {
    host.starts_with("mail.") || is_server(host)
}

/// An address that no browser opens.
fn is_server(host: &str) -> bool {
    ["ftp.", "sftp.", "ssh.", "db."]
        .iter()
        .any(|service| host.starts_with(service))
}

pub(super) fn category(data: &PublicItemDraft) -> ItemCategory {
    match data {
        PublicItemDraft::Login(_) => ItemCategory::Login,
        PublicItemDraft::SecureNote(_) => ItemCategory::SecureNote,
        PublicItemDraft::CreditCard(_) => ItemCategory::CreditCard,
        PublicItemDraft::Identity(_) => ItemCategory::Identity,
        PublicItemDraft::Authenticator(_) => ItemCategory::Authenticator,
    }
}

pub(super) fn tags(data: &PublicItemDraft) -> &[String] {
    match data {
        PublicItemDraft::Login(value) => &value.editable.tags,
        PublicItemDraft::SecureNote(value) => &value.tags,
        PublicItemDraft::CreditCard(value) => &value.tags,
        PublicItemDraft::Identity(value) => &value.tags,
        PublicItemDraft::Authenticator(value) => &value.tags,
    }
}

pub(super) fn website(data: &PublicItemDraft) -> Option<String> {
    let PublicItemDraft::Login(login) = data else {
        return None;
    };
    host_of(login.url.as_deref()?)
}

/// Most people save an address without what stands in front of it.
pub(super) fn host_of(address: &str) -> Option<String> {
    let address = address.trim();
    let address = if address.starts_with("http") {
        address.to_owned()
    } else {
        format!("https://{address}")
    };
    let host = url::Url::parse(&address).ok()?.host_str()?.to_owned();
    Some(host).filter(|host| !host.is_empty())
}

fn card_scheme(data: &PublicItemDraft) -> Option<CardScheme> {
    let PublicItemDraft::CreditCard(card) = data else {
        return None;
    };
    let number = card.card_number.as_deref()?;
    let digits: String = number.chars().filter(char::is_ascii_digit).collect();
    match super::cards::brand(&digits)? {
        "Visa" => Some(CardScheme::Visa),
        "Mastercard" => Some(CardScheme::Mastercard),
        _ => None,
    }
}

fn filled(value: Option<&String>) -> Option<&str> {
    value
        .map(|value| value.as_str())
        .filter(|value| !value.is_empty())
}

/// Whose Item it is: a user name, the end of a card number, the first line of a note.
fn whose(data: &PublicItemDraft) -> Option<ItemDetail> {
    let text = |value: &str| {
        Some(ItemDetail::Text {
            value: value.to_owned(),
        })
    };
    match data {
        PublicItemDraft::Login(login) => filled(login.username.as_ref()).and_then(text),
        PublicItemDraft::CreditCard(card) => {
            let number = filled(card.card_number.as_ref())?;
            let digits: Vec<char> = number.chars().filter(char::is_ascii_digit).collect();
            let end = digits.iter().skip(digits.len().saturating_sub(4)).collect();
            Some(ItemDetail::CardEnd { value: end })
        }
        PublicItemDraft::Authenticator(code) => filled(code.totp_account_name.as_ref())
            .or(filled(code.totp_issuer.as_ref()))
            .and_then(text),
        PublicItemDraft::Identity(person) => {
            let names = [&person.first_name, &person.last_name];
            let names: Vec<_> = names
                .into_iter()
                .filter_map(|it| filled(it.as_ref()))
                .collect();
            let name = names.join(" ");
            if name == person.title || name.is_empty() {
                let city = person.addresses.first().map(|address| &address.city);
                filled(person.email.as_ref())
                    .or(filled(city))
                    .and_then(text)
            } else {
                text(&name)
            }
        }
        PublicItemDraft::SecureNote(note) => {
            let first = note.note.trim().lines().next()?;
            let first: String = first.chars().take(60).collect();
            Some(first)
                .filter(|first| !first.is_empty())
                .and_then(|first| text(&hide_numbers(&first)))
        }
    }
}

/// The same as words to search for. A card is not found by its number.
pub(super) fn whose_text(data: &PublicItemDraft) -> String {
    let words = |parts: &[&Option<String>]| {
        let parts: Vec<_> = parts.iter().filter_map(|part| part.as_deref()).collect();
        parts.join(" ")
    };
    match data {
        PublicItemDraft::Login(login) => words(&[
            &login.username,
            &login.totp_account_name,
            &login.totp_issuer,
        ]),
        PublicItemDraft::Authenticator(code) => {
            words(&[&code.totp_account_name, &code.totp_issuer])
        }
        PublicItemDraft::Identity(person) => person.email.clone().unwrap_or_default(),
        PublicItemDraft::CreditCard(_) | PublicItemDraft::SecureNote(_) => String::new(),
    }
}

/// Whoever looks at the screen must not read a door code in a list.
pub(super) fn hide_numbers(text: &str) -> String {
    let mut hidden = String::with_capacity(text.len());
    let mut digits = String::new();
    for sign in text.chars().map(Some).chain([None]) {
        match sign.filter(char::is_ascii_digit) {
            Some(digit) => digits.push(digit),
            None => {
                hidden.push_str(if digits.len() < 4 {
                    &digits
                } else {
                    "••••"
                });
                digits.clear();
                hidden.extend(sign);
            }
        }
    }
    hidden
}

/// In the order in which they are asked for. The first is what the main button copies.
pub(super) fn steps(item: &ItemProjection) -> Vec<ItemStep> {
    let data = &item.data;
    let step = |value: Option<&String>, step: ItemStep| filled(value).map(|_| step);
    match data {
        PublicItemDraft::Login(login) => {
            let address = website(data).filter(|host| is_server(host));
            [
                address.map(|_| ItemStep::Address),
                step(login.username.as_ref(), ItemStep::Username),
                step(login.password.as_ref(), ItemStep::Password),
                item.has_totp.then_some(ItemStep::Code),
            ]
            .into_iter()
            .flatten()
            .collect()
        }
        PublicItemDraft::CreditCard(card) => [
            step(card.card_number.as_ref(), ItemStep::Number),
            step(card.expiry_date.as_ref(), ItemStep::Expiry),
            step(card.cvv.as_ref(), ItemStep::Cvv),
        ]
        .into_iter()
        .flatten()
        .collect(),
        PublicItemDraft::Authenticator(_) => item
            .has_totp
            .then_some(ItemStep::Code)
            .into_iter()
            .collect(),
        PublicItemDraft::SecureNote(note) => {
            step(Some(&note.note), ItemStep::Note).into_iter().collect()
        }
        PublicItemDraft::Identity(person) => {
            let has_address = !person.addresses.is_empty();
            has_address
                .then_some(ItemStep::PostalAddress)
                .into_iter()
                .collect()
        }
    }
}
