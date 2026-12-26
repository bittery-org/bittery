//! Finding an Item by a few letters. Secret fields are never searched.
use super::item_list::{
    category, hide_numbers, tags, vaults_in_order, website, whose_text, Titles,
};
use super::logins::is_here;
use super::shown_items::ShownItems;
use super::*;
use crate::{
    found_text::{
        by_name, fits, has_no_spaces, is_enough, letters_apart, plain, query_words, words_in,
        words_of,
    },
    protocol::{HitReason, ItemHit, ItemSearchResult, ListedItem, PublicItemDraft, VaultHit},
    CustomField, CustomFieldKind, ItemCategory, VaultProjection,
};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

/// More than this nobody reads. Another letter helps more.
const MOST_HITS: usize = 60;
const MOST_VAULTS: usize = 6;
const MOST_TAGS: usize = 3;
const MOST_DELETED: usize = 3;
const MOST_NEAR: usize = 3;
/// So much of a note stands in front of what was found.
const LEAD: usize = 14;
const TAIL: usize = 60;

/// What can be searched of one Item.
struct Entry<'a> {
    item: &'a ItemProjection,
    used: Option<u64>,
    name: String,
    name_words: Vec<String>,
    other_words: Vec<String>,
}

impl Entry<'_> {
    fn title(&self) -> &str {
        self.item.data.title()
    }

    /// A name that begins with it, then a word in the name, then everything else. 0 is no hit.
    fn score(&self, words: &[String]) -> u32 {
        let whole = words.join(" ");
        let begins = |list: &[String], part: &str| list.iter().any(|word| word.starts_with(part));
        if self.name.starts_with(&whole) {
            return 400;
        }
        if begins(&self.name_words, &whole) {
            return 300;
        }
        if self.name.contains(&whole) {
            return 290;
        }
        let in_name = words.iter().filter(|word| begins(&self.name_words, word));
        let in_name = u32::try_from(in_name.count()).unwrap_or(0);
        let is_here =
            |part: &str| begins(&self.name_words, part) || begins(&self.other_words, part);
        // Whoever types a whole address means all of its words.
        let missing = words.iter().filter(|word| !words_in(word).all(is_here));
        let missing: Vec<_> = missing.collect();
        if missing.is_empty() {
            return if words.len() > 1 { 200 + in_name } else { 100 };
        }
        let text = readable_text(&self.item.data);
        let is_there = missing.iter().all(|word| place_in(&text, word).is_some());
        if is_there {
            50
        } else {
            0
        }
    }

    /// How many letters the query is away from the nearest word, times two.
    fn distance(&self, typed: &str, vault_name: &str) -> usize {
        let vault_words = words_of(vault_name);
        let words = self.name_words.iter().chain(&vault_words);
        let length = typed.chars().count();
        let distance = |word: &String| {
            let whole = 2 * letters_apart(typed, word);
            // Somebody is still typing a longer word.
            let begun: String = word.chars().take(length).collect();
            let is_longer = begun.len() < word.len();
            let begun = is_longer.then(|| 2 * letters_apart(typed, &begun) + 1);
            begun.map_or(whole, |begun| whole.min(begun))
        };
        let nearest = words.chain([&self.name]).map(distance).min();
        nearest.unwrap_or(usize::MAX)
    }
}

fn by_use(one: &Entry<'_>, other: &Entry<'_>) -> Ordering {
    let by_use = other.used.cmp(&one.used);
    by_use
        .then_with(|| by_name(one.title(), other.title()))
        .then_with(|| one.item.item_id.cmp(&other.item.item_id))
}

