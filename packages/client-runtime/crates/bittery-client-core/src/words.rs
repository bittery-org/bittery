//! The word lists of this app. Where they come from is in `words/README.md`.
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

pub(crate) const WORDS: usize = 7_776;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum WordLanguage {
    En,
    De,
}

impl WordLanguage {
    pub(crate) fn tag(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::De => "de",
        }
    }
}

static ENGLISH: LazyLock<Vec<&str>> =
    LazyLock::new(|| include_str!("words/en.txt").lines().collect());
static GERMAN: LazyLock<Vec<&str>> =
    LazyLock::new(|| include_str!("words/de.txt").lines().collect());

pub(crate) fn words(language: WordLanguage) -> &'static [&'static str] {
    match language {
        WordLanguage::En => &ENGLISH,
        WordLanguage::De => &GERMAN,
    }
}

/// A number as words: divided by the length of the list again and again, and each rest is a word. Eight
/// are 103 bits, far more than anybody can search through for a key that looks the same.
pub(crate) fn eight_words(mut number: [u8; 32], language: WordLanguage) -> Vec<String> {
    let mut next = || {
        let mut rest = 0;
        for byte in &mut number {
            let value = rest * 256 + usize::from(*byte);
            *byte = (value / WORDS) as u8;
            rest = value % WORDS;
        }
        words(language)[rest].to_owned()
    };
    (0..8).map(|_| next()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn each_word_is_one_digit_of_the_number() {
        let mut number = [0; 32];
        let value = 5 + WORDS * WORDS * (7_775 + WORDS * 42);
        number[24..].copy_from_slice(&(value as u64).to_be_bytes());
        for language in [WordLanguage::En, WordLanguage::De] {
            let expected = [5, 0, 7_775, 42, 0, 0, 0, 0].map(|index| words(language)[index]);
            assert_eq!(eight_words(number, language), expected);
        }
        // Nothing of the fingerprint is ignored at the front either.
        let highest = eight_words([255; 32], WordLanguage::En);
        assert!(highest.iter().collect::<HashSet<_>>().len() == 8);
    }

    #[test]
    fn both_lists_have_different_words_without_hidden_characters() {
        for language in [WordLanguage::En, WordLanguage::De] {
            let words = words(language);
            assert_eq!(words.len(), WORDS);
            let different: HashSet<_> = words.iter().collect();
            assert_eq!(different.len(), WORDS);
            for word in words {
                let is_typed = |byte: u8| byte.is_ascii_lowercase() || byte == b'-';
                assert!(word.len() >= 3 && word.bytes().all(is_typed), "{word:?}");
                assert!(!word.starts_with('-') && !word.ends_with('-'), "{word:?}");
            }
        }
    }
}
