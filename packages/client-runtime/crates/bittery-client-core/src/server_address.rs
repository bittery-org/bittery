//! The address of a Server as people pass it on: where it is, and behind the `#` the secret part that
//! opens it. See ADR 0018.
//!
//! An Account belongs to the first half alone. The secret is kept beside it, goes to that Server in a
//! header, and into the address of a picture only as a key that opens nothing else.
use crate::{auth_http::normalize_server_url, RuntimeError, SecretString};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use url::Url;

pub(crate) const DOOR_HEADER: &str = "Bittery-Door";
/// A Server inside Desktop. This origin has no listener that another client could reach.
pub const LOCAL_ORIGIN: &str = "http://127.0.0.1:0";
/// The page of Web that takes the secret.
const PAGE: &str = "/open";
/// The Server has the same three, see `domains/door` there.
const ALPHABET: &[u8] = b"23456789abcdefghjkmnpqrstuvwxyz";
const LENGTH: usize = 20;
const PICTURES: &[u8] = b"bittery-door-pictures-v1";

/// SHA-256 of the DER SubjectPublicKeyInfo of the leaf certificate.
pub type TlsPin = [u8; 32];

/// Keep the fragment together in Account storage. Only the twenty signs open the door.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "SecretString", into = "SecretString")]
pub(crate) struct DoorSecret {
    secret: SecretString,
    pub(crate) pin: Option<TlsPin>,
}

impl TryFrom<SecretString> for DoorSecret {
    type Error = &'static str;

    fn try_from(value: SecretString) -> Result<Self, Self::Error> {
        Self::parse(&value).ok_or("invalid Server address fragment")
    }
}

impl From<DoorSecret> for SecretString {
    fn from(door: DoorSecret) -> Self {
        match door.pin {
            Some(pin) => format!("{}?pin={}", &*door.secret, hex::encode(pin)).into(),
            None => door.secret,
        }
    }
}

impl DoorSecret {
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let (text, pin) = match text.split_once('?') {
            Some((secret, options)) => {
                let key = options.strip_prefix("pin=")?;
                let mut pin = [0; 32];
                hex::decode_to_slice(key, &mut pin).ok()?;
                (secret, Some(pin))
            }
            None => (text, None),
        };
        let signs = text.trim().bytes().filter(|byte| *byte != b'-');
        let signs: Vec<u8> = signs.map(|byte| byte.to_ascii_lowercase()).collect();
        let is_secret = signs.len() == LENGTH && signs.iter().all(|it| ALPHABET.contains(it));
        let secret = String::from_utf8(signs).ok().filter(|_| is_secret)?;
        Some(Self {
            secret: secret.into(),
            pin,
        })
    }

    /// As people see it and as a request carries it: `k7qm-x2pd-9rtw-h4vz-c3nb`.
    pub(crate) fn shown(&self) -> String {
        let groups: Vec<_> = (0..LENGTH)
            .step_by(4)
            .map(|at| &self.secret[at..at + 4])
            .collect();
        groups.join("-")
    }

    fn picture_key(&self) -> String {
        let mut key = Hmac::<Sha256>::new_from_slice(self.secret.as_bytes())
            .expect("HMAC takes a key of any length");
        key.update(PICTURES);
        hex::encode(key.finalize().into_bytes())
    }
}

/// What somebody typed or pasted, taken apart.
pub struct ServerAddress {
    pub url: Url,
    pub(crate) door: Option<DoorSecret>,
}

impl ServerAddress {
    /// Also reads the link of an Invitation, whose token stands behind the secret.
    pub fn parse(text: &str, insecure_confirmed: bool) -> Result<Self, RuntimeError> {
        let (place, behind) = text.trim().split_once('#').unwrap_or((text, ""));
        let mut url = normalize_server_url(place, insecure_confirmed)?;
        if let Some(prefix) = url.path().strip_suffix(PAGE).map(str::to_owned) {
            url.set_path(if prefix.is_empty() { "/" } else { &prefix });
        }
        let door = DoorSecret::parse(behind.split('/').next().unwrap_or_default());
        // Never reinterpret a damaged pairing link as an ordinary, system-trusted address.
        if behind.contains('?')
            && (url.scheme() != "https"
                || door.as_ref().and_then(|it| it.pin).is_none()
                || behind.contains('/'))
        {
            return Err(RuntimeError::new(
                crate::RuntimeErrorCode::AuthenticationUnavailable,
                "invalid Server key or address",
            ));
        }
        Ok(Self { url, door })
    }

    pub fn whole(&self) -> String {
        whole_address(self.url.as_str(), self.door.as_ref())
    }

    pub fn header(&self) -> Option<(&'static str, SecretString)> {
        self.door
            .as_ref()
            .map(|door| (DOOR_HEADER, door.shown().into()))
    }

    pub fn tls_pin(&self) -> Option<TlsPin> {
        self.door.as_ref()?.pin
    }
}

/// Only the address leaves this step, even when the code was on an Emergency Kit.
pub(crate) fn read_code(text: &str) -> Option<SecretString> {
    let text = text.trim();
    if let Some(kit) = crate::emergency_kit::read(text) {
        return Some(kit.server_url.into());
    }
    if text.len() > 2048 || !text.starts_with("https://") || !text.contains("/open#") {
        return None;
    }
    let address = ServerAddress::parse(text, false).ok()?;
    address.door.as_ref()?;
    Some(address.whole().into())
}

