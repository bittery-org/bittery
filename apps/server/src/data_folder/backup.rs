//! A backup is one file: the database as SQL, the secrets and the stored files. The one that the Server makes by itself
//! before a new release changes the database leaves the files out, because a release does not change them.
use std::{
    fs::{self, File},
    io::{self, BufReader, Read, Seek, SeekFrom},
    path::{Component, Path, PathBuf},
    time::Duration,
};

use serde::{Deserialize, Serialize};
use sqlx::{query_scalar, PgPool};
use time::{macros::format_description, OffsetDateTime};
use tracing::{error, info};

use super::{postgres::tool, private_folder, sync_folder, write_whole, DataFolder, Failure};
use crate::db::MIGRATIONS;

const DATABASE: &str = "database.sql";
const SECRETS: &str = "secrets.env";
const FILES: &str = "files";
const ABOUT: &str = "about.json";
/// So many of those that the Server makes by itself stay.
const AUTOMATIC: usize = 3;
const AUTOMATIC_PREFIX: &str = "update-";
/// The last words of `pg_dump`.
const END_OF_DUMP: &str = "PostgreSQL database dump complete";

#[derive(Serialize, Deserialize)]
pub(crate) struct About {
    /// The release that worked with the database.
    pub(crate) release: String,
    /// The newest change of the database that is in it.
    database: i64,
    has_files: bool,
}

fn newest_migration() -> i64 {
    let versions = MIGRATIONS.iter().map(|migration| migration.version);
    versions.max().expect("there are migrations")
}

const THIS_RELEASE: &str = env!("CARGO_PKG_VERSION");

impl DataFolder {
    fn release(&self) -> PathBuf {
        self.path().join("release")
    }
    /// The release that worked with this folder last. Whoever goes back to a backup needs its image.
    fn last_release(&self) -> String {
        let written = fs::read_to_string(self.release()).unwrap_or_default();
        let is_release = |text: &str| {
            text.bytes()
                .all(|sign| sign.is_ascii_alphanumeric() || b".-".contains(&sign))
        };
        match written.trim() {
            release if !release.is_empty() && is_release(release) => release.to_owned(),
            _ => "older".to_owned(),
        }
    }
    pub(crate) fn note_release(&self) -> io::Result<()> {
        write_whole(&self.release(), &self.unfinished(), THIS_RELEASE.as_bytes())
    }
    /// A restore that waits for the next start.
    pub(crate) fn restore(&self) -> PathBuf {
        self.path().join("restore")
    }
    /// Why the last one was not possible.
    pub(super) fn restore_failed(&self) -> PathBuf {
        self.path().join("restore-failed.txt")
    }
}

/// The database has to run. People go on working meanwhile.
pub(crate) async fn make(folder: &DataFolder) -> Result<PathBuf, Failure> {
    // From here on no file is deleted, so every one that the database names is in the backup.
    let files = File::open(folder.files())?;
    files.lock()?;
    let about = About {
        release: THIS_RELEASE.to_owned(),
        database: newest_migration(),
        has_files: true,
    };
    write(folder, &format!("bittery-{THIS_RELEASE}"), about).await
}

/// Before a new release changes a database that has something in it. If this fails, nothing is changed.
pub(crate) async fn make_before_migrations(
    folder: &DataFolder,
    pool: &PgPool,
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
    info!("A new release changes the database. Making a backup first");
    let about = About {
        release: folder.last_release(),
        database: *newest,
        has_files: false,
    };
    let name = format!("{AUTOMATIC_PREFIX}{}-to-{THIS_RELEASE}", about.release);
    let backup = write(folder, &name, about).await.map_err(|error| {
        format!("The backup before the update failed, so the database was not changed. {error}")
    })?;
    info!(backup = %backup.display(), "The backup is there");
    keep_the_newest(folder)?;
    Ok(())
}

