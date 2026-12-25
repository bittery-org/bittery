//! Guesses a website from a name and a name from a website, for a new Item.
use super::create_share::is_email;
use super::logins::is_here;
use super::shown_items::ShownItems;
use super::*;
use crate::protocol::{ItemSuggestions, PublicItemDraft, WrittenLine};
use std::collections::HashMap;

/// What many people have an account at. The name leads to the address, and the address to the name.
const SERVICES: &str = "\
adobe.com:Adobe airbnb.com:Airbnb amazon.com:Amazon apple.com:Apple atlassian.com:Atlassian
audible.com:Audible booking.com:Booking.com bvg.de:BVG canva.com:Canva cloudflare.com:Cloudflare
commerzbank.de:Commerzbank dazn.com:DAZN deezer.com:Deezer dhl.de:DHL discord.com:Discord
disneyplus.com:Disney+ docker.com:Docker dropbox.com:Dropbox duolingo.com:Duolingo ebay.com:eBay
etsy.com:Etsy facebook.com:Facebook figma.com:Figma github.com:GitHub gitlab.com:GitLab google.com:Google
hetzner.com:Hetzner ikea.com:IKEA instagram.com:Instagram ionos.com:IONOS klarna.com:Klarna
kleinanzeigen.de:Kleinanzeigen komoot.com:komoot lidl.de:Lidl linkedin.com:LinkedIn
lufthansa.com:Lufthansa mailbox.org:mailbox.org mailchimp.com:Mailchimp microsoft.com:Microsoft
mozilla.org:Mozilla n26.com:N26 netflix.com:Netflix nintendo.com:Nintendo notion.so:Notion o2.de:o2
openai.com:OpenAI openstreetmap.org:OpenStreetMap otto.de:OTTO paypal.com:PayPal pinterest.com:Pinterest
playstation.com:PlayStation proton.me:Proton reddit.com:Reddit rewe.de:REWE ryanair.com:Ryanair
samsung.com:Samsung shopify.com:Shopify signal.org:Signal slack.com:Slack sonos.com:Sonos
soundcloud.com:SoundCloud spotify.com:Spotify steampowered.com:Steam stripe.com:Stripe
sumup.com:SumUp telegram.org:Telegram tiktok.com:TikTok trello.com:Trello twitch.tv:Twitch uber.com:Uber
udemy.com:Udemy vinted.com:Vinted vodafone.de:Vodafone wetransfer.com:WeTransfer whatsapp.com:WhatsApp
wikipedia.org:Wikipedia wise.com:Wise xing.com:XING youtube.com:YouTube zalando.com:Zalando zoom.us:Zoom";

/// So many addresses are worth a choice.
const MOST_ADDRESSES: usize = 2;
/// How much more an address counts that is used in the same Vault.
const SAME_VAULT: usize = 3;

struct Service {
    words: Vec<String>,
    name: String,
    website: String,
}

/// `https://www.Netflix.com/browse` is `netflix.com`.
fn host_of(address: &str) -> String {
    let address = address.trim().to_lowercase();
    let host = address
        .strip_prefix("https://")
        .or(address.strip_prefix("http://"))
        .unwrap_or(&address);
    let host = host.strip_prefix("www.").unwrap_or(host);
    host.split(['/', '?', '#'])
        .next()
        .unwrap_or_default()
        .into()
}

/// Whether somebody has written an address to its end.
pub(super) fn is_website(text: &str) -> bool {
    let host = host_of(text);
    let is_part = |part: &str| !part.is_empty() && !part.contains([' ', ':']);
    host.rsplit_once('.').is_some_and(|(front, end)| {
        let is_end = end.len() > 1 && end.bytes().all(|sign| sign.is_ascii_lowercase());
        is_end && front.split('.').all(is_part) && !front.contains(char::is_whitespace)
    })
}

fn words_of(text: &str) -> Vec<String> {
    let text = text.to_lowercase();
    let is_sign = |sign: char| sign.is_alphabetic() || sign.is_ascii_digit() || sign == '+';
    let words = text.split(|sign| !is_sign(sign));
    words.filter(|it| !it.is_empty()).map(Into::into).collect()
}

/// The name in front of the ending: `proton` for `account.proton.me`.
fn own_name(host: &str) -> &str {
    host.rsplit('.').nth(1).unwrap_or(host)
}

