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
    pub fn check_move_key(&self, key: &str) -> Result<(), Failure> {
        schedule::check_move_key(&self.0, key)
    }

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
    let alone = folder.work_alone_async().await?;
    let result = schedule::make(folder, Kind::Manual, &alone, None).await;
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

pub async fn finish_move(
    path: PathBuf,
    bin: PathBuf,
    key: &str,
    replacement: Option<&Path>,
) -> Result<PathBuf, Failure> {
    move_stopped(&DataFolder::desktop(path, bin), key, replacement).await
}

/// Neither an HTTP server nor the Desktop router exists here. No last-minute client write or
/// maintenance job can race the dump. A crash after retirement can only re-export the same snapshot.
pub(in crate::data_folder) async fn move_stopped(
    folder: &DataFolder,
    key: &str,
    replacement: Option<&Path>,
) -> Result<PathBuf, Failure> {
    let _taken = folder.take()?;
    let alone = folder.work_alone_async().await?;
    if folder.path().join("moved").try_exists()? {
        return Err("Export already succeeded. The move file cannot be reissued. If lost before import, keep this Server off and restore an ordinary backup without --move.".into());
    }
    if schedule::external_secrets(folder)
        || !super::has_files(folder)
        || !schedule::fully_local(folder)?
    {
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
    if let Some(directory) = replacement {
        if !pending.try_exists()? {
            return Err("Only an unfinished export can be redirected.".into());
        }
        let (folder, directory) = (folder.clone(), directory.to_owned());
        let key = zeroize::Zeroizing::new(key.to_owned());
        schedule::on_drive(&alone, move || {
            schedule::redirect(&folder, &directory, &key)
        })
        .await?;
    }
    let postgres = if pending.try_exists()? {
        None
    } else {
        Some(OwnPostgres::start(folder).await?)
    };
    let result = schedule::make(folder, Kind::Move, &alone, Some(key)).await;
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

pub async fn desktop_restore(
    path: PathBuf,
    bin: PathBuf,
    file: PathBuf,
    key: zeroize::Zeroizing<String>,
    moving: bool,
) -> Result<(), Failure> {
    let folder = DataFolder::desktop(path, bin);
    let taken = folder.take()?;
    {
        let _alone = folder.work_alone_async().await?;
        folder.make_ready()?;
        // Choosing On this computer starts PostgreSQL even if the person then goes
        // Back. Inspect the database under both locks. Never infer emptiness from
        // the absence of a signed-in Account in the Desktop profile.
        if moving {
            require_empty_destination(&folder)?;
            if folder.postgres().try_exists()? {
                let pg = OwnPostgres::start(&folder).await?;
                let empty = no_accounts(&folder).await;
                pg.stop().await;
                if !empty? {
                    return Err("The destination already holds Accounts.".into());
                }
            } else if folder.secrets().try_exists()? {
                return Err("The destination already holds Server secrets.".into());
            }
        }
    }
    tokio::task::spawn_blocking(move || {
        let _taken = taken;
        prepare_file(&folder, &file, &key, moving, true)?;
        Ok(())
    })
    .await?
}

async fn no_accounts(folder: &DataFolder) -> Result<bool, Failure> {
    use sqlx::{Connection, PgConnection};
    let mut db = PgConnection::connect(&crate::data_folder::postgres::url(folder)).await?;
    let empty = sqlx::query_scalar(r#"SELECT NOT EXISTS (SELECT 1 FROM public."user")"#)
        .fetch_one(&mut db)
        .await?;
    db.close().await?;
    Ok(empty)
}

fn require_empty_destination(folder: &DataFolder) -> Result<(), Failure> {
    if is_retired(folder.path())
        || folder.restore().try_exists()?
        || folder.path().join(KEY).try_exists()?
        || folder.files().read_dir()?.next().is_some()
        || folder.backups().read_dir()?.next().is_some()
        || folder.path().join("backup.json").try_exists()?
        || (!folder.is_desktop()
            && (folder.secrets().try_exists()? || folder.postgres().try_exists()?))
    {
        return Err("Move only into a new, empty Server folder.".into());
    }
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
        require_empty_destination(folder)?;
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
            for name in ["move.ready", "move.digest", "moved"] {
                let path = folder.path().join(name);
                if path.try_exists()? {
                    fs::remove_file(path)?;
                }
            }
        }
        Purpose::Update => {} // A rollback must never reinstall compromised secrets.
        Purpose::Move => {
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
