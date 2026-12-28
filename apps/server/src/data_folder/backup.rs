//! A backup has the database as SQL, the secrets and the stored files, and last of all a list of everything in it with
//! its hash. One that somebody asks for is a single file. The one that the Server makes by itself before a new release
//! changes the database is a folder, because the stored files can be in there without taking their room twice.
//!
//! Backups, restores and the changes of a new release happen one after the other, see [`DataFolder::work_alone`].
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, BufReader},
    path::{Component, Path, PathBuf},
    time::Duration,
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{query, query_scalar, Connection, PgConnection, PgPool};
use time::{macros::format_description, OffsetDateTime};
use tracing::{error, info};

use super::{
    is_set,
    postgres::{self, tool},
    private_folder, sync_folder, write_whole, DataFolder, Failure,
};
use crate::db::{ARGON2ID, MIGRATIONS};

mod drive;
mod protection;
mod schedule;
mod transfer;
pub use protection::new_backup_key;
pub(crate) use schedule::record_coverage;
pub(crate) use schedule::{scheduled, status, BackupStatus};
use transfer::{check_mode, install_identity};
pub(super) use transfer::{configure, manual, move_stopped, prepare_file, prepare_update};
pub use transfer::{desktop_restore, finish_move, is_retired, move_pending, BackupControl};

