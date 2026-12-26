//! Every password that Bittery makes, for every client.
use crate::{
    random::Random,
    words::{words, WordLanguage, WORDS},
    SecretString,
};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

/// Letters and digits that nobody takes for another one: no `l`, `I`, `1`, `O`, `o` and `0`.
const LOWER: &str = "abcdefghijkmnpqrstuvwxyz";
const UPPER: &str = "ABCDEFGHJKLMNPQRSTUVWXYZ";
const DIGITS: &str = "23456789";
/// What most websites take, and what is easy to find on a keyboard.
const SYMBOLS: &str = "!#$%&*+-=?@_";

/// From here on nobody can try all of them, also with a copy of what a website stores.
const STRONG_BITS: f64 = 64.0;
const FAIR_BITS: f64 = 50.0;

/// What a new password is made of. What is left out has the value that suits most people.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum PasswordRecipe {
    /// Letters, and at least one of each kind that is chosen.
    Characters {
        #[serde(default = "sixteen")]
        #[cfg_attr(feature = "generators", schemars(schema_with = "length_schema"))]
        length: u8,
        #[serde(default = "yes")]
        digits: bool,
        #[serde(default = "yes")]
        symbols: bool,
    },
    /// Words and two digits with hyphens between them, which is easy to type on another device.
    Words {
        #[serde(default = "four")]
        #[cfg_attr(feature = "generators", schemars(schema_with = "count_schema"))]
        count: u8,
        language: WordLanguage,
    },
}

#[cfg(feature = "generators")]
fn length_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({ "type": "integer", "minimum": 8, "maximum": 40 })
}

#[cfg(feature = "generators")]
fn count_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({ "type": "integer", "minimum": 3, "maximum": 8 })
}

fn sixteen() -> u8 {
    16
}

fn four() -> u8 {
    4
}

fn yes() -> bool {
    true
}

/// How good a password is. For one that Bittery made it follows from the recipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum NewPasswordStrength {
    Weak,
    Fair,
    Strong,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewPassword {
    pub password: SecretString,
    pub strength: NewPasswordStrength,
    /// With everything that the request left out.
    pub recipe: PasswordRecipe,
}

/// `None` when the recipe asks for more or less than there is.
pub(crate) fn make(recipe: PasswordRecipe) -> Option<NewPassword> {
    let mut random = Random::default();
    let password = match recipe {
        PasswordRecipe::Characters { length, .. } if (8..=40).contains(&length) => {
            of_characters(&mut random, length.into(), &kinds(recipe))
        }
        PasswordRecipe::Words { count, language } if (3..=8).contains(&count) => {
            of_words(&mut random, count.into(), language)
        }
        _ => return None,
    };
    let bits = bits(recipe);
    Some(NewPassword {
        password: SecretString::from(password.as_str()),
        strength: if bits >= STRONG_BITS {
            NewPasswordStrength::Strong
        } else if bits >= FAIR_BITS {
            NewPasswordStrength::Fair
        } else {
            NewPasswordStrength::Weak
        },
        recipe,
    })
}

fn kinds(recipe: PasswordRecipe) -> Vec<&'static str> {
    let PasswordRecipe::Characters {
        digits, symbols, ..
    } = recipe
    else {
        return Vec::new();
    };
    let mut kinds = vec![LOWER, UPPER];
    kinds.extend(digits.then_some(DIGITS));
    kinds.extend(symbols.then_some(SYMBOLS));
    kinds
}

/// One that lacks a kind is thrown away as a whole. So all that remain are equally likely, which they
/// would not be if a missing kind was put in afterwards.
fn of_characters(random: &mut Random, length: usize, kinds: &[&str]) -> Zeroizing<String> {
    let all: Vec<char> = kinds.iter().flat_map(|kind| kind.chars()).collect();
    loop {
        let mut password = Zeroizing::new(String::with_capacity(length));
        for _ in 0..length {
            password.push(*random.one_of(&all));
        }
        if kinds
            .iter()
            .all(|kind| password.contains(|it| kind.contains(it)))
        {
            return password;
        }
    }
}

fn of_words(random: &mut Random, count: usize, language: WordLanguage) -> Zeroizing<String> {
    let words = words(language);
    let longest = words.iter().map(|word| word.len()).max().unwrap_or(0);
    // With the dashes and the two digits, so that it never grows.
    let mut password = Zeroizing::new(String::with_capacity(count * (longest + 1) + 2));
    for _ in 0..count {
        password.push_str(random.one_of(words));
        password.push('-');
    }
    for _ in 0..2 {
        password.push(char::from(b'0' + random.below(10) as u8));
    }
    password
}

