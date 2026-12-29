//! Who a web address belongs to.
//!
//! The Public Suffix List says where a domain ends, also between the customers of one hosting service.
use publicsuffix::{List, Psl as _};
use std::sync::LazyLock;
use url::{Host, Url};

/// `scripts/update-public-suffix-list.mjs` fetches the current one.
static PUBLIC_SUFFIXES: LazyLock<List> = LazyLock::new(|| {
    let list = include_str!("websites/public_suffix_list.dat").parse();
    list.expect("the Public Suffix List that comes along is readable")
});

/// A website that may use passkeys, and the relying party it uses them for.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct RelyingParty {
    /// Exactly as the browser spells it, because the website compares it.
    pub(crate) origin: String,
    pub(crate) id: String,
    pub(crate) page: Url,
}

/// The rule of WebAuthn: a website speaks for its own host or for a domain above it, and never for a
/// public suffix. `None` when it may not have this one.
pub(crate) fn relying_party(origin: &str, claimed: Option<&str>) -> Option<RelyingParty> {
    let url = Url::parse(origin).ok()?;
    // Everything but the origin itself would end up in what is signed.
    if url.origin().ascii_serialization() != origin {
        return None;
    }
    let host = domain_of(&url)?;
    if url.scheme() != "https" && !(url.scheme() == "http" && is_local(host)) {
        return None;
    }
    let id = claimed.unwrap_or(host);
    let is_above = || {
        let below = host.strip_suffix(id);
        below.is_some_and(|below| below.ends_with('.')) && registrable(id).is_some()
    };
    (id == host || is_above()).then(|| RelyingParty {
        origin: origin.to_owned(),
        id: id.to_owned(),
        page: url.clone(),
    })
}

fn is_local(host: &str) -> bool {
    host == "localhost" || host.ends_with(".localhost")
}

/// How a saved address belongs to the page that somebody looks at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Fit {
    Exact,
    /// Another host of the same registered domain, or another port. That can be another service.
    SameDomain,
}

/// A saved address that does not fit, but whose name is in the one of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Likeness {
    /// Perhaps a fake.
    Similar,
    /// The same name, as with `.de` and `.com`, or at a service that names its customers like this. That
    /// is no reason to warn.
    SameName,
}

/// A shorter name is in too many others.
const TELLING_NAME: usize = 5;
/// Of a Vault. A wrong guess only stands first in a question.
const TELLING_WORD: usize = 4;

/// The page that somebody looks at. `None` for one that has no login, like a file.
pub(crate) fn page(address: &str) -> Option<Url> {
    let url = Url::parse(address).ok()?;
    (matches!(url.scheme(), "http" | "https") && url.host().is_some()).then_some(url)
}

/// What is stored when somebody adds this page to a login: the website, and nothing of the page.
pub(crate) fn website(page: &Url) -> String {
    page.origin().ascii_serialization()
}

pub(crate) fn fit(address: &str, page: &Url) -> Option<Fit> {
    let saved = saved(address, page)?;
    let (Some(one), Some(other)) = (registered_host(&saved), registered_host(page)) else {
        // Nobody owns this name, so another port may be somebody else.
        return (server_of(&saved) == server_of(page)).then_some(Fit::Exact);
    };
    // The usual port is written nowhere, with encryption and without.
    if one == other && saved.port() == page.port() {
        return Some(Fit::Exact);
    }
    (registrable(one) == registrable(other)).then_some(Fit::SameDomain)
}

/// Whether the address names exactly this server. Another port or another host of the same domain is
/// another one, and an address with `www.` in front as well.
pub(crate) fn is_same_server(address: &str, page: &Url) -> bool {
    saved(address, page).is_some_and(|saved| server_of(&saved) == server_of(page))
}

fn server_of(url: &Url) -> (Option<&str>, Option<u16>) {
    (url.host_str(), url.port_or_known_default())
}

/// Whether this address leaves open which service it means: nobody owns the name, as in a network at home,
/// and no port is written. A phone names a page like that also if it has one.
pub(crate) fn leaves_port_open(address: &str) -> bool {
    let Some(page) = page(address) else {
        return false;
    };
    // The parsed address does not say whether the usual port was written.
    let (_, rest) = address.split_once("://").unwrap_or_default();
    let place = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let place = place.rsplit(['@', ']']).next().unwrap_or_default();
    let writes_port = place
        .split_once(':')
        .is_some_and(|(_, port)| !port.is_empty());
    registered_host(&page).is_none() && !writes_port
}

