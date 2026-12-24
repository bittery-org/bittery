/// The languages that Bittery speaks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    En,
    De,
}

impl Language {
    /// The one that an `Accept-Language` header prefers, or English.
    pub(crate) fn from_accept_language(header: &str) -> Self {
        let mut best = (0.0, Self::default());
        for entry in header.split(',') {
            let (tag, parameter) = entry.split_once(';').unwrap_or((entry, "q=1"));
            let primary = tag.split('-').next().unwrap_or_default().trim();
            let language = match primary.to_ascii_lowercase().as_str() {
                "en" => Self::En,
                "de" => Self::De,
                _ => continue,
            };
            let weight = parameter
                .trim()
                .strip_prefix("q=")
                .and_then(|weight| weight.parse::<f32>().ok())
                .unwrap_or(0.0);
            if weight > best.0 {
                best = (weight, language);
            }
        }
        best.1
    }
}

#[cfg(test)]
mod tests {
    use super::Language;

    #[test]
    fn the_preferred_language_counts_and_english_is_the_fallback() {
        for (header, expected) in [
            ("de-DE,de;q=0.9,en-US;q=0.8,en;q=0.7", Language::De),
            ("en-US,en;q=0.9,de;q=0.8", Language::En),
            ("fr-CH, fr;q=0.9, en;q=0.5, de;q=0.7", Language::De),
            ("de;q=0", Language::En),
            ("fr", Language::En),
            ("", Language::En),
        ] {
            assert_eq!(Language::from_accept_language(header), expected, "{header}");
        }
    }
}