const KEY: &str = super::https::KEY;
const DATABASE: &str = "database.sql";
const SECRETS: &str = "secrets.env";
const FILES: &str = "files";
/// The list. What has none is not complete.
const ABOUT: &str = "about.json";
/// Only in a restore that lies ready.
const ID: &str = "id";
const HAS_BEGUN: &str = "has-begun";
const CLAIM: &str = "claim";
/// So many of those that the Server makes by itself stay.
const AUTOMATIC: usize = 3;
const AUTOMATIC_PREFIX: &str = "update-";
/// Whoever holds this lock of PostgreSQL restores the database. It ends together with the transaction.
const RESTORING: i64 = 20_261_227;
const THIS_RELEASE: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Purpose {
    Recovery,
    Move,
    Update,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct About {
    purpose: Purpose,
    /// The release that worked with the database.
    pub(crate) release: String,
    /// The newest change of the database that is in it.
    pub(super) database: i64,
    /// Otherwise they lie with a storage service.
    pub(super) has_files: bool,
    /// The hash of everything else in the backup.
    pub(super) contents: BTreeMap<String, String>,
}

fn newest_migration() -> i64 {
    let versions = MIGRATIONS.iter().map(|migration| migration.version);
    versions.max().expect("there are migrations")
}

fn has_files(folder: &DataFolder) -> bool {
    folder.is_desktop() || !is_set("BITTERY_STORAGE_ENDPOINT")
}

impl DataFolder {
    fn release(&self) -> PathBuf {
        self.path().join("release")
    }
    /// Names the backup from before an update that has not come to its end yet.
    fn update(&self) -> PathBuf {
        self.path().join("update")
    }
    /// A restore that waits for the next start.
    pub(crate) fn restore(&self) -> PathBuf {
        self.path().join("restore")
    }
    /// Why the last one was not possible.
    pub(super) fn restore_failed(&self) -> PathBuf {
        self.path().join("restore-failed.txt")
    }

    /// The release that worked with this folder last. Whoever goes back to a backup needs its image.
    fn last_release(&self) -> String {
        let written = fs::read_to_string(self.release()).unwrap_or_default();
        let is_sign = |sign: u8| sign.is_ascii_alphanumeric() || b".-".contains(&sign);
        match written.trim() {
            release if !release.is_empty() && release.bytes().all(is_sign) => release.to_owned(),
            _ => "older".to_owned(),
        }
    }

    /// The database is as this release wants it, so an update has come to its end.
    pub(crate) fn note_release(&self) -> io::Result<()> {
        self.write_release(THIS_RELEASE)
    }

    fn write_release(&self, release: &str) -> io::Result<()> {
        write_whole(&self.release(), &self.unfinished(), release.as_bytes())?;
        if self.update().exists() {
            fs::remove_file(self.update())?;
            sync_folder(self.path())?;
        }
        Ok(())
    }
}

// ── Make ───────────────────────────────────────────────────

/// Before a new release changes a database that has something in it. If this fails, nothing is changed. Whoever calls
/// it works alone.
pub(crate) async fn make_before_migrations(
    folder: &DataFolder,
    pool: &PgPool,
    lock: &File,
) -> Result<(), Failure> {
    let is_new: bool = query_scalar("SELECT to_regclass('_sqlx_migrations') IS NULL")
        .fetch_one(pool)
        .await?;
    if is_new {
        return Ok(());
    }
    let done: Vec<i64> = query_scalar("SELECT version FROM _sqlx_migrations ORDER BY version")
        .fetch_all(pool)
        .await?;
    let changes_something = MIGRATIONS
        .iter()
        .any(|migration| !done.contains(&migration.version));
    let Some(newest) = done.last().filter(|_| changes_something) else {
        return Ok(());
    };
    if let Some(backup) = backup_of_this_update(folder)? {
        info!(backup = %backup.display(), "The update goes on. Its backup is there already");
        return Ok(());
    }
    info!("A new release changes the database. Making a backup first");
    let release = folder.last_release();
    let backup = async {
        let parts = gather(folder, &release, *newest, Purpose::Update, lock).await?;
        let name = format!("{AUTOMATIC_PREFIX}{release}-to-{THIS_RELEASE}");
        publish(folder, &parts, &name, "").await
    };
    let backup = backup.await.map_err(|error| {
        format!("The backup before the update failed, so the database was not changed. {error}")
    })?;
    let name = backup.file_name().unwrap_or_default().to_string_lossy();
    write_whole(&folder.update(), &folder.unfinished(), name.as_bytes())?;
    info!(backup = %backup.display(), "The backup is there");
    look_through(&backup)?;
    keep_the_newest(folder, &backup)?;
    Ok(())
}

/// A try that failed may have done some of its changes, so only the backup from before the first one helps. Without it
/// nobody could go back any more, and that is for a person to decide.
pub(super) fn backup_of_this_update(folder: &DataFolder) -> Result<Option<PathBuf>, Failure> {
    let Ok(name) = fs::read_to_string(folder.update()) else {
        return Ok(None);
    };
    let backup = folder.backups().join(name.trim());
    look_through(&backup).map_err(|error| {
        format!(
            "An update has not come to its end, and the backup from before it, {}, is not usable: {error} Nothing was changed. To go on without it, delete the file {}. Bittery then makes a backup of the database as it is now.",
            backup.display(),
            folder.update().display()
        )
    })?;
    Ok(Some(backup))
}

/// Everything that belongs to a backup, in a folder that is complete and on the disk.
async fn gather(
    folder: &DataFolder,
    release: &str,
    database: i64,
    purpose: Purpose,
    lock: &File,
) -> Result<PathBuf, Failure> {
    let parts = folder
        .unfinished()
        .join(format!("backup-{:016x}", rand::random::<u64>()));
    private_folder(&parts)?;
    let result = async {
        // Before the files: one that comes later is in none of the two, and nothing is deleted meanwhile.
        let dump = tool("pg_dump", folder)
            .args(["--no-owner", "--no-privileges", "--file"])
            .arg(parts.join(DATABASE))
            .status()
            .await?;
        if !dump.success() {
            return Err(Failure::from(
                "The database could not be written into a file. Does Bittery run, and is there room on the disk?",
            ));
        }
        let (folder, parts, release) = (folder.clone(), parts.clone(), release.to_owned());
        let gathering = lock.try_clone()?;
        tokio::task::spawn_blocking(move || {
            // Cancellation can drop the async owner while this filesystem task is still running.
            let _gathering = gathering;
            // Only a deliberate move needs the old identity. Recovery generates a new one.
            if purpose == Purpose::Move {
                fs::copy(folder.secrets(), parts.join(SECRETS))?;
            }
            let has_files = has_files(&folder);
            if has_files {
                link_all(&folder.files(), &parts.join(FILES))?;
            }
            if purpose == Purpose::Move && folder.path().join(KEY).try_exists()? {
                let key = super::https::read_key(&folder).map_err(io::Error::other)?;
                fs::write(parts.join(KEY), key.serialized_der())?;
            }
            seal_for(&parts, release, database, has_files, purpose)
        })
        .await??;
        Ok(())
    }
    .await;
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&parts);
        return Err(error);
    }
    Ok(parts)
}

