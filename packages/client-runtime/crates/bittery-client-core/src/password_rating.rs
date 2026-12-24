//! How good a password is that somebody thought of, for the native apps. The Web and Desktop ask
//! `packages/shared/src/password-analysis.ts`: whoever changes one of them changes the other one too.
use crate::NewPasswordStrength;
use zeroize::Zeroizing;
use zxcvbn::{zxcvbn, Score};

/// A longer one takes too long to look at, and is not easier to guess.
const LOOKED_AT: usize = 72;
/// A strong one is long as well.
const STRONG_LENGTH: usize = 14;

pub(crate) fn rate(password: &str) -> NewPasswordStrength {
    let beginning: Zeroizing<String> = Zeroizing::new(password.chars().take(LOOKED_AT).collect());
    match zxcvbn(&beginning, &[]).score() {
        Score::Four if password.chars().count() >= STRONG_LENGTH => NewPasswordStrength::Strong,
        Score::Three | Score::Four => NewPasswordStrength::Fair,
        _ => NewPasswordStrength::Weak,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_every_password_as_the_web_does() {
        let cases = include_str!("../../../../shared/src/__tests__/password-ratings.json");
        let cases: Vec<(String, NewPasswordStrength)> = serde_json::from_str(cases).unwrap();
        assert!(!cases.is_empty());
        for (password, expected) in cases {
            assert_eq!(rate(&password), expected, "{password}");
        }
    }
}
