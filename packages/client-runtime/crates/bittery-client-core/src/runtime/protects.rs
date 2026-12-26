//! What a password protects, as far as the name and the tags of its Item say it. The Web asks
//! `packages/app/src/security/protects.ts`: whoever changes one of them changes the other one too.
use crate::{found_text::plain, protocol::Protects};

enum Part {
    /// Anywhere.
    In(&'static str),
    /// At the beginning of a word.
    Begins(&'static str),
    /// At the end of a word.
    Ends(&'static str),
    Word(&'static str),
    /// Anywhere but after this.
    NotAfter(&'static str, &'static str),
    /// Anywhere but before this.
    NotBefore(&'static str, &'static str),
}

use Part::{Begins, Ends, In, NotAfter, NotBefore, Word};

const PROTECTS: [(Protects, &[Part]); 8] = [
    (
        Protects::Money,
        &[
            In("paypal"),
            NotAfter("daten", "bank"),
            Begins("n26"),
            In("stripe"),
            In("sumup"),
            In("shopify"),
            In("zahlung"),
            In("payment"),
            In("buchhaltung"),
        ],
    ),
    (Protects::Home, &[In("fritz"), In("router")]),
    (
        Protects::Server,
        &[
            In("hetzner"),
            In("ssh"),
            In("ftp"),
            In("docker"),
            In("hosting"),
            In("datenbank"),
            In("database"),
            Ends("nas"),
        ],
    ),
    (
        Protects::Domain,
        &[In("ionos"), In("cloudflare"), In("domain"), In("dns")],
    ),
    (
        Protects::Accounts,
        &[In("google"), In("apple"), NotBefore("mail", "chimp")],
    ),
    (Protects::Code, &[In("github"), In("gitlab"), Word("git")]),
    (
        Protects::Person,
        &[
            In("krankenkasse"),
            In("elster"),
            In("finanzamt"),
            In("versicherung"),
            In("insurance"),
            In("rente"),
        ],
    ),
    (
        Protects::Files,
        &[
            In("dropbox"),
            In("icloud"),
            In("onedrive"),
            In("nextcloud"),
            In("wetransfer"),
        ],
    ),
];

impl Part {
    fn is_in(&self, words: &str) -> bool {
        let is_word = |sign: Option<char>| {
            sign.is_some_and(|sign| sign.is_ascii_alphanumeric() || sign == '_')
        };
        let begins = |at: usize| !is_word(words[..at].chars().next_back());
        let ends = |at: usize, part: &str| !is_word(words[at + part.len()..].chars().next());
        let any = |part: &str, fits: &dyn Fn(usize) -> bool| {
            words.match_indices(part).any(|(at, _)| fits(at))
        };
        match *self {
            In(part) => words.contains(part),
            Begins(part) => any(part, &begins),
            Ends(part) => any(part, &|at| ends(at, part)),
            Word(part) => any(part, &|at| begins(at) && ends(at, part)),
            NotAfter(before, part) => any(part, &|at| !words[..at].ends_with(before)),
            NotBefore(part, after) => any(part, &|at| !words[at + part.len()..].starts_with(after)),
        }
    }
}

pub(super) fn protects(title: &str, tags: &[String]) -> Option<Protects> {
    let mut words = plain(title);
    for tag in tags {
        words.push(' ');
        words.push_str(&plain(tag));
    }
    let fits = |(_, parts): &&(Protects, &[Part])| parts.iter().any(|part| part.is_in(&words));
    PROTECTS.iter().find(fits).map(|(what, _)| *what)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_the_same_as_the_web() {
        let cases = include_str!("../../../../../app/src/security/protects.cases.json");
        let cases: Vec<(String, Vec<String>, Option<Protects>)> =
            serde_json::from_str(cases).unwrap();
        assert!(!cases.is_empty());
        for (title, tags, expected) in cases {
            assert_eq!(protects(&title, &tags), expected, "{title} {tags:?}");
        }
    }
}
