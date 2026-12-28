//! Canonicalization for identities used by cryptographic protocols.

use unicode_normalization::UnicodeNormalization;
use zeroize::Zeroizing;

/// Normalize an email before using it as an account identifier or KDF salt.
///
/// NFKC comes first, because it makes capitals out of signs that have no lower case themselves, such as the
/// letters for mathematics. It comes again, because lower case can take a character apart. So the result is
/// its own normal form, and one address never has two.
pub fn normalize_email(email: &str) -> String {
    let compatible: String = email.nfkc().collect();
    let lower: String = compatible.to_lowercase().nfkc().collect();
    lower.trim().to_string()
}

/// Normalize an SRP username without changing its case or surrounding bytes.
pub(crate) fn normalize_srp_username(username: &str) -> String {
    username.nfkc().collect()
}

/// One spelling for a master password, because an "ü" is one character on some keyboards and two on
/// others. Nothing is cut off at the ends, but every kind of space becomes the ordinary one.
///
/// `docs/kdf-policy.md` says what happens with characters that the tables of Unicode do not know yet.
pub(crate) fn normalize_password(password: &str) -> Zeroizing<String> {
    // Nothing gets longer than eleven times its length. A text that grows would leave copies behind.
    const MOST_BYTES_PER_BYTE: usize = 11;
    let mut normalized = String::with_capacity(password.len() * MOST_BYTES_PER_BYTE);
    normalized.extend(password.nfkc());
    Zeroizing::new(normalized)
}

/// Whether both open the same Account.
pub fn is_same_password(one: &str, other: &str) -> bool {
    *normalize_password(one) == *normalize_password(other)
}

#[cfg(test)]
mod tests {
    use super::*;
    use unicode_normalization::{char::is_public_assigned, UNICODE_VERSION};

    #[test]
    fn a_password_keeps_everything_but_its_spelling() {
        for (typed, normalized) in [
            ("Gru\u{308}n", "Gr\u{fc}n"),
            ("  two  spaces ", "  two  spaces "),
            // Nothing is cut off, but every kind of space becomes the ordinary one.
            ("\u{a0}one\u{3000}two\u{2009}", " one two "),
            ("Upper and lower", "Upper and lower"),
            ("\u{1f511}\u{fe0f}", "\u{1f511}\u{fe0f}"),
            ("", ""),
        ] {
            assert_eq!(*normalize_password(typed), normalized);
        }
    }

    #[test]
    fn a_password_is_never_copied_to_a_larger_place() {
        let longer = |typed: char| typed.nfkc().map(char::len_utf8).sum::<usize>();
        let mut every = (0..=u32::from(char::MAX)).filter_map(char::from_u32);
        assert!(every.all(|typed| longer(typed) <= 11 * typed.len_utf8()));
        // The character that becomes longest.
        let typed = "\u{fdfa}".repeat(50);
        let normalized = normalize_password(&typed);
        assert_eq!(normalized.len(), typed.len() * 11);
        assert_eq!(normalized.capacity(), typed.len() * 11);
    }

    /// If this fails, newer tables came with an update of `unicode-normalization`. They may spell a
    /// password that somebody has already in another way, and lock them out. Do what
    /// `docs/kdf-policy.md` says before you change the version here.
    #[test]
    fn the_tables_of_unicode_are_the_ones_that_accounts_were_made_with() {
        assert_eq!(UNICODE_VERSION, (18, 0, 0));
        // An unknown character stays as it is, and nothing around it moves past it.
        assert!(!is_public_assigned('\u{378}'));
        let unknown = "u\u{378}\u{308} u\u{308}";
        assert_eq!(*normalize_password(unknown), "u\u{378}\u{308} \u{fc}");
    }

    #[test]
    fn normalize_email_trims_lowercases_and_applies_nfkc() {
        assert_eq!(
            normalize_email("  MU\u{0308}LLER@EXAMPLE.COM  "),
            "müller@example.com"
        );
        assert_eq!(
            normalize_email("ＭＵ̈ＬＬＥＲ＠ＥＸＡＭＰＬＥ．ＣＯＭ"),
            "müller@example.com"
        );
        // The letters for mathematics, and one for physics.
        assert_eq!(
            normalize_email("\u{1d400}lice@example.com"),
            "alice@example.com"
        );
        assert_eq!(
            normalize_email("\u{210c}ans@example.com"),
            "hans@example.com"
        );
    }

    #[test]
    fn a_normalized_email_stays_as_it_is() {
        for sign in (0..=u32::from(char::MAX)).filter_map(char::from_u32) {
            let once = normalize_email(&format!("a{sign}b"));
            assert_eq!(normalize_email(&once), once, "{sign:?}");
            assert_eq!(once.to_lowercase(), once, "{sign:?}");
        }
    }
}
