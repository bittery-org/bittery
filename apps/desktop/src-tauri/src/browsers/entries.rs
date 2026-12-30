//! The entry in each browser that says where the native host is. Only an installed browser gets one.

use super::{extension, place};
use std::{io, path::Path};

const NAME: &str = "com.bittery.desktop";

fn entry(native_host: &Path) -> io::Result<Vec<u8>> {
    let entry = serde_json::json!({
        "name": NAME,
        "description": "Connects the browser extension of Bittery to the desktop app",
        "path": plain(&native_host.to_string_lossy()),
        "type": "stdio",
        "allowed_origins": [extension::origin()],
    });
    Ok(serde_json::to_vec_pretty(&entry)?)
}

/// Windows writes a path that it has looked up in a longer way, which not every program reads.
pub(crate) fn plain(path: &str) -> String {
    match path.strip_prefix(r"\\?\UNC\") {
        Some(share) => format!(r"\\{share}"),
        None => path.strip_prefix(r"\\?\").unwrap_or(path).to_owned(),
    }
}

/// Whether the entry leads to a program that is not there to stay.
fn is_stale(entry: &[u8]) -> bool {
    let entry: Option<serde_json::Value> = serde_json::from_slice(entry).ok();
    let program = entry.as_ref().and_then(|entry| entry["path"].as_str());
    !program.is_some_and(|program| place::is_lasting(Path::new(program), false))
}

/// One browser that fails does not stop the others. The next start of the app tries again.
fn each<Browser>(browsers: Vec<Browser>, change: impl Fn(Browser) -> io::Result<()>) {
    for browser in browsers {
        if let Err(error) = change(browser) {
            eprintln!(
                "[browsers] an entry could not be changed: {:?}",
                error.kind()
            );
        }
    }
}

#[cfg(unix)]
mod system {
    use super::*;
    use std::{io::Write, path::PathBuf};

    #[cfg(target_os = "macos")]
    const BROWSERS: [&str; 3] = [
        "Library/Application Support/Google/Chrome",
        "Library/Application Support/Microsoft Edge",
        "Library/Application Support/BraveSoftware/Brave-Browser",
    ];
    #[cfg(not(target_os = "macos"))]
    const BROWSERS: [&str; 3] = [
        ".config/google-chrome",
        ".config/microsoft-edge",
        ".config/BraveSoftware/Brave-Browser",
    ];

    /// The data of the browsers that somebody has used.
    fn used(home: &Path) -> Vec<PathBuf> {
        let browsers = BROWSERS.map(|browser| home.join(browser));
        browsers.into_iter().filter(|it| it.is_dir()).collect()
    }

    fn place_in(browser: &Path) -> PathBuf {
        let folder = browser.join("NativeMessagingHosts");
        folder.join(format!("{NAME}.json"))
    }

    pub fn write(home: &Path, native_host: &Path) -> io::Result<()> {
        let entry = entry(native_host)?;
        each(used(home), |browser| {
            let place = place_in(&browser);
            if std::fs::read(&place).is_ok_and(|there| there == entry) {
                return Ok(());
            }
            let folder = place.parent().expect("it lies in a folder");
            std::fs::create_dir_all(folder)?;
            // A browser never reads half of it.
            let mut file = tempfile::NamedTempFile::new_in(folder)?;
            file.write_all(&entry)?;
            file.persist(&place)?;
            Ok(())
        });
        Ok(())
    }

    /// Leaves the entry of an app that is installed elsewhere.
    pub fn remove_stale(home: &Path) {
        each(used(home), |browser| {
            let place = place_in(&browser);
            match std::fs::read(&place) {
                Ok(entry) if is_stale(&entry) => std::fs::remove_file(place),
                _ => Ok(()),
            }
        });
    }

    pub fn remove(home: &Path) {
        each(used(home), |browser| {
            match std::fs::remove_file(place_in(&browser)) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            }
        });
    }
}

#[cfg(windows)]
mod system {
    use super::*;
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};

    /// Edge and Brave look into their own keys.
    const BROWSERS: [&str; 3] = [
        r"Software\Google\Chrome",
        r"Software\Microsoft\Edge",
        r"Software\BraveSoftware\Brave-Browser",
    ];

    fn used() -> Vec<String> {
        let user = RegKey::predef(HKEY_CURRENT_USER);
        let is_used = |browser: &&str| user.open_subkey(browser).is_ok();
        let place = |browser| format!(r"{browser}\NativeMessagingHosts\{NAME}");
        BROWSERS.into_iter().filter(is_used).map(place).collect()
    }

    /// The registry only names the file, which lies beside the data of the app in `home`.
    pub fn write(home: &Path, native_host: &Path) -> io::Result<()> {
        let file = home.join(format!("{NAME}.json"));
        std::fs::write(&file, entry(native_host)?)?;
        each(used(), |place| {
            let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(place)?;
            key.set_value("", &file.as_os_str())
        });
        Ok(())
    }

    pub fn remove_stale(home: &Path) {
        let file = home.join(format!("{NAME}.json"));
        if std::fs::read(file).is_ok_and(|entry| is_stale(&entry)) {
            remove(home);
        }
    }

    pub fn remove(home: &Path) {
        each(used(), |place| {
            match RegKey::predef(HKEY_CURRENT_USER).delete_subkey(place) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            }
        });
        let _ = std::fs::remove_file(home.join(format!("{NAME}.json")));
    }
}

pub use system::{remove, remove_stale, write};

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn the_path_is_one_that_every_program_reads() {
        for (looked_up, path) in [
            (
                r"\\?\C:\Program Files\bittery\host.exe",
                r"C:\Program Files\bittery\host.exe",
            ),
            (r"\\?\UNC\server\share\host.exe", r"\\server\share\host.exe"),
            (
                "/Applications/bittery.app/host",
                "/Applications/bittery.app/host",
            ),
        ] {
            assert_eq!(plain(looked_up), path);
        }
    }

    #[test]
    fn an_entry_goes_when_its_program_is_not_there_to_stay() {
        let home = tempfile::tempdir().unwrap();
        let chrome = home
            .path()
            .join("Library/Application Support/Google/Chrome");
        std::fs::create_dir_all(&chrome).unwrap();
        let file = chrome.join("NativeMessagingHosts/com.bittery.desktop.json");

        write(home.path(), Path::new("/Volumes/bittery/host")).unwrap();
        remove_stale(home.path());
        assert!(!file.exists());

        // Another app that is installed keeps its own.
        let installed = Path::new("/bin/sh").canonicalize().unwrap();
        write(home.path(), &installed).unwrap();
        remove_stale(home.path());
        assert!(file.exists());
    }

    #[test]
    fn a_used_browser_gets_an_entry_and_loses_it_again() {
        let home = tempfile::tempdir().unwrap();
        let data = home.path().join("Library/Application Support");
        std::fs::create_dir_all(data.join("Google/Chrome")).unwrap();
        let native_host = Path::new("/Applications/bittery.app/Contents/Resources/host");

        write(home.path(), native_host).unwrap();

        let file = data.join("Google/Chrome/NativeMessagingHosts/com.bittery.desktop.json");
        let entry: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(entry["path"], native_host.to_str().unwrap());
        assert_eq!(entry["allowed_origins"][0], extension::origin());
        assert!(!data.join("Microsoft Edge").exists());

        remove(home.path());
        remove(home.path());
        assert!(!file.exists());
    }
}
