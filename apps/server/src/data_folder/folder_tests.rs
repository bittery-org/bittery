//! What can be tried without the programs of PostgreSQL. `scripts/self-hosting/one-container.sh` has the rest, with the image.
use std::{
    fs,
    ops::Deref,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use super::{backup, DataFolder};

/// A folder of its own that is gone after the test.
pub(crate) struct TestFolder(DataFolder);

impl TestFolder {
    pub(crate) fn new() -> Self {
        let name = format!("bittery-test-{:016x}", rand::random::<u64>());
        Self(DataFolder::at(std::env::temp_dir().join(name)))
    }
    /// As a Server has made it.
    pub(crate) fn ready() -> Self {
        let folder = Self::new();
        drop(folder.take().unwrap());
        folder
    }
}

impl Deref for TestFolder {
    type Target = DataFolder;
    fn deref(&self) -> &DataFolder {
        &self.0
    }
}

impl Drop for TestFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.path());
    }
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn only_one_server_works_in_a_folder() {
    let folder = TestFolder::new();
    assert!(!folder.is_in_use());
    let first = folder.take().unwrap();
    assert!(folder.is_in_use());
    let refused = folder.take().unwrap_err().to_string();
    assert!(
        refused.contains("Another Bittery already uses"),
        "{refused}"
    );
    drop(first);
    assert!(!folder.is_in_use());
    folder.take().unwrap();
}

#[test]
fn a_start_throws_away_what_was_not_finished_and_keeps_the_rest() {
    let folder = TestFolder::ready();
    fs::write(folder.unfinished().join("half"), "x").unwrap();
    fs::write(folder.files().join("whole"), "x").unwrap();
    folder.take().unwrap();
    assert_eq!(fs::read_dir(folder.unfinished()).unwrap().count(), 0);
    assert!(folder.files().join("whole").exists());
}

#[test]
fn a_folder_of_somebody_else_says_what_to_do() {
    let folder = TestFolder::ready();
    fs::set_permissions(folder.path(), fs::Permissions::from_mode(0o500)).unwrap();
    fs::remove_file(folder.path().join("lock")).unwrap_err();
    fs::set_permissions(
        folder.path().join("lock"),
        fs::Permissions::from_mode(0o400),
    )
    .unwrap();
    let refused = folder.take().unwrap_err().to_string();
    fs::set_permissions(folder.path(), fs::Permissions::from_mode(0o700)).unwrap();
    assert!(refused.contains("may not write into"), "{refused}");
}

#[test]
fn the_secrets_are_made_once_and_only_their_owner_can_read_them() {
    let folder = TestFolder::ready();
    assert!(folder.read_secrets().unwrap().is_none());
    let (made, are_new) = folder.take_secrets().unwrap();
    assert!(are_new);
    assert_eq!(made.jwt_secret.len(), 64);
    assert!(crate::domains::door::DoorKey::parse(&made.door_key).is_some());
    assert_eq!(mode(&folder.secrets()), 0o600);
    assert_eq!(mode(folder.path()), 0o700);

    let (again, are_new) = folder.take_secrets().unwrap();
    assert!(!are_new);
    assert_eq!(again.jwt_secret, made.jwt_secret);
    assert_eq!(again.door_key, made.door_key);
    let (other, _) = TestFolder::ready().take_secrets().unwrap();
    assert_ne!(other.jwt_secret, made.jwt_secret);
    assert_ne!(other.door_key, made.door_key);
}

#[test]
fn damaged_secrets_are_never_replaced_by_new_ones() {
    let folder = TestFolder::ready();
    fs::write(folder.secrets(), "JWT_SECRET=kept\n").unwrap();
    let refused = folder.take_secrets().err().unwrap().to_string();
    assert!(refused.contains("BITTERY_DOOR_KEY is missing"), "{refused}");
    let text = fs::read_to_string(folder.secrets()).unwrap();
    assert_eq!(text, "JWT_SECRET=kept\n");
}

const DUMP: &str = "CREATE TABLE vault ();\n--\n-- PostgreSQL database dump complete\n--\n";

/// A backup with these parts.
fn packed(folder: &DataFolder, parts: &[(&str, &str)]) -> PathBuf {
    let path = folder.path().join("some.tar");
    let mut tar = tar::Builder::new(fs::File::create(&path).unwrap());
    for (name, text) in parts {
        let mut header = tar::Header::new_gnu();
        header.set_size(text.len() as u64);
        header.set_mode(0o644);
        // Past the check of the library, which refuses to write such names.
        header.as_mut_bytes()[..name.len()].copy_from_slice(name.as_bytes());
        header.set_cksum();
        tar.append(&header, text.as_bytes()).unwrap();
    }
    tar.finish().unwrap();
    path
}