/// How often somebody has to double one guess to try them all.
fn bits(recipe: PasswordRecipe) -> f64 {
    match recipe {
        PasswordRecipe::Words { count, .. } => {
            f64::from(count) * (WORDS as f64).log2() + 100_f64.log2()
        }
        PasswordRecipe::Characters { length, .. } => {
            let kinds = kinds(recipe);
            let all: usize = kinds.iter().map(|kind| kind.len()).sum();
            // Without those that lack a kind, each counted once.
            let mut passwords = 0.0;
            for left_out in 0..1_usize << kinds.len() {
                let is_left_out = |index: &usize| left_out & (1 << index) != 0;
                let missing = (0..kinds.len()).filter(is_left_out);
                let missing: usize = missing.map(|index| kinds[index].len()).sum();
                let sign = if left_out.count_ones() % 2 == 0 {
                    1.0
                } else {
                    -1.0
                };
                passwords += sign * ((all - missing) as f64).powi(length.into());
            }
            passwords.log2()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn characters(length: u8, digits: bool, symbols: bool) -> PasswordRecipe {
        PasswordRecipe::Characters {
            length,
            digits,
            symbols,
        }
    }

    fn of(count: u8, language: WordLanguage) -> PasswordRecipe {
        PasswordRecipe::Words { count, language }
    }

    #[test]
    fn every_length_keeps_its_rules() {
        for length in 8..=40 {
            for (digits, symbols) in [(true, true), (true, false), (false, true), (false, false)] {
                let recipe = characters(length, digits, symbols);
                let made = make(recipe).unwrap();
                let password = &*made.password;
                assert_eq!(password.chars().count(), usize::from(length));
                let has = |kind: &str| password.contains(|it| kind.contains(it));
                let kinds = [has(LOWER), has(UPPER), has(DIGITS), has(SYMBOLS)];
                assert_eq!(kinds, [true, true, digits, symbols], "{password}");
                assert!(!has("lIO1o0|"), "{password}");
                assert_eq!(made.recipe, recipe);
                assert!(!format!("{made:?}").contains(password));
            }
        }
        for count in 3..=8 {
            for language in [WordLanguage::En, WordLanguage::De] {
                let made = make(of(count, language)).unwrap();
                let (text, digits) = made.password.rsplit_once('-').unwrap();
                assert!(digits.len() == 2 && digits.bytes().all(|it| it.is_ascii_digit()));
                // Four English words have a hyphen of their own.
                let hyphens = text.matches('-').count();
                assert!(hyphens + 1 >= usize::from(count), "{text}");
            }
        }
        for wrong in [characters(7, true, true), characters(41, true, true)] {
            assert!(make(wrong).is_none());
        }
        for wrong in [of(2, WordLanguage::De), of(9, WordLanguage::En)] {
            assert!(make(wrong).is_none());
        }
    }

    /// `random.rs` proves that one choice is fair. This looks at whole passwords, where the rule about
    /// the kinds could prefer something: each character has to come up as often in every place.
    #[test]
    fn no_place_prefers_a_character() {
        const MADE: usize = 40_000;
        let mut random = Random::default();
        let kinds = kinds(characters(8, true, true));
        let mut times = vec![[0_u32; 128]; 8];
        for _ in 0..MADE {
            let password = of_characters(&mut random, 8, &kinds);
            for (place, byte) in password.bytes().enumerate() {
                times[place][usize::from(byte)] += 1;
            }
        }
        for kind in kinds {
            let total: u32 = kind
                .bytes()
                .map(|it| times.iter().map(|t| t[usize::from(it)]).sum::<u32>())
                .sum();
            let expected = f64::from(total) / (kind.len() * 8) as f64;
            for place in &times {
                for byte in kind.bytes() {
                    let share = f64::from(place[usize::from(byte)]) / expected;
                    // Seven standard deviations, so this does not fail by chance.
                    let allowed = 7.0 / expected.sqrt();
                    assert!(
                        (share - 1.0).abs() < allowed,
                        "{}: {share}",
                        char::from(byte)
                    );
                }
            }
        }
    }

    #[test]
    fn strong_is_only_what_nobody_can_guess() {
        use NewPasswordStrength::{Fair, Strong, Weak};
        let strength = |recipe| make(recipe).unwrap().strength;
        let words = |count| strength(of(count, WordLanguage::De));
        assert_eq!([3, 4, 5].map(words), [Weak, Fair, Strong]);
        let mixed = |length| strength(characters(length, true, true));
        assert_eq!(
            [8, 9, 10, 11, 16].map(mixed),
            [Weak, Fair, Fair, Strong, Strong]
        );
        assert_eq!(strength(characters(11, false, false)), Fair);
        // About as good as each other, as the page says.
        let nine = bits(characters(9, true, true));
        assert!((bits(of(4, WordLanguage::En)) - nine).abs() < 6.0);
    }

    #[test]
    fn a_recipe_without_numbers_is_the_usual_one() {
        let read = |text: &str| serde_json::from_str::<PasswordRecipe>(text).unwrap();
        assert_eq!(read(r#"{"type":"characters"}"#), characters(16, true, true));
        let words = read(r#"{"type":"words","language":"de"}"#);
        assert_eq!(words, of(4, WordLanguage::De));
    }
}