async fn write(folder: &DataFolder, name: &str, about: About) -> Result<PathBuf, Failure> {
    let parts = folder
        .unfinished()
        .join(format!("backup-{:016x}", rand::random::<u64>()));
    private_folder(&parts)?;
    let result = async {
        let dump = tool("pg_dump", folder)
            .args(["--no-owner", "--no-privileges", "--file"])
            .arg(parts.join(DATABASE))
            .status()
            .await?;
        if !dump.success() {
            return Err("The database could not be read. Does Bittery run?".into());
        }
        let now = OffsetDateTime::now_utc()
            .format(format_description!(
                "[year]-[month]-[day]-[hour][minute][second]"
            ))
            .expect("a fixed format");
        let target = folder.backups().join(format!("{name}-{now}.tar"));
        let (folder, parts, to) = (folder.clone(), parts.clone(), target.clone());
        tokio::task::spawn_blocking(move || pack(&folder, &parts, &about, &to)).await??;
        Ok(target)
    }
    .await;
    let _ = fs::remove_dir_all(&parts);
    result
}

fn pack(folder: &DataFolder, parts: &Path, about: &About, to: &Path) -> io::Result<()> {
    let whole = parts.join("whole.tar");
    let mut tar = tar::Builder::new(super::private_file(&whole)?);
    let about_text = serde_json::to_vec_pretty(about)?;
    let mut header = tar::Header::new_gnu();
    header.set_size(about_text.len() as u64);
    header.set_mode(0o600);
    header.set_cksum();
    tar.append_data(&mut header, ABOUT, about_text.as_slice())?;
    tar.append_path_with_name(parts.join(DATABASE), DATABASE)?;
    // A Server with secrets in its environment has none here.
    if folder.secrets().exists() {
        tar.append_path_with_name(folder.secrets(), SECRETS)?;
    }
    if about.has_files {
        tar.append_dir_all(FILES, folder.files())?;
    }
    tar.into_inner()?.sync_all()?;
    fs::rename(&whole, to)?;
    sync_folder(&folder.backups())
}

pub(super) fn keep_the_newest(folder: &DataFolder) -> io::Result<()> {
    let mut automatic = Vec::new();
    for file in fs::read_dir(folder.backups())? {
        let file = file?;
        if file
            .file_name()
            .to_string_lossy()
            .starts_with(AUTOMATIC_PREFIX)
        {
            automatic.push((file.metadata()?.modified()?, file.path()));
        }
    }
    automatic.sort();
    let too_many = automatic.len().saturating_sub(AUTOMATIC);
    for (_, path) in &automatic[..too_many] {
        fs::remove_file(path)?;
    }
    Ok(())
}

/// Looks through a backup and lays it ready. The Server takes it over at its next start.
pub(crate) fn prepare(folder: &DataFolder, backup: &Path) -> Result<About, Failure> {
    let parts = folder
        .unfinished()
        .join(format!("restore-{:016x}", rand::random::<u64>()));
    private_folder(&parts)?;
    let prepared = unpack(backup, &parts).and_then(|()| look_through(&parts));
    match prepared {
        Ok(about) => {
            let _ = fs::remove_file(folder.restore_failed());
            if folder.restore().exists() {
                fs::remove_dir_all(folder.restore())?;
            }
            fs::rename(&parts, folder.restore())?;
            sync_folder(folder.path())?;
            Ok(about)
        }
        Err(error) => {
            let _ = fs::remove_dir_all(&parts);
            Err(error)
        }
    }
}

fn unpack(backup: &Path, to: &Path) -> Result<(), Failure> {
    let file = File::open(backup).map_err(|error| format!("{}: {error}", backup.display()))?;
    let damaged =
        |error: io::Error| format!("{} is damaged or no backup. {error}", backup.display());
    let mut tar = tar::Archive::new(BufReader::new(file));
    tar.set_preserve_permissions(false);
    tar.set_preserve_mtime(false);
    for entry in tar.entries().map_err(damaged)? {
        let mut entry = entry.map_err(damaged)?;
        let path = entry.path().map_err(damaged)?.into_owned();
        let is_expected = match path.components().next() {
            Some(Component::Normal(first)) if first == FILES => true,
            Some(Component::Normal(_)) => [ABOUT, DATABASE, SECRETS]
                .iter()
                .any(|name| path == Path::new(name)),
            _ => false,
        };
        let kind = entry.header().entry_type();
        // Anything else, such as a link, is not from Bittery.
        if !is_expected || !(kind.is_file() || kind.is_dir()) || !entry.unpack_in(to)? {
            return Err(format!("{} is no backup of Bittery.", backup.display()).into());
        }
    }
    Ok(())
}