pub(super) fn search(
    shown: &ShownItems,
    vaults: &[VaultProjection],
    query: &str,
    vault_id: Option<&str>,
) -> ItemSearchResult {
    let query = query_words(query).join(" ");
    let query = query.as_str();
    let names: HashMap<_, _> = vaults
        .iter()
        .map(|vault| (vault.vault_id.as_str(), vault.name.as_str()))
        .collect();
    let vault_name = |item: &ItemProjection| names.get(item.vault_id.as_str()).copied();
    let is_known = |item: &&ItemProjection| vault_name(item).is_some();
    let here = || shown.items.iter().filter(is_known).filter(|it| is_here(it));
    let titles = Titles::of(here());
    let entries: Vec<_> = here()
        .map(|item| entry(item, vault_name(item).unwrap_or_default(), shown))
        .collect();
    let (named, rest) = read_short_form(query, vaults);
    let in_named = find(
        &entries,
        &rest,
        Some(&named).filter(|named| !named.is_empty()),
    );
    let is_in_named = !in_named.is_empty();
    let hits = if is_in_named {
        in_named
    } else {
        find(&entries, query, None)
    };
    let marked = if is_in_named { rest.as_str() } else { query };
    let small = plain(query);
    let is_long = small.chars().count() > 1;

    let used_vaults = &shown.last_used.vaults;
    let mut found: Vec<_> = vaults_in_order(vaults)
        .filter(|vault| Some(vault.vault_id.as_str()) != vault_id && !small.is_empty())
        .filter(|vault| named.contains(vault.vault_id.as_str()) || fits(&vault.name, query))
        .collect();
    found.sort_by_key(|vault| {
        let id = vault.vault_id.as_str();
        (
            !named.contains(id),
            !plain(&vault.name).starts_with(&small),
            std::cmp::Reverse(used_vaults.get(id)),
        )
    });
    found.truncate(MOST_VAULTS);
    let mut tags = ranked_tags(here());
    tags.retain(|tag| is_long && plain(tag).starts_with(&small));
    tags.truncate(MOST_TAGS);
    // The short form alone means the Vault. With another word it means something in it.
    let is_place_meant = if !named.is_empty() && (rest.is_empty() || is_in_named) {
        rest.is_empty() && !found.is_empty()
    } else {
        let begins = |vault: &&VaultProjection| plain(&vault.name).starts_with(&small);
        let names_fit = || hits.iter().any(|(entry, _)| fits(entry.title(), query));
        found.iter().any(begins) || (!(found.is_empty() && tags.is_empty()) && !names_fit())
    };

    let as_hit = |(entry, score): &(&Entry<'_>, u32)| ItemHit {
        item: titles.listed(entry.item),
        reason: Some(*score)
            .filter(|score| *score < 200 && !fits(entry.title(), marked))
            // What is in a secure note stands in no list.
            .filter(|_| category(&entry.item.data) != ItemCategory::SecureNote)
            .and_then(|_| reason(&readable_text(&entry.item.data), &query_words(marked))),
    };
    let is_in_vault = |hit: &&(&Entry<'_>, u32)| Some(hit.0.item.vault_id.as_str()) == vault_id;
    let hits_of = |is_wanted: bool| -> (Vec<ItemHit>, u32) {
        let hits = || hits.iter().filter(|hit| is_in_vault(hit) == is_wanted);
        let count = u32::try_from(hits().count()).unwrap_or(u32::MAX);
        (hits().take(MOST_HITS).map(as_hit).collect(), count)
    };
    let (in_vault, here_count) = hits_of(true);
    let (elsewhere, elsewhere_count) = hits_of(false);
    let deleted = shown.items.iter().filter(is_known);
    let deleted = deleted
        .filter(|item| is_long && item.deleted_at.is_some() && fits(item.data.title(), query));
    let deleted: Vec<_> = deleted
        .take(MOST_DELETED)
        .map(|it| titles.listed(it))
        .collect();
    let item_count = |id: &str| here().filter(|item| item.vault_id == id).count();
    let has_nothing = hits.is_empty() && found.is_empty() && tags.is_empty() && deleted.is_empty();
    ItemSearchResult {
        here: in_vault,
        here_count,
        elsewhere,
        elsewhere_count,
        is_place_meant,
        vaults: found
            .iter()
            .map(|vault| VaultHit {
                vault_id: vault.vault_id.clone(),
                is_named: named.contains(vault.vault_id.as_str()),
                item_count: u32::try_from(item_count(&vault.vault_id)).unwrap_or(u32::MAX),
            })
            .collect(),
        tags,
        deleted,
        near: if has_nothing {
            near(&entries, &small, &titles, &names)
        } else {
            Vec::new()
        },
        marked: marked.to_owned(),
    }
}

fn entry<'a>(item: &'a ItemProjection, vault_name: &str, shown: &ShownItems) -> Entry<'a> {
    let title = item.data.title();
    let mut other_words = words_of(vault_name);
    // What is no address of a website is still something that somebody wrote down.
    let written = match &item.data {
        PublicItemDraft::Login(login) => login.url.clone(),
        _ => None,
    };
    let website = website(&item.data).or(written).unwrap_or_default();
    for text in [
        whose_text(&item.data).as_str(),
        &website,
        kind_words(&item.data),
    ] {
        other_words.extend(words_of(text));
    }
    for tag in tags(&item.data) {
        other_words.extend(words_of(tag));
    }
    Entry {
        item,
        used: shown.notes.of_item(&item.item_id),
        name: plain(title),
        name_words: words_of(title),
        other_words,
    }
}

