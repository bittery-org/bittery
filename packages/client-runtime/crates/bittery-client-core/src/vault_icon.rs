//! The sign that a Vault gets for its name, until somebody chooses one.

/// What is stored when no word says more.
const USUAL: &str = "folder";

/// Beginnings and parts of words, German and English. A word with `^` in front counts only where a word of
/// the name begins, and one with `$` at its end only where it ends as well. The first sign that fits wins.
const HINTS: [(&str, &[&str]); 12] = [
    (
        "house",
        &[
            "haus", "wohn", "hotel", "ferien", "immobil", "garten", "miet", "^home", "house",
            "garden",
        ],
    ),
    (
        "school",
        &["schul", "kita", "^uni", "studi", "kurs", "school", "course"],
    ),
    (
        "car",
        &[
            "auto",
            "kfz",
            "fahr",
            "werkstatt",
            "^car$",
            "^cars$",
            "vehicle",
            "garage",
        ],
    ),
    (
        "heart",
        &[
            "famil", "^oma", "^opa", "eltern", "kinder", "praxis", "arzt", "pflege", "parents",
            "health",
        ],
    ),
    (
        "plane",
        &[
            "reise", "urlaub", "flug", "travel", "trip", "holiday", "vacation",
        ],
    ),
    (
        "piggy_bank",
        &[
            "bank", "geld", "steuer", "finanz", "buchhalt", "money", "^tax", "savings",
        ],
    ),
    ("music", &["musik", "^band", "chor", "music", "choir"]),
    ("games", &["spiel", "game"]),
    (
        "hammer",
        &[
            "^bau",
            "handwerk",
            "schreiner",
            "tischler",
            "elektro",
            "workshop",
        ],
    ),
    ("leaf", &["blum", "^bio", "gärtner", "^wein", "flower"]),
    (
        "square_terminal",
        &["server", "admin", "technik", "hosting", "develop"],
    ),
    (
        "briefcase",
        &[
            "gmbh", "kanzlei", "büro", "firma", "arbeit", "agentur", "verein", "^ag$", "^work$",
            "office", "client",
        ],
    ),
];

pub(crate) fn icon_for(name: &str) -> &'static str {
    let name = name.to_lowercase();
    let is_in = |hint: &&str| {
        let starts = hint.starts_with('^');
        let ends = hint.ends_with('$');
        let hint = hint.trim_start_matches('^').trim_end_matches('$');
        name.match_indices(hint).any(|(at, _)| {
            let before = name[..at].chars().next_back();
            let after = name[at + hint.len()..].chars().next();
            let is_free = |sign: Option<char>| !sign.is_some_and(char::is_alphanumeric);
            (!starts || is_free(before)) && (!ends || is_free(after))
        })
    };
    let fitting = HINTS
        .iter()
        .find(|(_, hints)| hints.iter().any(|it| is_in(&it)));
    fitting.map_or(USUAL, |(icon, _)| icon)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_says_which_sign_fits() {
        for (name, icon) in [
            ("Ferienhaus", "house"),
            ("Familie", "heart"),
            ("Carsten", "folder"),
            ("Our cars", "car"),
            ("Übungen für Oma", "heart"),
            ("Roman", "folder"),
            ("Brandt AG", "briefcase"),
            ("Magazin", "folder"),
            ("GÄRTNEREI", "leaf"),
            ("Tax 2026", "piggy_bank"),
            ("", "folder"),
        ] {
            assert_eq!(icon_for(name), icon, "{name}");
        }
    }
}