struct Naming(Vec<Service>);

impl Naming {
    /// What the Account has already comes first: its addresses are the ones that this person uses.
    fn of<'a>(known: impl Iterator<Item = (&'a str, &'a str)>) -> Self {
        let mut services: Vec<Service> = Vec::new();
        let mut places: HashMap<String, usize> = HashMap::new();
        for (title, url) in known {
            if !is_website(url) || is_website(title) {
                continue;
            }
            let service = Service {
                words: words_of(title),
                name: title.to_owned(),
                website: host_of(url),
            };
            match places.get(&title.to_lowercase()) {
                Some(place) => services[*place] = service,
                None => {
                    places.insert(title.to_lowercase(), services.len());
                    services.push(service);
                }
            }
        }
        for (website, name) in SERVICES
            .split_whitespace()
            .filter_map(|service| service.split_once(':'))
        {
            if !places.contains_key(&name.to_lowercase()) {
                services.push(Service {
                    words: words_of(name),
                    name: name.to_owned(),
                    website: website.to_owned(),
                });
            }
        }
        services.retain(|service| !service.words.is_empty());
        services.sort_by_key(|service| std::cmp::Reverse(service.words.len()));
        Self(services)
    }

    /// Only whole words count, and "Google Ads" wins over "Google".
    fn service_in(&self, text: &str) -> Option<&Service> {
        let words = words_of(text);
        let is_in = |service: &&Service| {
            let mut places = words.windows(service.words.len());
            places.any(|place| place == service.words)
        };
        self.0.iter().find(is_in)
    }

    fn website_for(&self, name: &str) -> String {
        if is_website(name) {
            return host_of(name);
        }
        let service = self.service_in(name);
        service.map_or_else(String::new, |service| service.website.clone())
    }

    fn name_for(&self, website: &str) -> String {
        if !is_website(website) {
            return String::new();
        }
        let host = host_of(website);
        let known = self.0.iter().find(|service| service.website == host);
        if let Some(service) = known.or_else(|| self.service_in(own_name(&host))) {
            return service.name.clone();
        }
        let mut letters = own_name(&host).chars();
        let first = letters.next().into_iter().flat_map(char::to_uppercase);
        first.chain(letters).collect()
    }
}

/// The addresses that somebody signs in with most. The ones used in this Vault count more.
fn frequent_addresses<'a>(
    logins: impl Iterator<Item = (&'a str, &'a str)>,
    vault_id: &str,
) -> Vec<String> {
    let mut uses: Vec<(&str, usize)> = Vec::new();
    for (address, vault) in logins.filter(|(address, _)| is_email(address)) {
        let weight = if vault == vault_id { SAME_VAULT } else { 1 };
        match uses.iter_mut().find(|(known, _)| *known == address) {
            Some((_, count)) => *count += weight,
            None => uses.push((address, weight)),
        }
    }
    uses.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    let addresses = uses.into_iter().take(MOST_ADDRESSES);
    addresses.map(|(address, _)| address.to_owned()).collect()
}

/// `Visa 4242`. The end tells two cards apart, once it is written.
fn card_title(number: &str) -> String {
    let digits: String = number.chars().filter(char::is_ascii_digit).collect();
    let Some(brand) = super::cards::brand(&digits) else {
        return String::new();
    };
    match digits.len() {
        0..=14 => brand.to_owned(),
        length => format!("{brand} {}", &digits[length - 4..]),
    }
}

fn suggestions(written: &WrittenLine, naming: &Naming) -> ItemSuggestions {
    let mut guess = ItemSuggestions::default();
    match written {
        WrittenLine::LoginTitle { text } => {
            guess.website = Some(naming.website_for(text));
            guess.title = is_website(text).then(|| naming.name_for(text));
        }
        WrittenLine::Website { text } => guess.title = Some(naming.name_for(text)),
        WrittenLine::CardNumber { text } => guess.title = Some(card_title(text)),
        WrittenLine::IdentityTitle { text } => {
            let words: Vec<_> = text.split_whitespace().collect();
            let (last, first) = match words.split_last() {
                Some((last, first)) if !first.is_empty() => (*last, first),
                _ => ("", &words[..]),
            };
            guess.first_name = Some(first.join(" "));
            guess.last_name = Some(last.to_owned());
        }
        WrittenLine::PersonName {
            first_name,
            last_name,
        } => guess.title = Some(format!("{first_name} {last_name}").trim().to_owned()),
    }
    guess
}