fn about(database: i64, has_files: bool) -> String {
    format!(r#"{{"release":"0.7.0","database":{database},"has_files":{has_files}}}"#)
}

#[test]
fn a_whole_backup_lies_ready() {
    let folder = TestFolder::ready();
    let about = about(20_261_226_000_000, true);
    let whole = [
        ("about.json", &*about),
        ("database.sql", DUMP),
        ("secrets.env", "JWT_SECRET=x\nBITTERY_DOOR_KEY=y\n"),
        ("files/vaults/vault_1/picture", "a picture"),
    ];
    let file = packed(&folder, &whole);
    assert_eq!(backup::prepare(&folder, &file).unwrap().release, "0.7.0");
    let ready = folder.restore();
    assert_eq!(
        fs::read_to_string(ready.join("database.sql")).unwrap(),
        DUMP
    );
    assert!(ready.join("files/vaults/vault_1/picture").exists());
    // A second one takes its place.
    backup::prepare(&folder, &file).unwrap();
}

#[test]
fn what_is_no_whole_backup_changes_nothing() {
    let folder = TestFolder::ready();
    let present = about(20_261_226_000_000, false);
    let with_files = about(20_261_226_000_000, true);
    let newer = about(20_991_231_000_000, false);
    for (parts, why) in [
        (&[("database.sql", DUMP)][..], "no backup"),
        (&[("about.json", &*present)], "not complete"),
        (
            &[("about.json", &*present), ("database.sql", "CREATE TABLE")],
            "not complete",
        ),
        (
            &[("about.json", &*with_files), ("database.sql", DUMP)],
            "not complete",
        ),
        (
            &[("about.json", &*newer), ("database.sql", DUMP)],
            "Update Bittery first",
        ),
        (&[("../outside", "x")], "no backup of Bittery"),
        (&[("files/../../outside", "x")], "no backup of Bittery"),
        (&[("/tmp/outside", "x")], "no backup of Bittery"),
        (&[("postgres/pg_hba.conf", "x")], "no backup of Bittery"),
    ] {
        let file = packed(&folder, parts);
        let refused = backup::prepare(&folder, &file).err().unwrap().to_string();
        assert!(refused.contains(why), "{parts:?}: {refused}");
        assert!(!folder.restore().exists());
        assert_eq!(fs::read_dir(folder.unfinished()).unwrap().count(), 0);
    }
    assert!(!folder.path().join("../outside").exists());
}

#[test]
fn a_backup_that_breaks_off_or_has_a_link_is_refused() {
    let folder = TestFolder::ready();
    let about = about(20_261_226_000_000, false);
    let file = packed(&folder, &[("about.json", &about), ("database.sql", DUMP)]);
    let bytes = fs::read(&file).unwrap();
    fs::write(&file, &bytes[..1100]).unwrap();
    assert!(backup::prepare(&folder, &file).is_err());

    let mut tar = tar::Builder::new(fs::File::create(&file).unwrap());
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(tar::EntryType::Symlink);
    header.set_size(0);
    tar.append_link(&mut header, "files", "/etc").unwrap();
    tar.finish().unwrap();
    drop(tar);
    assert!(backup::prepare(&folder, &file).is_err());
    assert!(!folder.restore().exists());
}

#[test]
fn the_newest_three_automatic_backups_stay_and_all_others() {
    let folder = TestFolder::ready();
    let start = SystemTime::now() - Duration::from_secs(1000);
    for (age, name) in [
        "bittery-0.6.0-a.tar",
        "update-0.10.0-to-1.0.0-b.tar",
        "update-0.7.0-to-1.0.0-c.tar",
        "update-0.8.0-to-1.0.0-d.tar",
        "update-0.9.0-to-1.0.0-e.tar",
        "notes.txt",
    ]
    .iter()
    .enumerate()
    {
        let file = fs::File::create(folder.backups().join(name)).unwrap();
        file.set_modified(start + Duration::from_secs(age as u64))
            .unwrap();
    }
    backup::keep_the_newest(&folder).unwrap();
    let mut left: Vec<_> = fs::read_dir(folder.backups())
        .unwrap()
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    left.sort();
    assert_eq!(
        left,
        [
            "bittery-0.6.0-a.tar",
            "notes.txt",
            "update-0.7.0-to-1.0.0-c.tar",
            "update-0.8.0-to-1.0.0-d.tar",
            "update-0.9.0-to-1.0.0-e.tar",
        ]
    );
}