/// The two halves put together again, or only the first one when this Device knows no secret.
pub(crate) fn whole_address(server_url: &str, door: Option<&DoorSecret>) -> String {
    let base = server_url.trim_end_matches('/');
    match door {
        Some(door) => {
            let mut address = format!("{base}{PAGE}#{}", door.shown());
            if let Some(pin) = door.pin {
                address.push_str("?pin=");
                address.push_str(&hex::encode(pin));
            }
            address
        }
        None => base.to_owned(),
    }
}

/// What a picture of this Server needs behind its address, because an `<img>` sends no header.
pub(crate) fn picture_key(door: Option<&DoorSecret>) -> Option<String> {
    door.map(DoorSecret::picture_key)
}

pub(crate) fn is_picture(url: &Url, server_url: &str) -> bool {
    let server = server_url.trim_end_matches('/');
    ["/cdn/", "/favicon/"]
        .iter()
        .any(|path| url.as_str().starts_with(&format!("{server}{path}")))
}

/// Present a known direct route as the stable Account origin, so the host sends it
/// through Core's picture transport even after the laptop changes address again.
pub(crate) fn account_picture(
    picture: &mut Option<String>,
    server: &str,
    routes: &[String],
    key: Option<&str>,
) {
    if let Some(address) = picture.as_mut() {
        if let Ok(url) = Url::parse(address) {
            if let Some(route) = routes.iter().find(|route| is_picture(&url, route)) {
                *address = address.replacen(route, server, 1);
            }
        }
    }
    open_picture(picture, server, key);
}

/// Adds the key to a picture that comes from this Server, and to no address of anybody else. The storage
/// may stand below the same name, so the path counts as well.
pub(crate) fn open_picture(picture: &mut Option<String>, server_url: &str, key: Option<&str>) {
    let Some((address, key)) = picture.as_mut().zip(key) else {
        return;
    };
    let Ok(mut url) = Url::parse(address) else {
        return;
    };
    if is_picture(&url, server_url) && url.query_pairs().all(|(name, _)| name != "k") {
        url.query_pairs_mut().append_pair("k", key);
        *address = url.into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "k7qm-x2pd-9rtw-h4vz-c3nb";

    #[test]
    fn a_whole_address_falls_apart_and_comes_together_again() {
        for (text, url) in [
            (
                "https://vault.example.test/open#",
                "https://vault.example.test/",
            ),
            ("vault.example.test/open#", "https://vault.example.test/"),
            (
                "https://vault.example.test:8443/bittery/open#",
                "https://vault.example.test:8443/bittery",
            ),
            // Somebody pasted the secret behind the short address.
            (
                "https://vault.example.test/#",
                "https://vault.example.test/",
            ),
        ] {
            for behind in [
                SECRET.to_owned(),
                format!("{SECRET}/invitation-token"),
                SECRET.replace('-', "").to_uppercase(),
            ] {
                let address = ServerAddress::parse(&format!(" {text}{behind} "), false).unwrap();
                assert_eq!(address.url.as_str(), url, "{text}");
                let door = address.door.as_ref();
                assert_eq!(door.unwrap().shown(), SECRET);
                let whole = whole_address(address.url.as_str(), door);
                assert_eq!(
                    whole,
                    format!("{}/open#{SECRET}", url.trim_end_matches('/'))
                );
            }
        }
    }

    #[test]
    fn a_link_that_was_cut_off_has_no_secret() {
        for text in [
            "https://vault.example.test",
            "https://vault.example.test/open",
            "https://vault.example.test/open#",
            "https://vault.example.test/open#k7qm-x2pd-9rtw",
            "https://vault.example.test/open#k7qm-x2pd-9rtw-h4vz-c3n1",
        ] {
            let address = ServerAddress::parse(text, false).unwrap();
            assert_eq!(
                address.url.as_str(),
                "https://vault.example.test/",
                "{text}"
            );
            assert!(address.door.is_none(), "{text}");
        }
    }

    /// The Server derives the same one, see `door_tests.rs` there.
    #[test]
    fn the_key_for_pictures_stays_the_same_and_goes_to_no_other_host() {
        let door = DoorSecret::parse(SECRET);
        let key = "e6e5a551348a42fa58c64124e27c137528124eb871d3bba04fcb5ddc3f13773d";
        assert_eq!(picture_key(door.as_ref()).as_deref(), Some(key));
        let server = "https://vault.example.test";
        let opened = |picture: &str| {
            let mut picture = Some(picture.to_owned());
            open_picture(&mut picture, server, Some(key));
            picture.unwrap()
        };
        let own = "https://vault.example.test/cdn/teams/a/b.png";
        assert_eq!(opened(own), format!("{own}?k={key}"));
        for foreign in [
            "https://storage.example.test/cdn/teams/a/b.png",
            "https://vault.example.test.evil.test/cdn/teams/a/b.png",
            "http://vault.example.test/cdn/teams/a/b.png",
            "https://vault.example.test/bittery-storage/teams/a/b.png",
            "https://vault.example.test/cdn/../bittery-storage/a/b.png",
            "https://vault.example.test@evil.test/cdn/teams/a/b.png",
        ] {
            assert_eq!(opened(foreign), foreign);
        }
        let mut without = Some(own.to_owned());
        open_picture(&mut without, server, None);
        assert_eq!(without.as_deref(), Some(own));
    }
}