/// Writes the list. Nothing comes into the backup after it.
#[cfg(test)]
pub(super) fn seal(
    parts: &Path,
    release: String,
    database: i64,
    has_files: bool,
) -> io::Result<()> {
    seal_for(parts, release, database, has_files, Purpose::Update)
}

fn seal_for(
    parts: &Path,
    release: String,
    database: i64,
    has_files: bool,
    purpose: Purpose,
) -> io::Result<()> {
    let about = About {
        purpose,
        release,
        database,
        has_files,
        contents: hashes(parts)?,
    };
    fs::write(parts.join(ABOUT), serde_json::to_vec_pretty(&about)?)?;
    sync_everything(parts)
}

/// The files of Bittery never change, a new one only takes the place of another. So a second name for one is as good as
/// a copy and takes no room. Some disks know no second names.
fn link_all(from: &Path, to: &Path) -> io::Result<()> {
    take_all(from, to, |from, to| {
        fs::hard_link(from, to).or_else(|_| fs::copy(from, to).map(|_| ()))
    })
}

fn take_all(from: &Path, to: &Path, take: fn(&Path, &Path) -> io::Result<()>) -> io::Result<()> {
    private_folder(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        let kind = entry.file_type()?;
        // Bittery makes neither links nor such names. They may come from whoever looks into the folder.
        if entry.file_name().to_str().is_none() || !(kind.is_dir() || kind.is_file()) {
            continue;
        }
        if kind.is_dir() {
            take_all(&entry.path(), &target, take)?;
        } else {
            take(&entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Every file below this folder by its name in it.
fn hashes(folder: &Path) -> io::Result<BTreeMap<String, String>> {
    fn collect(root: &Path, folder: &Path, found: &mut BTreeMap<String, String>) -> io::Result<()> {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let path = entry.path();
            if entry.file_type()?.is_dir() {
                collect(root, &path, found)?;
                continue;
            }
            let mut hash = Sha256::new();
            io::copy(&mut File::open(&path)?, &mut HashWriter(&mut hash))?;
            let name = path.strip_prefix(root).expect("it is below the root");
            found.insert(
                name.to_string_lossy()
                    .replace(std::path::MAIN_SEPARATOR, "/"),
                hex::encode(hash.finalize()),
            );
        }
        Ok(())
    }
    let mut found = BTreeMap::new();
    collect(folder, folder, &mut found)?;
    Ok(found)
}

struct HashWriter<'a>(&'a mut Sha256);

impl io::Write for HashWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.update(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(super) fn pack(parts: &Path, to: &Path, available: u64) -> io::Result<()> {
    let about = read_about(parts)?;
    // The tar and its encrypted copy overlap on the database disk. Reject
    // known shortages before writing either one. Other writers can still race us.
    let mut room = (available / 2).saturating_sub(1024); // two end blocks
    for name in about.contents.keys().map(String::as_str).chain([ABOUT]) {
        let bytes = fs::metadata(parts.join(name))?.len().next_multiple_of(512);
        room = room
            .checked_sub(512 + bytes)
            .ok_or(io::ErrorKind::StorageFull)?;
    }
    let mut tar = tar::Builder::new(super::private_file(to)?);
    for name in about.contents.keys() {
        tar.append_path_with_name(parts.join(name), name)?;
    }
    // The last one, so a backup that broke off has none.
    tar.append_path_with_name(parts.join(ABOUT), ABOUT)?;
    tar.into_inner()?.sync_all()
}

/// Gives something complete its place among the backups. Two never have the same name.
async fn publish(
    folder: &DataFolder,
    complete: &Path,
    name: &str,
    ending: &str,
) -> Result<PathBuf, Failure> {
    loop {
        let now = OffsetDateTime::now_utc()
            .format(format_description!(
                "[year]-[month]-[day]-[hour][minute][second]"
            ))
            .expect("a fixed format");
        let target = folder.backups().join(format!("{name}-{now}{ending}"));
        if !target.exists() {
            fs::rename(complete, &target)?;
            sync_folder(&folder.backups())?;
            return Ok(target);
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
}

/// `newest` stays, whatever its name says: the clock may have been wrong before, or is now.
pub(super) fn keep_the_newest(folder: &DataFolder, newest: &Path) -> io::Result<()> {
    let mut automatic = Vec::new();
    for entry in fs::read_dir(folder.backups())? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_automatic = name.starts_with(AUTOMATIC_PREFIX) && entry.file_type()?.is_dir();
        if is_automatic && entry.path() != newest {
            // Its last part is the time.
            let time = name.len().saturating_sub("2027-01-31-030000".len());
            automatic.push((
                name.get(time..).unwrap_or_default().to_owned(),
                entry.path(),
            ));
        }
    }
    automatic.sort();
    let too_many = automatic.len().saturating_sub(AUTOMATIC - 1);
    for (_, path) in &automatic[..too_many] {
        fs::remove_dir_all(path)?;
    }
    Ok(())
}

// ── Restore ────────────────────────────────────────────────

/// Looks through a backup and lays it ready. The Server takes it over at its next start. A Server that runs has the
/// same settings as this process, so then it is known already whether the backup fits.
#[cfg(test)]
pub(super) fn prepare(
    folder: &DataFolder,
    backup: &Path,
    is_for_running: bool,
) -> Result<About, Failure> {
    stage(folder, backup, is_for_running, Purpose::Update, None)
}

fn stage(
    folder: &DataFolder,
    backup: &Path,
    is_for_running: bool,
    purpose: Purpose,
    key: Option<&str>,
) -> Result<About, Failure> {
    let _alone = folder.work_alone()?;
    let waits = folder.restore().try_exists()?;
    if waits
        && (is_for_running
            || folder.restore().join(HAS_BEGUN).try_exists()?
            || purpose != Purpose::Update
            || read_about(&folder.restore())?.purpose != Purpose::Update)
    {
        return Err("Bittery is restoring another backup. Let it come to its end, then repeat this command.".into());
    }
    let parts = folder
        .unfinished()
        .join(format!("restore-{:016x}", rand::random::<u64>()));
    private_folder(&parts)?;
    let prepared = (|| {
        let mut received = None;
        if let Some(key) = key {
            let tar = parts.join("whole.tar");
            received = Some(protection::decrypt(backup, key, &tar)?);
            unpack(&tar, &parts)?;
            fs::remove_file(tar)?;
        } else if backup.starts_with(folder.backups()) && backup.is_dir() {
            link_all(backup, &parts)?;
        } else if backup.is_dir() {
            // Nobody knows who writes into this one later.
            take_all(backup, &parts, |from, to| fs::copy(from, to).map(|_| ()))?;
        } else {
            unpack(backup, &parts)?;
        }
        let about = look_through(&parts)?;
        if purpose != about.purpose {
            return Err("Only a final move file can transfer identity. For that file choose Move explicitly.".into());
        }
        assert_not_too_old(&about)?;
        check_mode(folder, &about)?;
        if is_for_running {
            assert_fits(&about, has_files(folder))?;
        }
        let id = format!("{:032x}", rand::random::<u128>());
        fs::write(parts.join(ID), &id)?;
        // A crash cannot leave a consumed handoff with no staged restore. The receipt belongs
        // to this destination alone, so a second computer cannot finish its own restore with it.
        if purpose == Purpose::Move {
            let from = backup.canonicalize()?;
            let expected = received.ok_or("Missing authenticated move file.")?;
            let name = schedule::handoff_name(&expected);
            if backup.file_name() != name.file_name() || from.file_name() != name.file_name() {
                return Err(format!("Keep the original move filename: {}", name.display()).into());
            }
            if !fs::symlink_metadata(backup)?.is_file() || schedule::checksum(&from)? != expected {
                return Err("The move file changed during the transfer.".into());
            }
            let proof = (from, expected);
            fs::write(parts.join(CLAIM), serde_json::to_vec(&proof)?)?;
        }
        sync_everything(&parts)?;
        // Nobody has started Bittery since the other one, and somebody has decided anew.
        if waits {
            put_away(folder)?;
        }
        let _ = fs::remove_file(folder.restore_failed());
        fs::rename(&parts, folder.restore())?;
        sync_folder(folder.path())?;
        if purpose == Purpose::Move {
            let used = backup.with_extension(format!("{id}.used"));
            if let Err(error) = drive::claim(backup, &used) {
                put_away(folder)?;
                return Err(error);
            }
            finish_claim(folder, &id)?;
        }
        Ok(about)
    })();
    if prepared.is_err() {
        let _ = fs::remove_dir_all(&parts);
    }
    prepared
}

/// A restart after the drive rename can complete the receipt. Before the rename the original
/// handoff is still usable and the unclaimed staging area must never become a running Server.
fn finish_claim(folder: &DataFolder, id: &str) -> Result<(), Failure> {
    let claim = folder.restore().join(CLAIM);
    let (from, expected): (Option<PathBuf>, String) = serde_json::from_slice(&fs::read(&claim)?)?;
    let Some(from) = from else {
        return Ok(());
    };
    let used = from.with_extension(format!("{id}.used"));
    if !used.try_exists()? {
        if !from.try_exists()? || schedule::checksum(&from)? != expected {
            return Err("Reconnect the drive with the original move file before starting.".into());
        }
        drive::claim(&from, &used)?;
    }
    if schedule::checksum(&used)? != expected {
        return Err("The move file changed during the transfer.".into());
    }
    drive::sync_directory(used.parent().ok_or("Missing move folder")?)?;
    // Completion is positive evidence. A missing receipt is never success.
    write_whole(
        &claim,
        &folder.unfinished(),
        &serde_json::to_vec(&(None::<PathBuf>, expected))?,
    )?;
    Ok(())
}

fn unpack(backup: &Path, to: &Path) -> Result<(), Failure> {
    let file = File::open(backup).map_err(|error| format!("{}: {error}", backup.display()))?;
    let damaged =
        |error: io::Error| format!("{} is damaged or no backup. {error}", backup.display());
    let mut tar = tar::Archive::new(BufReader::new(file));
    tar.set_overwrite(false);
    tar.set_preserve_permissions(false);
    tar.set_preserve_mtime(false);
    for entry in tar.entries().map_err(damaged)? {
        let mut entry = entry.map_err(damaged)?;
        let path = entry.path().map_err(damaged)?.into_owned();
        let is_expected = match path.components().next() {
            Some(Component::Normal(first)) if first == FILES => true,
            Some(Component::Normal(_)) => [ABOUT, DATABASE, SECRETS, KEY]
                .iter()
                .any(|name| path == Path::new(name)),
            _ => false,
        };
        // Anything else, such as a link, is not from Bittery.
        let is_file = entry.header().entry_type().is_file();
        if !is_expected || !is_file || !entry.unpack_in(to).map_err(damaged)? {
            return Err(format!("{} is no backup of Bittery.", backup.display()).into());
        }
    }
    Ok(())
}

fn read_about(parts: &Path) -> io::Result<About> {
    Ok(serde_json::from_slice(&fs::read(parts.join(ABOUT))?)?)
}

/// Everything that the list names has to be there as it was, and nothing else.
pub(super) fn look_through(parts: &Path) -> Result<About, Failure> {
    let about = read_about(parts)
        .map_err(|_| "This is no backup of a Bittery in one container, or it is not complete.")?;
    assert_not_newer(&about)?;
    let mut contents = hashes(parts)?;
    for own in [ABOUT, ID, HAS_BEGUN] {
        contents.remove(own);
    }
    if about.purpose == Purpose::Move {
        contents.remove(CLAIM);
    }
    let has_other_files = !about.has_files && parts.join(FILES).exists();
    if contents != about.contents || !contents.contains_key(DATABASE) || has_other_files {
        return Err("This backup is damaged. What is in it is not what was saved.".into());
    }
    if contents.contains_key(KEY) {
        if about.purpose != Purpose::Move {
            return Err("Unexpected HTTPS key.".into());
        }
        rcgen::KeyPair::try_from(fs::read(parts.join(KEY))?.as_slice())?;
    }
    let secrets = parts.join(SECRETS);
    if secrets.exists() {
        super::read_secrets(&secrets)?;
    }
    Ok(about)
}

fn assert_not_newer(about: &About) -> Result<(), Failure> {
    if about.database > newest_migration() {
        return Err(format!(
            "This backup is from Bittery {}, which is newer than this one ({THIS_RELEASE}). Use the image of that release or a newer one. Nothing was changed.",
            about.release
        )
        .into());
    }
    Ok(())
}

/// The start would refuse its Accounts as well, but only after the backup has replaced everything.
fn assert_not_too_old(about: &About) -> Result<(), Failure> {
    if about.database < ARGON2ID {
        return Err(format!(
            "This backup is from Bittery {}, which turned passwords into keys in an older way, and this one ({THIS_RELEASE}) cannot open its accounts. Use the image of that release. Nothing was changed.",
            about.release
        )
        .into());
    }
    Ok(())
}

pub(super) fn assert_fits(about: &About, has_files_here: bool) -> Result<(), Failure> {
    assert_not_newer(about)?;
    assert_not_too_old(about)?;
    match (about.has_files, has_files_here) {
        (true, false) => Err("This backup has its files in it, but BITTERY_STORAGE_ENDPOINT names a storage service. Start Bittery without the BITTERY_STORAGE_ settings. Nothing was changed.".into()),
        (false, true) => Err("The files of this backup lie with a storage service. Start Bittery with the BITTERY_STORAGE_ settings from that time. Nothing was changed.".into()),
        _ => Ok(()),
    }
}

fn sync_everything(folder: &Path) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            sync_everything(&entry.path())?;
        } else {
            // FlushFileBuffers on Windows also needs the right to write.
            File::options()
                .read(true)
                .write(cfg!(windows))
                .open(entry.path())?
                .sync_all()?;
        }
    }
    sync_folder(folder)
}

/// Comes back once somebody has laid a backup ready.
pub(crate) async fn is_asked_for(folder: &DataFolder) {
    while !folder.restore().exists() {
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

/// Takes over a backup that lies ready. A start that ends in between goes on at the next one, because the database
/// itself says whether it is restored. Whoever calls this works alone.
///
/// An error stops the Server and leaves the backup where it is. That is so if it does not fit to this image or its
/// settings, and if nobody can say how far it came.
pub(crate) async fn take_over(folder: &DataFolder) -> Result<(), Failure> {
    let parts = folder.restore();
    if !parts.try_exists()? {
        return Ok(());
    }
    let about = read_about(&parts)?;
    check_mode(folder, &about)?;
    assert_fits(&about, has_files(folder))?;
    let id = fs::read_to_string(parts.join(ID))?;
    if about.purpose == Purpose::Move {
        finish_claim(folder, &id)?;
    }
    if restored_last(folder).await?.as_deref() != Some(&*id) {
        info!("Restoring a backup");
        // It may have waited here for long.
        if let Err(error) = look_through(&parts) {
            return give_up(folder, about.purpose, &error.to_string());
        }
        fs::write(parts.join(HAS_BEGUN), "")?;
        sync_folder(&parts)?;
        restore_database(folder, &parts, &id, about.purpose).await?;
        // Whatever the program has said, the database knows.
        if restored_last(folder).await?.as_deref() != Some(&*id) {
            return give_up(
                folder,
                about.purpose,
                "The database in the backup could not be restored.",
            );
        }
    }

    let (new, old) = (parts.join(FILES), parts.join("files-before"));
    if about.has_files {
        // The backup of a Bittery without any file has no folder for them.
        if !new.exists() && !old.exists() {
            private_folder(&new)?;
        }
        if folder.files().exists() && !old.exists() {
            fs::rename(folder.files(), &old)?;
            sync_folder(&parts)?;
        }
        if new.exists() {
            // The start has made an empty one.
            if folder.files().exists() {
                fs::remove_dir_all(folder.files())?;
            }
            fs::rename(&new, folder.files())?;
            sync_folder(folder.path())?;
        }
    }
    install_identity(folder, &parts, &about)?;
    folder.write_release(&about.release)?;
    put_away(folder)?;
    info!("The backup is restored");
    Ok(())
}

fn give_up(folder: &DataFolder, purpose: Purpose, why: &str) -> Result<(), Failure> {
    // The operator may have isolated a compromised installation or already consumed a
    // move. Only the private pre-update rollback can return to the previous Server.
    if purpose != Purpose::Update {
        return Err(format!("{why} The Server stays stopped. Correct the problem and restart to retry the staged restore.").into());
    }
    let why = format!("{why} Nothing was changed.");
    error!("{why}");
    let unfinished = folder.unfinished();
    write_whole(&folder.restore_failed(), &unfinished, why.as_bytes())?;
    put_away(folder)
}

/// In one step, so that nobody finds half of it.
fn put_away(folder: &DataFolder) -> Result<(), Failure> {
    let away = folder.unfinished().join("restored");
    fs::rename(folder.restore(), &away)?;
    sync_folder(folder.path())?;
    fs::remove_dir_all(away)?;
    Ok(())
}

/// The restore that this database is from. It stands in the comment of the schema, which every restore makes anew.
async fn restored_last(folder: &DataFolder) -> Result<Option<String>, Failure> {
    let mut database = PgConnection::connect(&postgres::url(folder)).await?;
    // The program can be gone while its transaction still comes to its end. This waits for that.
    query("SELECT pg_advisory_lock($1)")
        .bind(RESTORING)
        .execute(&mut database)
        .await?;
    let id = query_scalar("SELECT obj_description('public'::regnamespace, 'pg_namespace')")
        .fetch_one(&mut database)
        .await?;
    database.close().await?;
    Ok(id)
}

/// Only recovery and rollback go back in time. A final move continues the same
/// Sync history and keeps existing Sessions. All of this is one transaction.
async fn restore_database(
    folder: &DataFolder,
    parts: &Path,
    id: &str,
    purpose: Purpose,
) -> io::Result<()> {
    let end_access = match purpose {
        Purpose::Move => "SELECT 1",
        Purpose::Update | Purpose::Recovery => {
            "UPDATE public.sync_history SET id = DEFAULT;
            DELETE FROM public.session;
            DELETE FROM public.login_attempt;
            DELETE FROM public.verification_code;
            DELETE FROM public.team_invitation WHERE status = 'pending';
            UPDATE public.share_link SET status = 'revoked', ended_at = now(), token_hash = NULL,
                encrypted_item_data = NULL, encryption_iv = NULL WHERE status = 'active';"
        }
    };
    tool("psql", folder)
        .args(["--no-psqlrc", "--quiet", "--single-transaction"])
        .args(["--set", "ON_ERROR_STOP=1"])
        .stdout(std::process::Stdio::null())
        .arg("--command")
        .arg(format!("SELECT pg_advisory_xact_lock({RESTORING})"))
        .args(["--command", "SET client_min_messages = warning"])
        .args(["--command", "DROP SCHEMA public CASCADE"])
        .args(["--command", "CREATE SCHEMA public"])
        .arg("--file")
        .arg(parts.join(DATABASE))
        .args(["--command", end_access])
        .arg("--command")
        .arg(format!("COMMENT ON SCHEMA public IS '{id}'"))
        .status()
        .await?;
    Ok(())
}
