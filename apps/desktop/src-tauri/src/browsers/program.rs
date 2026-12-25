//! Which browser it is. The native host says which program has started it, because a message could say
//! anything. For the person it is only a name in a question, and proves nothing.

const NAMES: [(&str, &str); 8] = [
    ("microsoft edge", "Microsoft Edge"),
    ("msedge", "Microsoft Edge"),
    ("brave", "Brave"),
    ("vivaldi", "Vivaldi"),
    ("opera", "Opera"),
    ("chromium", "Chromium"),
    ("google chrome", "Google Chrome"),
    ("chrome", "Google Chrome"),
];

/// `None` for a program that nobody knows, as on Windows, where a shell stands in between.
pub fn name_of(program: &str) -> Option<&'static str> {
    let file = program.rsplit(['/', '\\']).next()?.to_lowercase();
    let mut names = NAMES.iter();
    let (_, name) = names.find(|(part, _)| file.contains(part))?;
    Some(name)
}

#[cfg(test)]
mod tests {
    use super::name_of;

    #[test]
    fn a_browser_has_the_name_that_people_know() {
        for (program, name) in [
            (
                "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
                "Google Chrome",
            ),
            ("/opt/google/chrome/chrome", "Google Chrome"),
            ("/usr/lib/chromium/chromium", "Chromium"),
            (
                "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
                "Brave",
            ),
            (
                r"C:\Program Files\\Microsoft\\Edge\\msedge.exe",
                "Microsoft Edge",
            ),
        ] {
            assert_eq!(name_of(program), Some(name), "{program}");
        }
        // Only the program itself counts, and not the folder that somebody has put it into.
        for unknown in ["", "/tmp/Google Chrome/something", r"C:\Windows\\cmd.exe"] {
            assert_eq!(name_of(unknown), None, "{unknown}");
        }
    }
}
