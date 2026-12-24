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
    let is_local = host == "localhost" || host.ends_with(".localhost");
    if url.scheme() != "https" && !(url.scheme() == "http" && is_local) {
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
    })
}

/// Whether the address of an Item belongs to the same registered domain. Without one, as for
/// `localhost`, only the same host counts.
pub(crate) fn is_same_site(address: &str, host: &str) -> bool {
    let address = match address.contains("://") {
        true => Url::parse(address),
        false => Url::parse(&format!("https://{address}")),
    };
    let Ok(url) = address else { return false };
    let Some(other) = domain_of(&url) else {
        return false;
    };
    other == host || registrable(other).is_some_and(|domain| registrable(host) == Some(domain))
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
    fn an_address_of_the_same_domain_fits() {
        for (address, host, fits) in [
            ("https://www.shop.example/login", "shop.example", true),
            ("shop.example", "login.shop.example", true),
            ("localhost:3000", "localhost", true),
            ("https://mira.github.io", "jonas.github.io", false),
            ("https://shop.co.uk", "bank.co.uk", false),
            ("https://192.0.2.7", "192.0.2.7", false),
            ("", "shop.example", false),
        ] {
            assert_eq!(is_same_site(address, host), fits, "{address} for {host}");
        }
    }
}
