//! The one extension that belongs to Bittery.

// The app and its native host each use one half of this.
#![allow(dead_code, unused_imports)]

/// It follows from the `key` in the manifest of the extension.
pub const EXTENSION: &str = "jcgnoaamdpnhnjndeibpdjhmbepjloli";
const SCHEME: &str = "chrome-extension://";

pub fn origin() -> String {
    format!("{SCHEME}{EXTENSION}/")
}

/// Browsers start the native host with the origin of the extension, with or without a slash at its end.
pub fn is_origin(origin: &str) -> bool {
    let origin = origin.strip_suffix('/').unwrap_or(origin);
    origin.strip_prefix(SCHEME) == Some(EXTENSION)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_extension_of_bittery_is_known() {
        assert!(is_origin(&origin()));
        assert!(is_origin(origin().trim_end_matches('/')));
        let id = EXTENSION;
        for origin in [
            id.to_owned(),
            format!("https://{id}/"),
            format!("chrome-extension://{id}/unexpected"),
            format!("chrome-extension://{id}//"),
            format!("chrome-extension://{id}/?origin=trusted"),
            format!("chrome-extension://{id}.attacker/"),
            "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/".to_owned(),
            "chrome-extension://".to_owned(),
            String::new(),
        ] {
            assert!(!is_origin(&origin), "{origin}");
        }
    }
}