/// The same name, whatever the port.
pub(crate) fn has_same_host(address: &str, page: &Url) -> bool {
    saved(address, page).is_some_and(|saved| saved.host() == page.host())
}

/// What stays on this computer needs none.
pub(crate) fn has_encryption(page: &Url) -> bool {
    page.scheme() == "https" || page.host_str().is_some_and(is_local)
}

/// Whether the login was saved with encryption and this page has none. Most people type an address
/// without `https://`, and at a registered domain they mean it.
pub(crate) fn loses_encryption(address: &str, page: &Url) -> bool {
    let is_safe = match address.trim().split_once("://") {
        Some((scheme, _)) => scheme.eq_ignore_ascii_case("https"),
        None => registered_host(page).is_some(),
    };
    is_safe && !has_encryption(page)
}

/// Compares the names. Only for an address that does not fit.
pub(crate) fn likeness(address: &str, page: &Url) -> Option<Likeness> {
    let saved = saved(address, page)?;
    let saved_domain = registrable(registered_host(&saved)?)?;
    let shown_host = registered_host(page)?;
    let saved = name_of(saved_domain)?;
    let shown = name_of(shown_host)?;
    if saved.chars().count() < TELLING_NAME {
        return None;
    }
    let is_similar = saved != shown
        && (has_word(&shown, &saved)
            || differs_by_one_letter(&saved, &shown)
            || skeleton(&saved) == skeleton(&shown));
    // In front of the domain anybody can write what they want. A service calls its customers by their
    // name there, but only a fake brings the ending along.
    let in_front = shown_host.strip_suffix(registrable(shown_host)?)?;
    let has_whole_address = {
        let shown = format!("-{}-", as_words(shown_host));
        let place = shown.find(&format!("-{}-", as_words(saved_domain)));
        place.is_some_and(|place| place < as_words(in_front).len())
    };
    if is_similar || has_whole_address {
        return Some(Likeness::Similar);
    }
    let is_same = saved == shown || has_word(&as_words(in_front), &saved);
    is_same.then_some(Likeness::SameName)
}

/// Whether the name of a Vault, like that of a customer, is in the address: `Müller GmbH` in
/// `intern.mueller.example`.
pub(crate) fn is_named(page: &Url, vault: &str) -> bool {
    let written = |text: &str| {
        let text = text.to_lowercase().replace('ä', "ae").replace('ö', "oe");
        text.replace('ü', "ue").replace('ß', "ss")
    };
    let first = vault.split_whitespace().next().unwrap_or_default();
    let first = written(first);
    let host = registered_host(page).and_then(registrable);
    first.chars().count() >= TELLING_WORD
        && host.is_some_and(|host| has_word(&written(&as_words(host)), &first))
}

/// Who could say that this app belongs to the saved website: its domain, but only if its name is in the
/// name of the package, like `leine-bank.de` in `de.leinebank.app`. So nobody else is asked about it.
#[cfg(feature = "mobile")]
pub(crate) fn hosts_of_app(address: &str, package_name: &str) -> Vec<String> {
    let letters = |text: &str| {
        let letters = text.chars().filter(|sign| sign.is_alphanumeric());
        letters.collect::<String>().to_lowercase()
    };
    let address = address.trim();
    let address = match address.contains("://") {
        true => address.to_owned(),
        false => format!("https://{address}"),
    };
    let hosts = || {
        let page = page(&address)?;
        let host = domain_of(&page)?;
        let (domain, name) = (registrable(host)?, letters(&name_of(host)?));
        let is_in = package_name.split('.').any(|part| letters(part) == name);
        let mut hosts = vec![domain.to_owned(), format!("www.{domain}")];
        if !hosts.iter().any(|it| it == host) {
            hosts.push(host.to_owned());
        }
        is_in.then_some(hosts)
    };
    hosts().unwrap_or_default()
}

/// `leine-bank-de` of `leine-bank.de`, in the letters that a person sees.
fn as_words(host: &str) -> String {
    let (host, _) = idna::domain_to_unicode(host);
    host.replace('.', "-")
}

fn has_word(text: &str, word: &str) -> bool {
    format!("-{text}-").contains(&format!("-{word}-"))
}

/// Somebody may have saved it without `https://`. Then it means the page as it is.
fn saved(address: &str, page: &Url) -> Option<Url> {
    let address = address.trim();
    let url = match address.contains("://") {
        true => Url::parse(address),
        false => Url::parse(&format!("{}://{address}", page.scheme())),
    };
    url.ok()
}

