//! What can be tried without the programs of PostgreSQL. `scripts/self-hosting/one-container.sh` has the rest, with the image.
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::{
    fs,
    ops::Deref,
    path::{Path, PathBuf},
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
        folder.make_ready().unwrap();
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

#[cfg(unix)]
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
    folder.make_ready().unwrap();
    assert_eq!(fs::read_dir(folder.unfinished()).unwrap().count(), 0);
    assert!(folder.files().join("whole").exists());
}

#[cfg(unix)]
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
    #[cfg(unix)]
    {
        assert_eq!(mode(&folder.secrets()), 0o600);
        assert_eq!(mode(folder.path()), 0o700);
    }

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

const PRESENT: i64 = 20_261_228_121_456;
const SECRETS: &str = "JWT_SECRET=x\nBITTERY_DOOR_KEY=k7qm-x2pd-9rtw-h4vz-c3nb\n";

/// A backup of this content, as a folder.
fn sealed(folder: &DataFolder, database: i64, has_files: bool, parts: &[(&str, &str)]) -> PathBuf {
    let path = folder
        .path()
        .join(format!("made-{:016x}", rand::random::<u64>()));
    fs::create_dir(&path).unwrap();
    for (name, text) in parts {
        let file = path.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    backup::seal(&path, "0.7.0".to_owned(), database, has_files).unwrap();
    path
}

const WHOLE: [(&str, &str); 4] = [
    ("database.sql", "CREATE TABLE vault ();"),
    ("secrets.env", SECRETS),
    ("files/vaults/vault_1/picture", "a picture"),
    ("files/attachments/user_1/item_1/file", "an attachment"),
];

fn as_file(folder: &DataFolder, parts: &Path) -> PathBuf {
    let file = folder.path().join("some.tar");
    let _ = fs::remove_file(&file);
    backup::pack(parts, &file, fs4::available_space(parts).unwrap()).unwrap();
    file
}

fn refused(folder: &DataFolder, backup: &Path) -> String {
    let why = backup::prepare(folder, backup, false).err();
    let why = why.unwrap_or_else(|| panic!("{} was taken", backup.display()));
    assert!(!folder.restore().exists());
    assert_eq!(fs::read_dir(folder.unfinished()).unwrap().count(), 0);
    why.to_string()
}

#[test]
fn a_backup_needs_room_for_the_archive_and_the_encrypted_copy() {
    let folder = TestFolder::ready();
    let parts = sealed(&folder, PRESENT, true, &WHOLE);
    let tar = folder.unfinished().join("whole.tar");
    let one_copy = WHOLE.iter().map(|(_, text)| text.len() as u64).sum();
    assert!(backup::pack(&parts, &tar, one_copy).is_err());
    assert!(!tar.exists());
}

#[test]
fn a_whole_backup_lies_ready_from_a_file_and_from_a_folder() {
    let folder = TestFolder::ready();
    let parts = sealed(&folder, PRESENT, true, &WHOLE);
    for backup in [&parts, &as_file(&folder, &parts)] {
        let about = backup::prepare(&folder, backup, false).unwrap();
        assert_eq!(about.release, "0.7.0");
        for (name, text) in WHOLE {
            let ready = folder.restore().join(name);
            assert_eq!(fs::read_to_string(ready).unwrap(), text);
        }
        // The backup is still one afterwards.
        assert!(!parts.join("id").exists());
    }
}

/// Wherever a download or a full disk ends it. The database and the folder of the files come first, so for long it
/// looks like a backup of a Bittery without files.
#[test]
fn a_backup_that_breaks_off_anywhere_is_refused() {
    let folder = TestFolder::ready();
    let file = as_file(&folder, &sealed(&folder, PRESENT, true, &WHOLE));
    let bytes = fs::read(&file).unwrap();
    // The last two blocks are empty.
    for end in (0..bytes.len() - 1024).step_by(256) {
        fs::write(&file, &bytes[..end]).unwrap();
        refused(&folder, &file);
    }
}

#[test]
fn a_backup_with_other_content_than_was_saved_is_refused() {
    let folder = TestFolder::ready();
    let change = |what: &dyn Fn(&Path)| {
        let parts = sealed(&folder, PRESENT, true, &WHOLE);
        what(&parts);
        refused(&folder, &parts)
    };
    let picture = "files/vaults/vault_1/picture";
    for why in [
        change(&|parts| fs::write(parts.join(picture), "another").unwrap()),
        change(&|parts| fs::remove_file(parts.join(picture)).unwrap()),
        change(&|parts| fs::remove_dir_all(parts.join("files")).unwrap()),
        change(&|parts| fs::write(parts.join("files/more"), "x").unwrap()),
        change(&|parts| fs::write(parts.join("secrets.env"), "JWT_SECRET=").unwrap()),
        change(&|parts| fs::write(parts.join("database.sql"), "DROP").unwrap()),
    ] {
        assert!(why.contains("damaged"), "{why}");
    }
    let nothing = sealed(&folder, PRESENT, false, &[("secrets.env", SECRETS)]);
    assert!(refused(&folder, &nothing).contains("damaged"));
    let half = [WHOLE[0], ("secrets.env", "JWT_SECRET=x\n")];
    let half = sealed(&folder, PRESENT, false, &half);
    assert!(refused(&folder, &half).contains("BITTERY_DOOR_KEY is missing"));
}

#[test]
fn nothing_foreign_comes_out_of_a_backup() {
    let folder = TestFolder::ready();
    let file = folder.path().join("foreign.tar");
    for name in [
        "../outside",
        "files/../../outside",
        "/tmp/outside",
        "postgres/pg_hba.conf",
        "id",
    ] {
        let mut tar = tar::Builder::new(fs::File::create(&file).unwrap());
        let mut header = tar::Header::new_gnu();
        header.set_size(1);
        header.set_mode(0o644);
        // Past the library, which refuses to write such names.
        header.as_mut_bytes()[..name.len()].copy_from_slice(name.as_bytes());
        header.set_cksum();
        tar.append(&header, &b"x"[..]).unwrap();
        tar.finish().unwrap();
        assert!(refused(&folder, &file).contains("no backup"), "{name}");
    }
    let mut tar = tar::Builder::new(fs::File::create(&file).unwrap());
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(tar::EntryType::Symlink);
    header.set_size(0);
    tar.append_link(&mut header, "files", "/etc").unwrap();
    tar.finish().unwrap();
    drop(tar);
    assert!(refused(&folder, &file).contains("no backup"));
    assert!(!folder.path().join("../outside").exists());
}

#[test]
fn a_backup_of_a_newer_release_or_with_its_files_elsewhere_does_not_fit() {
    let folder = TestFolder::ready();
    let newer = sealed(&folder, 20_991_231_000_000, false, &WHOLE[..2]);
    assert!(refused(&folder, &newer).contains("newer than this one"));

    // Whoever prepares it may be another image with other settings than the Server that takes it over.
    for has_files in [true, false] {
        let parts = sealed(&folder, PRESENT, has_files, &WHOLE[..2]);
        let about = backup::prepare(&folder, &parts, false).unwrap();
        assert!(backup::assert_fits(&about, has_files).is_ok());
        let why = backup::assert_fits(&about, !has_files).unwrap_err();
        assert!(why.to_string().contains("BITTERY_STORAGE_"), "{why}");
        let mut about = about;
        about.database = 20_991_231_000_000;
        assert!(backup::assert_fits(&about, has_files).is_err());
    }
}

/// The start would refuse its Accounts only when what was here before is gone already.
#[test]
fn a_backup_whose_accounts_nobody_can_open_any_more_replaces_nothing() {
    let folder = TestFolder::ready();
    let before = sealed(&folder, 20_261_226_095_905, true, &WHOLE);
    assert!(refused(&folder, &before).contains("in an older way"));

    // Laid ready by the release before, and taken over by this one.
    let parts = sealed(&folder, PRESENT, true, &WHOLE);
    let mut about = backup::prepare(&folder, &parts, false).unwrap();
    about.database = 20_261_226_095_905;
    let why = backup::assert_fits(&about, true).unwrap_err().to_string();
    assert!(why.contains("in an older way"), "{why}");
}

#[test]
fn a_backup_with_files_elsewhere_brings_no_folder_for_them() {
    let folder = TestFolder::ready();
    let parts = sealed(&folder, PRESENT, false, &WHOLE[..2]);
    fs::create_dir(parts.join("files")).unwrap();
    assert!(refused(&folder, &parts).contains("damaged"));
}

#[test]
fn a_restore_that_has_begun_comes_to_its_end_before_another_one() {
    let folder = TestFolder::ready();
    let parts = sealed(&folder, PRESENT, true, &WHOLE);
    backup::prepare(&folder, &parts, false).unwrap();
    // The Server that runs is about to take it over.
    assert!(backup::prepare(&folder, &parts, true).is_err());
    // Nobody has started Bittery since.
    backup::prepare(&folder, &parts, false).unwrap();
    fs::write(folder.restore().join("has-begun"), "").unwrap();
    let why = backup::prepare(&folder, &parts, false).err().unwrap();
    assert!(why.to_string().contains("restoring another"), "{why}");
}

#[test]
fn a_backup_that_waits_stays_when_the_next_one_is_damaged() {
    let folder = TestFolder::ready();
    let good = sealed(&folder, PRESENT, true, &WHOLE);
    backup::prepare(&folder, &good, false).unwrap();
    let damaged = sealed(&folder, PRESENT, true, &WHOLE);
    fs::write(damaged.join("database.sql"), "DROP").unwrap();
    assert!(backup::prepare(&folder, &damaged, false).is_err());
    assert!(backup::look_through(&folder.restore()).is_ok());
}

/// The folder that somebody names may still change while the backup waits for the next start.
#[test]
fn what_waits_is_apart_from_what_it_was_made_of() {
    let folder = TestFolder::ready();
    let parts = sealed(&folder, PRESENT, true, &WHOLE);
    backup::prepare(&folder, &parts, false).unwrap();
    let picture = "files/vaults/vault_1/picture";
    fs::write(parts.join(picture), "another").unwrap();
    assert!(backup::look_through(&folder.restore()).is_ok());
    // And if it does change, the Server that takes it over sees it.
    fs::write(folder.restore().join(picture), "another").unwrap();
    assert!(backup::look_through(&folder.restore()).is_err());
}

#[test]
fn a_second_try_of_an_update_keeps_the_backup_from_before_the_first() {
    let folder = TestFolder::ready();
    let backup = || backup::backup_of_this_update(&folder);
    assert!(backup().unwrap().is_none());
    let name = "update-0.7.0-to-0.8.0-2027-01-31-030000";
    let made = folder.backups().join(name);
    fs::rename(sealed(&folder, PRESENT, true, &WHOLE), &made).unwrap();
    fs::write(folder.path().join("update"), name).unwrap();
    assert_eq!(backup().unwrap(), Some(made.clone()));

    // Without it nobody could go back any more, so the update does not go on.
    fs::remove_file(made.join("database.sql")).unwrap();
    let why = backup().unwrap_err().to_string();
    assert!(why.contains("delete the file"), "{why}");

    folder.note_release().unwrap();
    assert!(backup().unwrap().is_none());
}

#[test]
fn the_newest_three_automatic_backups_stay_and_all_others() {
    let folder = TestFolder::ready();
    let made = |name: &str| {
        let path = folder.backups().join(name);
        fs::create_dir(&path).unwrap();
        path
    };
    let old = made("update-0.9.0-to-0.10.0-2027-01-01-030000");
    let others = [
        made("update-0.10.0-to-0.11.0-2027-02-01-030000"),
        // The clock was wrong.
        made("update-0.11.0-to-0.12.0-2099-03-01-030000"),
    ];
    let older = made("update-0.8.0-to-0.9.0-2026-12-01-030000");
    let newest = made("update-0.12.0-to-0.13.0-2025-01-01-030000");
    let own = ["bittery-0.6.0-2026-12-27-030000.tar", "update-notes.txt"];
    for name in own {
        fs::write(folder.backups().join(name), "").unwrap();
    }
    backup::keep_the_newest(&folder, &newest).unwrap();
    assert!(newest.exists() && others.iter().all(|path| path.exists()));
    assert!(!old.exists() && !older.exists());
    assert!(own.iter().all(|name| folder.backups().join(name).exists()));
}