fn look_through(parts: &Path) -> Result<About, Failure> {
    let about = fs::read(parts.join(ABOUT))
        .map_err(|_| "This is no backup of a Bittery in one container.")?;
    let about: About = serde_json::from_slice(&about)?;
    if about.database > newest_migration() {
        return Err(format!(
            "This backup is from Bittery {}, which is newer than this one ({}). Update Bittery first.",
            about.release, THIS_RELEASE
        )
        .into());
    }
    let dump = parts.join(DATABASE);
    if !dump.is_file() || !is_whole(&dump)? || (about.has_files && !parts.join(FILES).is_dir()) {
        return Err("This backup is not complete.".into());
    }
    sync_everything(parts)?;
    Ok(about)
}

fn is_whole(dump: &Path) -> io::Result<bool> {
    let mut file = File::open(dump)?;
    let length = file.metadata()?.len();
    file.seek(SeekFrom::Start(length.saturating_sub(400)))?;
    let mut end = Vec::new();
    file.read_to_end(&mut end)?;
    Ok(String::from_utf8_lossy(&end).contains(END_OF_DUMP))
}

fn sync_everything(folder: &Path) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            sync_everything(&entry.path())?;
        } else {
            File::open(entry.path())?.sync_all()?;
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

/// Takes over a backup that lies ready. Each step can be repeated, so a computer that ends in between goes on at its
/// next start. A backup that does not fit leaves everything as it was, and Bittery starts with that.
pub(crate) async fn take_over(folder: &DataFolder) -> Result<(), Failure> {
    let parts = folder.restore();
    if !parts.exists() {
        return Ok(());
    }
    info!("Restoring a backup");
    // One transaction. Without a session each device asks for the master password once, also one that was signed out
    // after the backup. The first of the last two lines helps devices that were away for long to see that the Server
    // went back in time.
    let restored = tool("psql", folder)
        .args(["--no-psqlrc", "--quiet", "--single-transaction"])
        .args(["--set", "ON_ERROR_STOP=1", "--output", "/dev/null"])
        .args(["--command", "SET client_min_messages = warning"])
        .args(["--command", "DROP SCHEMA public CASCADE"])
        .args(["--command", "CREATE SCHEMA public"])
        .arg("--file")
        .arg(parts.join(DATABASE))
        .args(["--command", "UPDATE public.sync_history SET id = DEFAULT"])
        .args(["--command", "DELETE FROM public.session"])
        .status()
        .await?;
    if !restored.success() {
        let why = "The database in the backup could not be read. Nothing was changed.";
        error!("{why} The lines above say more");
        write_whole(
            &folder.restore_failed(),
            &folder.unfinished(),
            why.as_bytes(),
        )?;
        fs::remove_dir_all(&parts)?;
        return Ok(());
    }

    let (new, old) = (parts.join(FILES), parts.join("files-before"));
    if new.exists() {
        if folder.files().exists() && !old.exists() {
            fs::rename(folder.files(), &old)?;
        }
        if folder.files().exists() {
            fs::remove_dir_all(folder.files())?;
        }
        fs::rename(&new, folder.files())?;
    }
    if parts.join(SECRETS).exists() {
        let secrets = fs::read(parts.join(SECRETS))?;
        write_whole(&folder.secrets(), &folder.unfinished(), &secrets)?;
    }
    let about: About = serde_json::from_slice(&fs::read(parts.join(ABOUT))?)?;
    write_whole(
        &folder.release(),
        &folder.unfinished(),
        about.release.as_bytes(),
    )?;
    fs::remove_dir_all(&parts)?;
    sync_folder(folder.path())?;
    info!("The backup is restored");
    Ok(())
}