/// Names in a network at home. Every router gives them out anew, so nobody owns one, and each port can be
/// another service. The last one is what a widespread router in Germany calls them.
const AT_HOME: [&str; 7] = [
    "local",
    "lan",
    "home",
    "internal",
    "localdomain",
    "home.arpa",
    "fritz.box",
];

pub(crate) fn is_at_home(host: &str) -> bool {
    AT_HOME.iter().any(|ending| {
        let name = host.strip_suffix(ending);
        name.is_some_and(|name| name.is_empty() || name.ends_with('.'))
    })
}

/// The host of a registered domain. With `www.` in front it is the same address.
fn registered_host(url: &Url) -> Option<&str> {
    let host = domain_of(url).filter(|host| registrable(host).is_some() && !is_at_home(host))?;
    let short = host.strip_prefix("www.");
    Some(
        short
            .filter(|short| registrable(short).is_some())
            .unwrap_or(host),
    )
}

/// `leine-bank` of `login.leine-bank.co.uk`, in the letters that a person sees.
fn name_of(host: &str) -> Option<String> {
    let name = registrable(host)?.split('.').next()?;
    let (name, _) = idna::domain_to_unicode(name);
    Some(name)
}

fn differs_by_one_letter(one: &str, other: &str) -> bool {
    let (one, other): (Vec<_>, Vec<_>) = (one.chars().collect(), other.chars().collect());
    let (short, long) = match one.len() <= other.len() {
        true => (one, other),
        false => (other, one),
    };
    let same = short.iter().zip(&long).take_while(|(a, b)| a == b).count();
    let rest =
        |letters: &[char], skipped: usize| letters[(same + skipped).min(letters.len())..].to_vec();
    match long.len() - short.len() {
        0 => rest(&short, 1) == rest(&long, 1),
        1 => rest(&short, 0) == rest(&long, 1),
        _ => false,
    }
}

/// Two names with the same one look the same.
fn skeleton(name: &str) -> String {
    let alike = unicode_security::skeleton(name).collect::<String>();
    // Unicode keeps these two apart, but nobody does who reads an address.
    alike
        .to_lowercase()
        .replace(['i', '1'], "l")
        .replace('-', "")
}

/// An IP address is no domain and has no relying party.
fn domain_of(url: &Url) -> Option<&str> {
    match url.host()? {
        Host::Domain(domain) if !domain.ends_with('.') => Some(domain),
        _ => None,
    }
}

