//! How Bittery compares words: small letters without accents, several words in any order, and numbers by
//! their value. "müller word" and "mueller word" both find "WordPress, Müller GmbH".
use std::cmp::Ordering;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};
use zeroize::Zeroizing;

/// Small letters without their dots, accents and strokes.
pub(crate) fn plain(text: &str) -> String {
    let small = text.to_lowercase();
    let without_marks = small.nfkd().filter(|sign| !is_combining_mark(*sign));
    let without_strokes = without_marks.map(|sign| match sign {
        'ø' => 'o',
        'ł' => 'l',
        'đ' => 'd',
        _ => sign,
    });
    without_strokes.collect()
}

/// Where a name stands in the alphabet. A search takes these letters as they are written.
fn in_alphabet(text: &str) -> String {
    plain(text)
        .replace('ß', "ss")
        .replace('æ', "ae")
        .replace('œ', "oe")
}

fn words_in(plain: &str) -> impl Iterator<Item = String> + '_ {
    let words = plain.split(|sign: char| !sign.is_ascii_alphanumeric());
    words.filter(|word| !word.is_empty()).map(str::to_owned)
}

/// The words of a text, also in the spelling without umlauts.
pub(crate) fn words_of(text: &str) -> Vec<String> {
    let small = text.to_lowercase();
    let mut words: Vec<_> = words_in(&plain(&small)).collect();
    if small.contains(['ä', 'ö', 'ü', 'ß']) {
        let spelled = small.replace('ä', "ae").replace('ö', "oe");
        let spelled = spelled.replace('ü', "ue").replace('ß', "ss");
        words.extend(words_in(&plain(&spelled)));
    }
    words
}

pub(crate) fn query_words(query: &str) -> Vec<String> {
    plain(query).split_whitespace().map(str::to_owned).collect()
}

/// Whether every word of the query begins a word of the text, or stands in it from three letters on.
pub(crate) fn fits(text: &str, query: &str) -> bool {
    let (words, whole) = (words_of(text), plain(text));
    query_words(query).iter().all(|part| {
        let begins = words.iter().any(|word| word.starts_with(part));
        begins || (part.chars().count() > 2 && whole.contains(part))
    })
}

/// How many letters two words are apart.
pub(crate) fn letters_apart(one: &str, other: &str) -> usize {
    let other: Vec<char> = other.chars().collect();
    let mut row: Vec<usize> = (0..=other.len()).collect();
    for (i, a) in one.chars().enumerate() {
        let mut before = std::mem::replace(&mut row[0], i + 1);
        for (j, b) in other.iter().enumerate() {
            let replaced = before + usize::from(a != *b);
            before = row[j + 1];
            row[j + 1] = replaced.min(before + 1).min(row[j] + 1);
        }
    }
    row[other.len()]
}

/// The order of names in a list. Equal ones are only told apart by their exact spelling.
pub(crate) fn by_name(one: &str, other: &str) -> Ordering {
    Name::of(one).cmp(&Name::of(other))
}

/// A name in that order. Whoever sorts thousands makes each of them once.
#[derive(PartialEq, Eq)]
pub(crate) struct Name<'a> {
    plain: Zeroizing<String>,
    spelled: &'a str,
}

impl<'a> Name<'a> {
    pub(crate) fn of(spelled: &'a str) -> Self {
        let plain = Zeroizing::new(in_alphabet(spelled));
        Self { plain, spelled }
    }
}

impl Ord for Name<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        natural(&self.plain, &other.plain).then_with(|| self.spelled.cmp(other.spelled))
    }
}

impl PartialOrd for Name<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn natural(one: &str, other: &str) -> Ordering {
    let (mut one, mut other) = (one, other);
    loop {
        let (Some(a), Some(b)) = (one.chars().next(), other.chars().next()) else {
            return one.len().cmp(&other.len());
        };
        if a.is_ascii_digit() && b.is_ascii_digit() {
            let (a, one_rest) = number(one);
            let (b, other_rest) = number(other);
            let order = a.len().cmp(&b.len()).then_with(|| a.cmp(b));
            if order != Ordering::Equal {
                return order;
            }
            (one, other) = (one_rest, other_rest);
        } else {
            // Signs come before digits and letters, as in a phone book.
            let order = (a.is_alphanumeric(), a).cmp(&(b.is_alphanumeric(), b));
            if order != Ordering::Equal {
                return order;
            }
            (one, other) = (&one[a.len_utf8()..], &other[b.len_utf8()..]);
        }
    }
}

/// The digits at the beginning without leading zeros, and what follows.
fn number(text: &str) -> (&str, &str) {
    let end = text.find(|sign: char| !sign.is_ascii_digit());
    let (digits, rest) = text.split_at(end.unwrap_or(text.len()));
    (digits.trim_start_matches('0'), rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_found_in_both_spellings() {
        assert_eq!(plain("Crème Brûlée"), "creme brulee");
        assert_eq!(
            words_of("Müller-Bank"),
            ["muller", "bank", "mueller", "bank"]
        );
        assert_eq!(words_of("web.de 24"), ["web", "de", "24"]);
    }

    #[test]
    fn a_query_may_be_half_a_word_or_a_slip_of_the_finger() {
        assert!(fits("WordPress, Müller GmbH", "mueller word"));
        assert!(fits("WordPress", "press") && !fits("WordPress", "ss"));
        assert_eq!(letters_apart("netflux", "netflix"), 1);
        assert_eq!(letters_apart("", "abc"), 3);
    }

    #[test]
    fn names_stand_as_in_a_phone_book() {
        let mut names = [
            "Zoo",
            "server 10",
            "Äpfel",
            "Server 9",
            "apfel",
            "(alt)",
            "Server 9",
        ];
        names.sort_by(|one, other| by_name(one, other));
        let expected = [
            "(alt)",
            "apfel",
            "Äpfel",
            "Server 9",
            "Server 9",
            "server 10",
            "Zoo",
        ];
        assert_eq!(names, expected);
    }
}
