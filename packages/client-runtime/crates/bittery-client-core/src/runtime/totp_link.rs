//! Reads `otpauth://totp/Service:name?secret=…`, as a website shows it for one-time codes.
use super::item_form::totp_key;
use crate::{protocol::TotpSetup, TotpAlgorithm, TotpDigits};
use percent_encoding::percent_decode_str;
use url::Url;

/// Whether a custom field holds the key of one-time codes. An import keeps a second one there, and one for codes
/// that Bittery cannot make. `share-preview.tsx` has the same rule.
pub(super) fn is_key(value: &str) -> bool {
    let scheme = value.trim_start().split_once("://");
    scheme.is_some_and(|(scheme, _)| {
        let mut known = ["otpauth", "otpauth-migration", "steam"].iter();
        known.any(|known| scheme.eq_ignore_ascii_case(known))
    })
}

/// `None` for whatever sets up no codes that Bittery can make.
pub(super) fn read(link: &str) -> Option<TotpSetup> {
    let link = Url::parse(link.trim()).ok()?;
    let is_totp = link.host_str()?.eq_ignore_ascii_case("totp");
    if link.scheme() != "otpauth" || !is_totp {
        return None;
    }
    let value = |name: &str| {
        let mut pairs = link.query_pairs();
        pairs.find_map(|(key, value)| (key == name).then(|| value.into_owned()))
    };
    let filled = |text: &str| Some(text.trim().to_owned()).filter(|text| !text.is_empty());
    let label = percent_decode_str(link.path().trim_start_matches('/'));
    let label = label.decode_utf8().ok()?;
    let (service, name) = match label.split_once(':') {
        Some((service, name)) => (filled(service), filled(name)),
        None => (None, filled(&label)),
    };
    let algorithm = value("algorithm").unwrap_or_default().to_uppercase();
    Some(TotpSetup {
        secret: totp_key(&value("secret")?)?,
        issuer: value("issuer").and_then(|it| filled(&it)).or(service),
        account_name: name,
        algorithm: match algorithm.as_str() {
            "SHA256" => TotpAlgorithm::Sha256,
            "SHA512" => TotpAlgorithm::Sha512,
            _ => TotpAlgorithm::Sha1,
        },
        digits: match value("digits").as_deref() {
            Some("7") => TotpDigits::Seven,
            Some("8") => TotpDigits::Eight,
            _ => TotpDigits::Six,
        },
        period: value("period")
            .and_then(|it| it.parse().ok())
            .filter(|period| *period > 0)
            .unwrap_or(30),
    })
}
