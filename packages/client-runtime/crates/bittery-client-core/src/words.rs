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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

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