/// What people call each kind, in both languages. Core does not know which one the app shows.
fn kind_words(data: &PublicItemDraft) -> &'static str {
    match category(data) {
        ItemCategory::Login => "login zugang",
        ItemCategory::SecureNote => "note notiz",
        ItemCategory::CreditCard => "credit card kreditkarte karte",
        ItemCategory::Identity => "identity identitaet identitat",
        ItemCategory::Authenticator => "authenticator one-time code einmalcode",
    }
}

fn find<'a, 'b>(
    entries: &'b [Entry<'a>],
    query: &str,
    in_vaults: Option<&HashSet<&str>>,
) -> Vec<(&'b Entry<'a>, u32)> {
    let has_word = |word: &String| words_in(word).next().is_some();
    let words: Vec<_> = query_words(query).into_iter().filter(has_word).collect();
    if words.is_empty() && in_vaults.is_none() {
        return Vec::new();
    }
    let is_there = |entry: &&Entry<'_>| {
        in_vaults.is_none_or(|vaults| vaults.contains(entry.item.vault_id.as_str()))
    };
    let mut hits: Vec<_> = entries
        .iter()
        .filter(is_there)
        .map(|entry| {
            (
                entry,
                if words.is_empty() {
                    100
                } else {
                    entry.score(&words)
                },
            )
        })
        .filter(|(_, score)| *score > 0)
        .collect();
    hits.sort_by(|one, other| other.1.cmp(&one.1).then_with(|| by_use(one.0, other.0)));
    hits
}

/// "ab basic": the Vaults that have one of the words as their short form, and what else was typed.
fn read_short_form<'a>(query: &str, vaults: &'a [VaultProjection]) -> (HashSet<&'a str>, String) {
    let words = query_words(query);
    for word in &words {
        let is_named = |vault: &&VaultProjection| {
            let short_form = vault.short_form.as_deref();
            short_form.is_some_and(|short_form| plain(short_form) == *word)
        };
        let named: HashSet<_> = vaults
            .iter()
            .filter(is_named)
            .map(|vault| vault.vault_id.as_str())
            .collect();
        if !named.is_empty() {
            let rest: Vec<_> = words
                .iter()
                .filter(|other| *other != word)
                .cloned()
                .collect();
            return (named, rest.join(" "));
        }
    }
    (HashSet::new(), query.to_owned())
}

