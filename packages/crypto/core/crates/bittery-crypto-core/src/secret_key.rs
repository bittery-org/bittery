//! Secret Key Generation
//!
//! Generates a 1Password-style Secret Key in format: A3-XXXXXX-XXXXXX-XXXXX-XXXXX-XXXXX

use rand::Rng;
use zeroize::Zeroizing;

use crate::system_rng;

/// The alphabet of Base32 (RFC 4648)
const CHARSET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// A3-XXXXXX-XXXXXX-XXXXX-XXXXX-XXXXX (34 characters including dashes)
const FORM: KeyForm = KeyForm {
    version: "A3",
    segments: &[6, 6, 5, 5, 5],
};

/// How a key looks that a person writes down: a version, and then segments of random characters.
pub(crate) struct KeyForm {
    pub(crate) version: &'static str,
    pub(crate) segments: &'static [usize],
}

impl KeyForm {
    pub(crate) fn generate(&self) -> String {
        let mut key = self.version.to_string();
        for &length in self.segments {
            let mut bytes = Zeroizing::new(vec![0u8; length]);
            system_rng().fill_bytes(&mut bytes);
            key.push('-');
            key.extend(
                bytes
                    .iter()
                    .map(|&byte| char::from(CHARSET[usize::from(byte) % CHARSET.len()])),
            );
        }
        key
    }

    pub(crate) fn matches(&self, key: &str) -> bool {
        let mut parts = key.split('-');
        parts.next() == Some(self.version)
            && self.segments.iter().all(|&length| {
                parts.next().is_some_and(|segment| {
                    segment.len() == length && segment.bytes().all(|byte| CHARSET.contains(&byte))
                })
            })
            && parts.next().is_none()
    }
}

/// Generate a cryptographically secure Secret Key
pub fn generate_secret_key() -> String {
    FORM.generate()
}

/// Whether this has the format of a Secret Key
pub fn validate_secret_key(secret_key: &str) -> bool {
    FORM.matches(secret_key)
}

/// Get Secret Key hint (first segment for UX display)
///
/// # Arguments
/// * `secret_key` - The full secret key
///
/// # Returns
/// The hint portion (e.g., "A3-ABCDEF")
pub fn get_secret_key_hint(secret_key: &str) -> String {
    let parts: Vec<&str> = secret_key.split('-').collect();
    if parts.len() >= 2 {
        format!("{}-{}", parts[0], parts[1])
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_secret_key_format() {
        let key = generate_secret_key();

        // Check format: A3-XXXXXX-XXXXXX-XXXXX-XXXXX-XXXXX
        assert!(key.starts_with("A3-"));

        let parts: Vec<&str> = key.split('-').collect();
        assert_eq!(parts.len(), 6);
        assert_eq!(parts[0], "A3");
        assert_eq!(parts[1].len(), 6);
        assert_eq!(parts[2].len(), 6);
        assert_eq!(parts[3].len(), 5);
        assert_eq!(parts[4].len(), 5);
        assert_eq!(parts[5].len(), 5);
    }

    #[test]
    fn test_generate_secret_key_unique() {
        let key1 = generate_secret_key();
        let key2 = generate_secret_key();

        assert_ne!(key1, key2);
    }

    #[test]
    fn test_generate_secret_key_valid_charset() {
        let key = generate_secret_key();

        // Remove dashes and version prefix
        let chars: String = key.split('-').skip(1).collect::<Vec<_>>().join("");

        for c in chars.chars() {
            assert!(
                CHARSET.contains(&(c as u8)),
                "Invalid character '{}' in secret key",
                c
            );
        }
    }

    #[test]
    fn test_validate_secret_key_valid() {
        let key = generate_secret_key();
        assert!(validate_secret_key(&key));
    }

    #[test]
    fn test_validate_secret_key_manual() {
        assert!(validate_secret_key("A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2"));
        assert!(validate_secret_key("A3-234567-ABCDEF-GHIJK-LMNOP-QRSTU"));
    }

    #[test]
    fn test_validate_secret_key_invalid() {
        // Wrong prefix
        assert!(!validate_secret_key("B3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2"));

        // Wrong segment length
        assert!(!validate_secret_key("A3-ABCDE-GHIJKL-MNOPQ-RSTUV-WXYZ2"));

        // Invalid characters (0, 1, 8, 9 not in charset)
        assert!(!validate_secret_key("A3-ABC019-GHIJKL-MNOPQ-RSTUV-WXYZ2"));

        // A character whose low byte is an A
        assert!(!validate_secret_key(
            "A3-\u{141}BCDE-GHIJKL-MNOPQ-RSTUV-WXYZ2"
        ));

        // Too few segments, and too many
        assert!(!validate_secret_key("A3-ABCDEF-GHIJKL"));
        assert!(!validate_secret_key(
            "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2-BCDEF"
        ));

        // Empty
        assert!(!validate_secret_key(""));
    }

    #[test]
    fn test_get_secret_key_hint() {
        let key = "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2";
        assert_eq!(get_secret_key_hint(key), "A3-ABCDEF");
    }

    #[test]
    fn test_get_secret_key_hint_empty() {
        assert_eq!(get_secret_key_hint("invalid"), "");
    }
}
