use super::{
    schedule::{self, Kind},
    stage, sync_folder, write_whole, About, DataFolder, Failure, Purpose, AUTOMATIC_PREFIX, KEY,
    SECRETS,
};
use crate::data_folder::postgres::OwnPostgres;
use std::{
    fs,
    path::{Path, PathBuf},
};

/// A capability of the running Desktop Server, including the private connection of this start.
#[derive(Clone)]
pub struct BackupControl(pub(crate) DataFolder);

impl BackupControl {
    pub async fn configure(&self, directory: &Path, key: &str) -> Result<PathBuf, Failure> {
        configure(&self.0, directory, key).await
    }

    pub async fn save(&self) -> Result<PathBuf, Failure> {
        manual(&self.0).await
    }
}

pub(in crate::data_folder) async fn configure(
    folder: &DataFolder,
    directory: &Path,
    key: &str,
) -> Result<PathBuf, Failure> {
    if !folder.is_in_use() {
        return Err("Start the Server first.".into());
    }
    schedule::configure(folder, directory, key).await
}

pub(in crate::data_folder) async fn manual(folder: &DataFolder) -> Result<PathBuf, Failure> {
    if !folder.is_in_use() {
        return Err("Start the Server first.".into());
    }
    let alone = folder.work_alone()?;
    let result = schedule::make(folder, Kind::Manual, &alone).await;
    schedule::note_result(folder, &result);
    result?.ok_or_else(|| "No backup made.".into())
}

pub fn move_pending(path: &Path) -> bool {
    path.join("move.ready").is_file() && !path.join("moved").exists()
}

pub fn is_retired(path: &Path) -> bool {
    ["move.ready", "moved"]
        .iter()
        .any(|name| path.join(name).try_exists().unwrap_or(true))
}

pub async fn finish_move(path: PathBuf, bin: PathBuf) -> Result<PathBuf, Failure> {
    move_stopped(&DataFolder::desktop(path, bin)).await
}

/// Neither an HTTP server nor the Desktop router exists here. No last-minute client write or
/// maintenance job can race the dump. A crash after retirement can only re-export the same snapshot.
pub(in crate::data_folder) async fn move_stopped(folder: &DataFolder) -> Result<PathBuf, Failure> {
    let _taken = folder.take()?;
    let alone = folder.work_alone()?;
    if folder.path().join("moved").try_exists()? {
        return Err("This Server has already moved.".into());
    }
    if schedule::external_secrets(folder) || !super::has_files(folder) {
        return Err(
            "A move needs the Server's own secrets and storage. Save external services separately."
                .into(),
        );
    }
    if !folder.postgres().is_dir() || folder.read_secrets()?.is_none() {
        return Err("No Server to move.".into());
    }
    folder.make_ready()?;
    let pending = folder.path().join("move.ready");
    let postgres = if pending.try_exists()? {
        None
    } else {
        Some(OwnPostgres::start(folder).await?)
    };
    let result = schedule::make(folder, Kind::Move, &alone).await;
    if let Some(pg) = postgres {
        pg.stop().await;
    }
    let file = result?.ok_or("Missing final backup.")?;
    write_whole(
        &folder.path().join("moved"),
        &folder.unfinished(),
        b"retired",
    )?;
    fs::remove_file(pending)?;
    sync_folder(folder.path())?;
    Ok(file)
}

pub fn desktop_restore(
    path: PathBuf,
    bin: PathBuf,
    file: &Path,
    key: &str,
    moving: bool,
) -> Result<(), Failure> {
    let folder = DataFolder::desktop(path, bin);
    let _taken = folder.take()?;
    {
        let _alone = folder.work_alone()?;
        folder.make_ready()?;
    }
    prepare_file(&folder, file, key, moving, true)?;
    Ok(())
}

pub(in crate::data_folder) fn prepare_file(
    folder: &DataFolder,
    file: &Path,
    key: &str,
    moving: bool,
    running: bool,
) -> Result<About, Failure> {
    if !fs::symlink_metadata(file)?.is_file() || file.extension().is_none_or(|x| x != "bittery") {
        return Err("Choose a finished .bittery backup.".into());
    }
    let purpose = if moving {
        if folder.restore().try_exists()?
            || folder.secrets().try_exists()?
            || folder.postgres().try_exists()?
            || folder.path().join(KEY).try_exists()?
            || is_retired(folder.path())
        {
            return Err("Move only into a new, empty Server folder.".into());
        }
        Purpose::Move
    } else {
        Purpose::Recovery
    };
    // The atomic drive rename in stage chooses one recipient even on filesystems
    // without advisory locks. No open file handle blocks the rename on Windows.
    stage(folder, file, running, purpose, Some(key))
}

/// Update folders are private rollback points. Never run unprotected SQL from a portable file.
pub(in crate::data_folder) fn prepare_update(
    folder: &DataFolder,
    path: &Path,
    running: bool,
) -> Result<About, Failure> {
    if !fs::symlink_metadata(path)?.is_dir()
        || path.canonicalize()?.parent() != Some(&folder.backups().canonicalize()?)
        || !path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with(AUTOMATIC_PREFIX))
        || is_retired(folder.path())
    {
        return Err("Only a local pre-update folder can be restored without a backup key.".into());
    }
    stage(folder, path, running, Purpose::Update, None)
}

pub(super) fn check_mode(folder: &DataFolder, about: &About) -> Result<(), Failure> {
    if about.purpose != Purpose::Update && schedule::external_secrets(folder) {
        return Err("Remove JWT_SECRET and BITTERY_DOOR_KEY overrides before restoring. Bittery must control both secrets.".into());
    }
    if about.purpose == Purpose::Move && !about.contents.contains_key(SECRETS) {
        return Err("The move file has no Server secrets.".into());
    }
    Ok(())
}

pub(super) fn install_identity(
    folder: &DataFolder,
    parts: &Path,
    about: &About,
) -> Result<(), Failure> {
    match about.purpose {
        Purpose::Recovery => {
            // Generated here under the folder lock, never taken from the compromised source.
            folder.replace_secrets()?;
            let key = rcgen::KeyPair::generate()?;
            write_whole(
                &folder.path().join(KEY),
                &folder.unfinished(),
                key.serialized_der(),
            )?;
            for name in ["move.ready", "moved"] {
                let path = folder.path().join(name);
                if path.try_exists()? {
                    fs::remove_file(path)?;
                }
            }
        }
        Purpose::Move | Purpose::Update => {
            for name in [SECRETS, KEY] {
                if let Some(expected) = about.contents.get(name) {
                    let bytes = fs::read(parts.join(name))?;
                    use sha2::{Digest, Sha256};
                    if hex::encode(Sha256::digest(&bytes)) != *expected {
                        return Err("Damaged staged identity.".into());
                    }
                    write_whole(&folder.path().join(name), &folder.unfinished(), &bytes)?;
                }
            }
        }
    }
    if about.purpose != Purpose::Update {
        schedule::reset(folder)?;
    }
    Ok(())
}