/// "Did you mean": names that are a slip of the finger away.
fn near(
    entries: &[Entry<'_>],
    typed: &str,
    titles: &Titles,
    names: &HashMap<&str, &str>,
) -> Vec<ListedItem> {
    let length = typed.chars().count();
    if length < 3 {
        return Vec::new();
    }
    let most = if length < 5 { 2 } else { 4 };
    let mut near: Vec<_> = entries
        .iter()
        .map(|entry| {
            let vault = names.get(entry.item.vault_id.as_str()).copied();
            (entry.distance(typed, vault.unwrap_or_default()), entry)
        })
        .filter(|(distance, _)| *distance <= most)
        .collect();
    near.sort_by(|one, other| one.0.cmp(&other.0).then_with(|| by_use(one.1, other.1)));
    let mut seen = HashSet::new();
    near.retain(|(_, entry)| seen.insert(entry.title()));
    let near = near.into_iter().take(MOST_NEAR);
    near.map(|(_, entry)| titles.listed(entry.item)).collect()
}

/// Every tag once, the most used first.
pub(super) fn ranked_tags<'a>(items: impl Iterator<Item = &'a ItemProjection>) -> Vec<String> {
    let mut uses: HashMap<&str, usize> = HashMap::new();
    for tag in items.flat_map(|item| tags(&item.data)) {
        *uses.entry(tag).or_default() += 1;
    }
    let mut ranked: Vec<_> = uses.into_iter().collect();
    ranked.sort_by(|one, other| other.1.cmp(&one.1).then_with(|| by_name(one.0, other.0)));
    ranked.into_iter().map(|(tag, _)| tag.to_owned()).collect()
}

/// Notes and fields that are no secret.
fn readable_text(data: &PublicItemDraft) -> Zeroizing<String> {
    let (note, notes, fields): (Option<&String>, Option<&String>, &[CustomField]) = match data {
        PublicItemDraft::Login(it) => {
            let it = &it.editable;
            (it.note.as_ref(), it.notes.as_ref(), &it.custom_fields)
        }
        PublicItemDraft::SecureNote(it) => (Some(&it.note), it.notes.as_ref(), &it.custom_fields),
        PublicItemDraft::CreditCard(it) => (None, it.notes.as_ref(), &it.custom_fields),
        PublicItemDraft::Identity(it) => (None, it.notes.as_ref(), &it.custom_fields),
        PublicItemDraft::Authenticator(it) => (None, it.notes.as_ref(), &it.custom_fields),
    };
    let mut text = Zeroizing::new(String::new());
    let mut add = |part: &str| {
        let words = part.split_whitespace();
        for (index, word) in words.enumerate() {
            let between = if index > 0 { " " } else { " · " };
            if !text.is_empty() {
                text.push_str(between);
            }
            text.push_str(word);
        }
    };
    for part in note.into_iter().chain(notes) {
        add(part);
    }
    for field in fields {
        if field.field_type != CustomFieldKind::Password {
            add(&Zeroizing::new(format!("{} {}", field.label, field.value)));
        }
    }
    text
}

/// Where a word begins with this, counted in letters.
fn place_in(text: &str, part: &str) -> Option<usize> {
    if !is_enough(part) {
        return None;
    }
    let part: Vec<char> = part.chars().collect();
    let small = Zeroizing::new(plain(text));
    let small: Vec<char> = small.chars().collect();
    // A letter that became two would put every mark in the wrong place.
    if small.len() != text.chars().count() {
        return None;
    }
    let is_begin =
        |at: usize| at == 0 || has_no_spaces(small[at]) || !small[at - 1].is_alphanumeric();
    (0..small.len()).find(|at| is_begin(*at) && small[*at..].starts_with(&part))
}

fn reason(text: &str, words: &[String]) -> Option<HitReason> {
    let (at, length) = words
        .iter()
        .find_map(|word| Some((place_in(text, word)?, word.chars().count())))?;
    let signs: Vec<char> = text.chars().collect();
    let from = if at < LEAD {
        0
    } else {
        let gap = signs[..=at - 8].iter().rposition(|sign| *sign == ' ');
        gap.map_or(0, |gap| gap + 1)
    };
    let part =
        |from: usize, to: usize| -> String { signs[from..to.min(signs.len())].iter().collect() };
    let start = if from > 0 { "… " } else { "" };
    Some(HitReason {
        before: format!("{start}{}", hide_numbers(&part(from, at))),
        found: part(at, at + length),
        after: hide_numbers(&part(at + length, at + length + TAIL)),
    })
}