impl Runtime {
    pub(super) fn suggest_item_values(
        &self,
        account_id: &AccountId,
        vault_id: &str,
        written: Option<&WrittenLine>,
    ) -> Answer {
        self.about_the_shown(account_id, |shown, state| {
            let logins = || known_logins(shown, state);
            let naming = Naming::of(
                logins()
                    .filter_map(|(login, _)| Some((login.title.as_str(), login.url.as_deref()?))),
            );
            let names =
                logins().filter_map(|(login, vault)| Some((login.username.as_deref()?, vault)));
            let suggestions = ItemSuggestions {
                usernames: frequent_addresses(names, vault_id),
                ..written.map_or_else(Default::default, |line| suggestions(line, &naming))
            };
            Ok(RuntimeResponse::ItemValuesSuggested { suggestions })
        })
    }
}

impl Runtime {
    /// Also what waits to be sent and what does not open here. All of it goes with the Vault.
    pub(super) fn count_vault_items(&self, account_id: &AccountId, vault_id: &str) -> Answer {
        self.about_the_shown(account_id, |_, state| {
            if state.vault(vault_id).is_none() {
                return Err(RuntimeError::new(
                    RuntimeErrorCode::AuthorityMissing,
                    "there is no such Vault",
                ));
            }
            // The last change of an Item says where it is.
            let mut changes: Vec<_> = state.waiting().collect();
            changes.sort_by_key(|change| change.position);
            let changes: HashMap<_, _> = changes
                .into_iter()
                .filter(|change| change.overlay.is_some())
                .filter_map(|change| Some((change.target.item_id()?, change)))
                .collect();
            let settled = state
                .items
                .values()
                .filter(|item| item.vault_id == vault_id);
            let settled = settled
                .filter(|item| !changes.contains_key(item.id.as_str()))
                .map(|item| item.deleted_at.is_some());
            let changed = changes.values().filter(|it| it.vault_id() == vault_id);
            let changed = changed.filter_map(|change| {
                let overlay = change.overlay.as_ref()?;
                (!overlay.permanently_deleted).then_some(overlay.deleted_at.is_some())
            });
            let imports = state.waiting().filter(|it| it.vault_id() == vault_id);
            let imported: u32 = imports
                .filter_map(|it| it.imported_count().map(u32::from))
                .sum();
            let (trashed, items): (Vec<_>, Vec<_>) =
                settled.chain(changed).partition(|is_trashed| *is_trashed);
            Ok(RuntimeResponse::VaultItemsCounted {
                items: u32::try_from(items.len()).unwrap_or(u32::MAX) + imported,
                trashed: u32::try_from(trashed.len()).unwrap_or(u32::MAX),
            })
        })
    }

    pub(super) fn count_twins(
        &self,
        account_id: &AccountId,
        vault_id: &str,
        category: crate::ItemCategory,
        title: &str,
    ) -> Answer {
        self.about_the_shown(account_id, |shown, _| {
            let title = title.trim().to_lowercase();
            // One letter alone is a name that somebody is still writing.
            let is_a_name = title.chars().count() > 1;
            let is_twin = |item: &&ItemProjection| {
                item.vault_id == vault_id
                    && super::item_list::category(&item.data) == category
                    && item.data.title().trim().to_lowercase() == title
            };
            let items = shown.items.iter().filter(|item| is_here(item));
            let count = items.filter(|item| is_a_name && is_twin(item)).count();
            Ok(RuntimeResponse::TwinsCounted {
                count: u32::try_from(count).unwrap_or(u32::MAX),
            })
        })
    }
}

fn known_logins<'a>(
    shown: &'a ShownItems,
    state: &'a AccountState,
) -> impl Iterator<Item = (&'a crate::protocol::EditableLoginItemData, &'a str)> {
    let items = shown.items.iter().filter(|item| is_here(item));
    let items = items.filter(|item| state.vaults.contains_key(&item.vault_id));
    items.filter_map(|item| match &item.data {
        PublicItemDraft::Login(login) => Some((&login.editable, item.vault_id.as_str())),
        _ => None,
    })
}

#[cfg(test)]
#[path = "naming_tests.rs"]
mod tests;
