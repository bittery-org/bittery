//! How Bittery compares words: small letters without accents, several words in any order, and numbers by
//! their value. "müller word" and "mueller word" both find "WordPress, Müller GmbH".
use std::cmp::Ordering;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};
use zeroize::Zeroizing;

/// Small letters without their dots, accents and strokes. The Web does the same in `find.ts`.
pub(crate) fn plain(text: &str) -> String {
    let small = text.to_lowercase();
    let without_marks = small.nfkd().filter(|sign| !is_left_out(*sign));
    let one_of_each = without_marks.map(|sign| match sign {
        'ø' => 'o',
        'ł' => 'l',
        'đ' => 'd',
        'ı' => 'i',
        'ς' => 'σ',
        _ => sign,
    });
    one_of_each.collect()
}

/// In Hindi or Thai a mark can be a vowel, which belongs to the word. Hebrew and Arabic are mostly
/// written without theirs.
fn is_left_out(sign: char) -> bool {
    is_combining_mark(sign) && (!sign.is_alphabetic() || ('\u{590}'..='\u{6ff}').contains(&sign))
}

/// Chinese, Japanese, Thai, Lao, Burmese and Khmer have no spaces between words.
pub(crate) fn has_no_spaces(sign: char) -> bool {
    matches!(sign,
        '\u{e00}'..='\u{eff}' | '\u{1000}'..='\u{109f}' | '\u{1780}'..='\u{17ff}'
        | '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{20000}'..='\u{3ffff}')
}

/// Whether somebody has typed so much that it may also stand inside a longer text.
pub(crate) fn is_enough(part: &str) -> bool {
    part.chars().count() > 2 || part.contains(has_no_spaces)
}

/// Where a name stands in the alphabet. A search takes these letters as they are written.
pub(crate) fn in_alphabet(text: &str) -> String {
    plain(text)
        .replace('ß', "ss")
        .replace('æ', "ae")
        .replace('œ', "oe")
}

/// Without spaces a word can begin at every sign.
pub(crate) fn words_in(plain: &str) -> impl Iterator<Item = &str> {
    let words = plain.split(|sign: char| !sign.is_alphanumeric());
    words.filter(|word| !word.is_empty()).flat_map(|word| {
        let begins = |(at, sign): &(usize, char)| *at == 0 || has_no_spaces(*sign);
        let begins = word.char_indices().filter(begins);
        begins.map(move |(at, _)| &word[at..])
    })
}

/// The words of a text, also in the spelling without umlauts.
pub(crate) fn words_of(text: &str) -> Vec<String> {
    let small = text.to_lowercase();
    let mut words: Vec<_> = words_in(&plain(&small)).map(str::to_owned).collect();
    if small.contains(['ä', 'ö', 'ü', 'ß']) {
        let spelled = small.replace('ä', "ae").replace('ö', "oe");
        let spelled = spelled.replace('ü', "ue").replace('ß', "ss");
        words.extend(words_in(&plain(&spelled)).map(str::to_owned));
    }
    words
}

/// The words that somebody typed. The Web does the same in `find.ts`.
pub(crate) fn query_words(query: &str) -> Vec<String> {
    let query = plain(query);
    query.split_whitespace().map(without_address).collect()
}

/// Of an address from the browser only the website counts: "https://www.shop.example/login" is
/// "shop.example".
fn without_address(word: &str) -> String {
    let rest = word.strip_prefix("https://");
    let rest = rest.or_else(|| word.strip_prefix("http://"));
    let has_scheme = rest.is_some();
    let rest = rest.unwrap_or(word);
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let has_path = host != rest && host.contains('.');
    if !has_scheme && !has_path && !word.starts_with("www.") {
        return word.to_owned();
    }
    let host = host.rsplit('@').next().unwrap_or_default();
    let host = match host.rsplit_once(':') {
        Some((name, port)) if port.bytes().all(|sign| sign.is_ascii_digit()) => name,
        _ => host,
    };
    let host = host.strip_prefix("www.").unwrap_or(host);
    if host.is_empty() { word } else { host }.to_owned()
}

/// Whether every word of the query begins a word of the text, or stands in it from three letters on.
pub(crate) fn fits(text: &str, query: &str) -> bool {
    let (words, whole) = (words_of(text), plain(text));
    query_words(query).iter().all(|part| {
        let begins = words.iter().any(|word| word.starts_with(part));
        begins || (is_enough(part) && whole.contains(part))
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
        for address in [
            "https://www.shop.example/login",
            "HTTP://lena@shop.example:8080?a=b",
            "www.shop.example",
            "shop.example/a/b",
        ] {
            assert_eq!(query_words(address), ["shop.example"]);
        }
        // Nobody has typed enough of an address here, and these are none.
        let typed = "https:// www. 24/7 ab:12 lena@home.example";
        assert_eq!(query_words(typed).join(" "), typed);
        assert_eq!(letters_apart("netflux", "netflix"), 1);
        assert_eq!(letters_apart("", "abc"), 3);
    }

    #[test]
    fn a_word_is_made_of_the_letters_of_every_script() {
        assert_eq!(words_of("Мой Яндекс"), ["мои", "яндекс"]);
        assert_eq!(plain("ΟΔΟΣ Οδός"), "οδοσ οδοσ");
        assert_eq!(words_of("我的 淘宝"), ["我的", "的", "淘宝", "宝"]);
        // The vowel tells these apart, and the sign that joins two letters ends no word.
        assert_ne!(plain("की"), plain("का"));
        assert_eq!(words_of("क्या").len(), 1);
        assert!(fits("أحمد", "احمد") && fits("ธนาคารกรุงเทพ", "กรุงเทพ"));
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