fn registrable(host: &str) -> Option<&str> {
    let domain = PUBLIC_SUFFIXES.domain(host.as_bytes())?;
    std::str::from_utf8(domain.as_bytes()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(origin: &str, claimed: Option<&str>) -> Option<String> {
        relying_party(origin, claimed).map(|party| party.id)
    }

    #[test]
    fn a_website_speaks_for_itself_and_for_its_domain() {
        for (origin, claimed, expected) in [
            ("https://login.shop.example", None, "login.shop.example"),
            (
                "https://login.shop.example",
                Some("shop.example"),
                "shop.example",
            ),
            ("https://shop.co.uk", Some("shop.co.uk"), "shop.co.uk"),
            ("https://shop.example:8443", None, "shop.example"),
            ("http://localhost:3000", None, "localhost"),
            ("http://app.localhost", None, "app.localhost"),
            // A customer of a hosting service may be a public suffix, and is still itself.
            ("https://github.io", None, "github.io"),
        ] {
            assert_eq!(id(origin, claimed).as_deref(), Some(expected), "{origin}");
        }
    }

    #[test]
    fn a_website_speaks_for_nobody_else() {
        for (origin, claimed) in [
            ("https://shop.example", Some("bank.example")),
            ("https://notshop.example", Some("shop.example")),
            ("https://shop.example", Some("login.shop.example")),
            ("https://shop.example", Some("example")),
            ("https://shop.co.uk", Some("co.uk")),
            ("https://mira.github.io", Some("github.io")),
            ("https://shop.example", Some("")),
            ("https://shop.example", Some(".example")),
            ("https://shop.example", Some("SHOP.example")),
            ("https://shop.example", Some("shop.example.")),
            ("https://shop.example.", None),
            ("http://shop.example", None),
            ("http://localhost.example", None),
            ("https://192.0.2.7", None),
            ("https://[2001:db8::7]", None),
            ("https://shop.example/", None),
            ("https://shop.example/path", None),
            ("https://mira@shop.example", None),
            ("https://SHOP.example", None),
            ("chrome-extension://shop.example", None),
            ("null", None),
            ("", None),
        ] {
            assert_eq!(id(origin, claimed), None, "{origin} as {claimed:?}");
        }
    }

    #[test]
    fn a_login_goes_only_to_the_website_it_was_saved_for() {
        use Fit::{Exact, SameDomain};
        use Likeness::{SameName, Similar};
        for (saved, shown, expected) in [
            // Exactly this address, or another one of the same domain.
            (
                "https://leine-bank.de/login",
                "https://leine-bank.de/",
                Ok(Exact),
            ),
            ("leine-bank.de", "https://www.leine-bank.de/", Ok(Exact)),
            (
                "https://leine-bank.de:8443",
                "https://leine-bank.de/",
                Ok(SameDomain),
            ),
            (
                "leine-bank.de",
                "https://www.leine-bank.de:8443/",
                Ok(SameDomain),
            ),
            (
                "https://leine-bank.de:8443/login",
                "https://leine-bank.de:8443/",
                Ok(Exact),
            ),
            (
                "http://leine-bank.de:80",
                "https://leine-bank.de:443/",
                Ok(Exact),
            ),
            (
                "https://konto.leine-bank.de",
                "https://leine-bank.de/",
                Ok(SameDomain),
            ),
            (
                "https://news.shop.co.uk",
                "https://shop.co.uk/",
                Ok(SameDomain),
            ),
            (
                "https://b\u{fc}cher.example",
                "https://xn--bcher-kva.example/",
                Ok(Exact),
            ),
            // Two customers of one hosting service are strangers.
            (
                "https://mira.github.io",
                "https://jonas.github.io/",
                Err(None),
            ),
            ("https://github.io", "https://mira.github.io/", Err(None)),
            ("https://shop.co.uk", "https://bank.co.uk/", Err(None)),
            ("co.uk", "https://shop.co.uk/", Err(None)),
            // Nobody owns these names, so the port counts.
            ("localhost:3000", "http://localhost:3000/", Ok(Exact)),
            ("http://localhost:3000", "http://localhost:4000/", Err(None)),
            ("http://192.0.2.7", "http://192.0.2.7:80/", Ok(Exact)),
            ("192.0.2.7:8080", "http://192.0.2.7/", Err(None)),
            ("http://192.0.2.7", "http://192.0.2.8/", Err(None)),
            ("http://router", "http://router/", Ok(Exact)),
            ("http://nas.local:5000", "http://nas.local:5000/", Ok(Exact)),
            ("nas.local:5000", "http://nas.local:8096/", Err(None)),
            (
                "http://nas.fritz.box:5000",
                "http://nas.fritz.box:8096/",
                Err(None),
            ),
            ("http://fritz.box", "http://nas.fritz.box/", Err(None)),
            (
                "http://nas.fritz.box:5000",
                "http://drucker.fritz.box:5000/",
                Err(None),
            ),
            // Without a port the usual one is meant.
            ("http://nas.lan", "http://nas.lan:80/", Ok(Exact)),
            ("http://nas.lan", "http://nas.lan:8080/", Err(None)),
            ("nas.home.arpa", "https://nas.home.arpa:443/", Ok(Exact)),
            ("nas.internal", "https://nas.internal:8443/", Err(None)),
            (
                "https://notlocal.example",
                "https://www.notlocal.example/",
                Ok(Exact),
            ),
            // Perhaps a fake.
            (
                "https://leine-bank.de",
                "https://leine-bank-service.de/",
                Err(Some(Similar)),
            ),
            (
                "https://leine-bank.de",
                "https://leine-bamk.de/",
                Err(Some(Similar)),
            ),
            (
                "https://leine-bank.de",
                "https://leinebank.de/",
                Err(Some(Similar)),
            ),
            (
                "https://leine-bank.de",
                "https://leine-banks.com/",
                Err(Some(Similar)),
            ),
            (
                "https://wolkenkiste.de",
                "https://w0lkenk1ste.de/",
                Err(Some(Similar)),
            ),
            (
                "https://modern.example",
                "https://modem.example/",
                Err(Some(Similar)),
            ),
            // Cyrillic letters.
            (
                "https://apfel.de",
                "https://\u{430}\u{440}fel.de/",
                Err(Some(Similar)),
            ),
            // The same name elsewhere, and what only happens to be close.
            (
                "https://leine-bank.de",
                "https://leine-bank.com/",
                Err(Some(SameName)),
            ),
            (
                "https://leine-bank.de",
                "https://leine-bankett.de/",
                Err(None),
            ),
            // The saved name stands in front of a domain that belongs to somebody else. With its ending
            // it wants to look like the real one.
            (
                "https://leine-bank.de",
                "https://leine-bank.de.evil.example/",
                Err(Some(Similar)),
            ),
            (
                "https://konto.leine-bank.de",
                "https://login.leine-bank.de.konto.example/",
                Err(Some(Similar)),
            ),
            (
                "https://leine-bank.de",
                "https://leine-bank-de.konto.example/",
                Err(Some(Similar)),
            ),
            (
                "https://leine-bank.com",
                "https://leine-bank.com-login.example/",
                Err(Some(Similar)),
            ),
            (
                "https://shoppen.co.uk",
                "https://shoppen.co.uk.konto.example/",
                Err(Some(Similar)),
            ),
            // Without it this is also how a company is called at a service that it uses.
            (
                "https://nordlicht.de",
                "https://nordlicht.login-dienst.example/",
                Err(Some(SameName)),
            ),
            (
                "https://nordlicht.de",
                "https://status-nordlicht.seite.example/",
                Err(Some(SameName)),
            ),
            (
                "https://leine-bank.de",
                "https://login.leine-bank.konto.example/",
                Err(Some(SameName)),
            ),
            // The customer of a hosting service has a domain of their own there.
            (
                "https://nordlicht.de",
                "https://nordlicht.github.io/",
                Err(Some(SameName)),
            ),
            (
                "https://leine-bank.co",
                "https://leine-bank.co.uk/",
                Err(Some(SameName)),
            ),
            // Too short, or only a part of a word.
            ("https://gmx.de", "https://gmx.de.konto.example/", Err(None)),
            (
                "https://nordlicht.de",
                "https://nordlichter.konto.example/",
                Err(None),
            ),
            ("https://ente.de", "https://enten.de/", Err(None)),
            ("https://gmx.de", "https://gmx-login.de/", Err(None)),
            ("", "https://leine-bank.de/", Err(None)),
            ("com.example.app", "https://leine-bank.de/", Err(None)),
        ] {
            let shown = page(shown).unwrap();
            let found = fit(saved, &shown).ok_or_else(|| likeness(saved, &shown));
            assert_eq!(found, expected, "{saved} on {shown}");
        }
    }

    #[test]
    fn only_a_name_that_nobody_owns_leaves_its_port_open() {
        for address in [
            "http://nas.home",
            "https://nas.home/login?next=http://nas.home:80",
            "http://localhost",
            "http://192.0.2.7/",
            "http://[2001:db8::7]/",
            "http://mira:secret@router/",
            "http://nas.home:",
        ] {
            assert!(leaves_port_open(address), "{address}");
        }
        for address in [
            "http://nas.home:80",
            "https://nas.home:443/login",
            "http://[2001:db8::7]:80",
            "https://leine-bank.de",
            "http://konto.leine-bank.de/",
            "file:///tmp/a.html",
            "nas.home",
        ] {
            assert!(!leaves_port_open(address), "{address}");
        }
    }

    #[test]
    fn only_a_login_saved_with_encryption_can_lose_it() {
        let loses = |saved, shown| loses_encryption(saved, &page(shown).unwrap());
        assert!(loses("https://shop.example", "http://shop.example/"));
        assert!(!loses("https://shop.example", "https://shop.example/"));
        // Most people leave it out when they type an address.
        assert!(loses("shop.example", "http://shop.example/"));
        assert!(!loses("shop.example", "https://shop.example/"));
        assert!(!loses("http://shop.example", "http://shop.example/"));
        assert!(!loses("localhost:3000", "http://localhost:3000/"));
        assert!(!loses("192.0.2.7", "http://192.0.2.7/"));
        assert!(!loses("router", "http://router/"));
        assert!(!loses("https://localhost", "http://localhost/"));
    }

    #[test]
    fn only_websites_have_logins() {
        for address in [
            "file:///tmp/a.html",
            "about:blank",
            "data:text/html,x",
            "null",
            "",
        ] {
            assert_eq!(page(address), None, "{address}");
        }
    }
}
