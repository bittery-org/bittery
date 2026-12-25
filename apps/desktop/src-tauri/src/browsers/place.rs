//! Whether a program lies where it stays. An entry in a browser outlives the app, so it names only a place
//! that belongs to this program as long as the entry is there.

use std::path::Path;

/// `is_mounted` says that the app runs from a file that the system has opened only for now.
pub fn is_lasting(program: &Path, is_mounted: bool) -> bool {
    !is_mounted && !is_for_now(program) && system::belongs_to_the_person(program)
}

/// An AppImage opens itself in a folder for temporary files.
pub fn is_app_image() -> bool {
    std::env::var_os("APPIMAGE").is_some()
}

/// A disk image, or where macOS moves an app that it has not checked yet.
fn is_for_now(program: &Path) -> bool {
    cfg!(target_os = "macos")
        && (program.starts_with("/Volumes")
            || program.iter().any(|part| part == "AppTranslocation"))
}

#[cfg(unix)]
mod system {
    use super::*;
    use std::os::unix::fs::MetadataExt;

    const EVERYBODY_WRITES: u32 = 0o002;

    /// The program and every folder on the way to it are of this person or of the system, and not
    /// everybody can change them.
    pub fn belongs_to_the_person(program: &Path) -> bool {
        // SAFETY: it takes nothing and cannot fail.
        let own = unsafe { libc::geteuid() };
        program.is_absolute()
            && program.ancestors().all(|part| {
                // A link may lead elsewhere later. The path of the app has none.
                std::fs::symlink_metadata(part).is_ok_and(|found| {
                    !found.is_symlink()
                        && (found.uid() == 0 || found.uid() == own)
                        && found.mode() & EVERYBODY_WRITES == 0
                })
            })
    }
}

#[cfg(windows)]
mod system {
    use super::*;

    /// The installer chooses the folder of the person or of the system.
    pub fn belongs_to_the_person(program: &Path) -> bool {
        program.is_file()
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn only_a_program_that_stays_where_it_is_counts() {
        let home = tempfile::tempdir().unwrap();
        // The folder for temporary files of a Mac has a link on the way.
        let home = home.path().canonicalize().unwrap();
        let folder = home.join("app");
        std::fs::create_dir(&folder).unwrap();
        let program = folder.join("bittery-native-host");
        std::fs::write(&program, []).unwrap();
        // On Linux everybody can write into the folder for temporary files.
        let is_private = cfg!(target_os = "macos");
        assert_eq!(is_lasting(&program, false), is_private);
        assert!(!is_lasting(&program, true));
        assert!(!is_lasting(&folder.join("nothing"), false));

        let link = home.join("link");
        std::os::unix::fs::symlink(&folder, &link).unwrap();
        assert!(!is_lasting(&link.join("bittery-native-host"), false));

        let open = std::fs::Permissions::from_mode(0o777);
        std::fs::set_permissions(&folder, open).unwrap();
        assert!(!is_lasting(&program, false));
    }

    #[test]
    fn a_program_of_the_system_counts() {
        assert!(is_lasting(
            Path::new("/bin/sh").canonicalize().unwrap().as_path(),
            false
        ));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_app_that_was_not_moved_yet_does_not_count() {
        for place in [
            "/Volumes/bittery/bittery.app/Contents/Resources/bittery-native-host",
            "/private/var/folders/ab/T/AppTranslocation/1/d/bittery.app/bittery-native-host",
        ] {
            assert!(is_for_now(Path::new(place)), "{place}");
        }
        assert!(!is_for_now(Path::new(
            "/Applications/bittery.app/bittery-native-host"
        )));
    }
}
