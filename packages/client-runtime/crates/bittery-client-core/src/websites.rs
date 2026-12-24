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
    /// Another host of the same registered domain.
    SameDomain,
}

/// A saved address that does not fit, but whose name is in the one of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Likeness {
    /// Perhaps a fake.
    Similar,
    /// The same name, as with `.de` and `.com`. That is no reason to warn.
    OtherEnding,
}

/// A shorter name is in too many others.
const TELLING_NAME: usize = 5;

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
        let place = |url: &Url| {
            (
                url.host_str().map(str::to_owned),
                url.port_or_known_default(),
            )
        };
        return (place(&saved) == place(page)).then_some(Fit::Exact);
    };
    if one == other {
        return Some(Fit::Exact);
    }
    (registrable(one) == registrable(other)).then_some(Fit::SameDomain)
}

/// Whether the login was saved with encryption and this page has none.
pub(crate) fn loses_encryption(address: &str, page: &Url) -> bool {
    let is_local = page.host_str().is_some_and(is_local);
    page.scheme() == "http" && !is_local && address.trim().starts_with("https://")
}

/// Compares the names in front of the ending. Only for an address that does not fit.
pub(crate) fn likeness(address: &str, page: &Url) -> Option<Likeness> {
    let saved = saved(address, page)?;
    let saved = name_of(registered_host(&saved)?)?;
    let shown = name_of(registered_host(page)?)?;
    if saved.chars().count() < TELLING_NAME {
        return None;
    }
    if saved == shown {
        return Some(Likeness::OtherEnding);
    }
    let is_inside = format!("-{shown}-").contains(&format!("-{saved}-"));
    let is_similar =
        is_inside || differs_by_one_letter(&saved, &shown) || skeleton(&saved) == skeleton(&shown);
    is_similar.then_some(Likeness::Similar)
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

/// The host of a registered domain. With `www.` in front it is the same address.
fn registered_host(url: &Url) -> Option<&str> {
    let host = domain_of(url).filter(|host| registrable(host).is_some())?;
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
        use Likeness::{OtherEnding, Similar};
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
                Err(Some(OtherEnding)),
            ),
            (
                "https://leine-bank.de",
                "https://leine-bankett.de/",
                Err(None),
            ),
            (
                "https://leine-bank.de",
                "https://leine-bank.de.evil.example/",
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
    fn only_a_login_saved_with_encryption_can_lose_it() {
        let loses = |saved, shown| loses_encryption(saved, &page(shown).unwrap());
        assert!(loses("https://shop.example", "http://shop.example/"));
        assert!(!loses("https://shop.example", "https://shop.example/"));
        assert!(!loses("http://shop.example", "http://shop.example/"));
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
