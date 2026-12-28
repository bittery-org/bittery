//! One folder with everything that a Server keeps if it has nothing beside it (ADR 0020).
//!
//! `BITTERY_DATA_DIR` names it. The environment wins, so a Server with a database or secrets of its own takes from here
//! only what is left.
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

use crate::domains::door::DoorKey;

pub(crate) mod backup;
pub(crate) mod commands;
pub(crate) mod https;
pub(crate) mod postgres;

type Failure = Box<dyn std::error::Error + Send + Sync>;

/// Where each thing is in the folder.
#[derive(Clone)]
pub(crate) struct DataFolder {
    path: PathBuf,
    /// Only the container looks for PostgreSQL in PATH.
    bin: Option<PathBuf>,
    #[cfg(windows)]
    database: std::sync::OnceLock<postgres::WindowsDatabase>,
}

impl DataFolder {
    pub(crate) fn at(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            bin: None,
            #[cfg(windows)]
            database: std::sync::OnceLock::new(),
        }
    }

    pub(crate) fn desktop(path: PathBuf, bin: PathBuf) -> Self {
        Self {
            bin: Some(bin),
            ..Self::at(path)
        }
    }

    pub(crate) fn is_desktop(&self) -> bool {
        self.bin.is_some()
    }

    /// The folder that the environment names, if anything is left for it.
    pub(crate) fn from_env() -> Option<Self> {
        let is_all_elsewhere = [
            "DATABASE_URL",
            "BITTERY_STORAGE_ENDPOINT",
            "JWT_SECRET",
            "BITTERY_DOOR_KEY",
        ]
        .into_iter()
        .all(is_set);
        std::env::var_os("BITTERY_DATA_DIR")
            .filter(|path| !path.is_empty() && (!is_all_elsewhere || is_set("BITTERY_HTTPS_URL")))
            .map(Self::at)
    }
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
    pub(crate) fn postgres(&self) -> PathBuf {
        self.path.join("postgres")
    }
    pub(crate) fn files(&self) -> PathBuf {
        self.path.join("files")
    }
    pub(crate) fn backups(&self) -> PathBuf {
        self.path.join("backups")
    }
    pub(crate) fn secrets(&self) -> PathBuf {
        self.path.join("secrets.env")
    }
    /// What is not complete yet. The next start throws it away.
    pub(crate) fn unfinished(&self) -> PathBuf {
        self.path.join("unfinished")
    }
    fn lock(&self) -> PathBuf {
        self.path.join("lock")
    }
    pub(crate) fn work_lock(&self) -> PathBuf {
        self.path.join("work.lock")
    }

    /// Waits until nobody else makes a backup, lays one ready or changes the database for a new release. Nothing is
    /// deleted from the files either, until this is closed.
    pub(crate) fn work_alone(&self) -> io::Result<File> {
        let lock = File::create(self.work_lock())?;
        lock.lock()?;
        Ok(lock)
    }

    // The owner may need the same executor to finish its dump and release the lock.
    pub(crate) async fn work_alone_async(&self) -> io::Result<File> {
        let folder = self.clone();
        tokio::task::spawn_blocking(move || folder.work_alone()).await?
    }

    /// Takes the folder for this process alone, until the file is closed. Two databases in one folder destroy it.
    pub(crate) fn take(&self) -> Result<File, Failure> {
        private_folder(&self.path).map_err(|error| self.not_usable(&error))?;
        if self.is_desktop() {
            check_private(&self.path)?;
        }
        let lock = File::create(self.lock()).map_err(|error| self.not_usable(&error))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(fs::TryLockError::WouldBlock) => {
                return Err(format!(
                    "Another Bittery already uses {}. Two in one folder would destroy the database, so this one stops.",
                    self.path.display()
                )
                .into())
            }
            Err(fs::TryLockError::Error(error)) => {
                return Err(format!(
                    "{} cannot be locked ({error}). A database is not safe on a network share. Choose a folder on a disk of this computer.",
                    self.path.display()
                )
                .into())
            }
        }
        Ok(lock)
    }

    /// For whoever has taken the folder and works alone, because it throws away what others have not finished.
    pub(crate) fn make_ready(&self) -> io::Result<()> {
        if self.unfinished().exists() {
            fs::remove_dir_all(self.unfinished())?;
        }
        for folder in [self.unfinished(), self.files(), self.backups()] {
            private_folder(&folder)?;
        }
        Ok(())
    }

    /// Whether a Server works with this folder right now.
    pub(crate) fn is_in_use(&self) -> bool {
        File::open(self.lock())
            .is_ok_and(|lock| matches!(lock.try_lock(), Err(fs::TryLockError::WouldBlock)))
    }

    fn not_usable(&self, error: &io::Error) -> Failure {
        let path = self.path.display();
        if error.kind() != io::ErrorKind::PermissionDenied {
            return format!("{path} cannot be used: {error}").into();
        }
        let user = own_user().map_or_else(String::new, |user| {
            format!(" Give the folder to it, for example with: sudo chown -R {user} YOUR-FOLDER.")
        });
        format!("Bittery may not write into {path}.{user} Or use a volume of Docker, which needs no rights.").into()
    }

    /// `JWT_SECRET` and `BITTERY_DOOR_KEY`, made at the first start, and whether that was now.
    pub(crate) fn take_secrets(&self) -> Result<(Secrets, bool), Failure> {
        if let Some(secrets) = self.read_secrets()? {
            return Ok((secrets, false));
        }
        Ok((self.replace_secrets()?, true))
    }

    fn replace_secrets(&self) -> Result<Secrets, Failure> {
        let secrets = Secrets {
            jwt_secret: hex::encode(rand::random::<[u8; 32]>()),
            door_key: DoorKey::new_secret(),
        };
        let text = format!(
            "# Made by Bittery at its first start. It belongs to the database beside it.\nJWT_SECRET={}\nBITTERY_DOOR_KEY={}\n",
            secrets.jwt_secret, secrets.door_key
        );
        write_whole(&self.secrets(), &self.unfinished(), text.as_bytes())?;
        Ok(secrets)
    }

    /// `None` before the first start. A file that lacks something is an error, because a new secret would lock
    /// everybody out.
    pub(crate) fn read_secrets(&self) -> Result<Option<Secrets>, Failure> {
        let path = self.secrets();
        if !path.exists() {
            return Ok(None);
        }
        read_secrets(&path).map(Some)
    }
}

fn read_secrets(path: &Path) -> Result<Secrets, Failure> {
    let mut found = std::collections::HashMap::new();
    for line in dotenvy::from_path_iter(path)? {
        let (name, value) = line?;
        found.insert(name, value);
    }
    let mut one = |name: &str| {
        found
            .remove(name)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| format!("{name} is missing in {}", path.display()))
    };
    let secrets = Secrets {
        jwt_secret: one("JWT_SECRET")?,
        door_key: one("BITTERY_DOOR_KEY")?,
    };
    if DoorKey::parse(&secrets.door_key).is_none() {
        return Err(format!("BITTERY_DOOR_KEY in {} is damaged", path.display()).into());
    }
    Ok(secrets)
}

/// Whether the environment says something for this. Docker Compose passes what nobody has set as an empty text.
pub(crate) fn is_set(name: &str) -> bool {
    std::env::var(name).is_ok_and(|value| !value.trim().is_empty())
}

/// They are in no log, so they have no `Debug`.
pub(crate) struct Secrets {
    pub(crate) jwt_secret: String,
    pub(crate) door_key: String,
}

/// The number of the user that this process runs as.
fn own_user() -> Option<u32> {
    #[cfg(unix)]
    {
        // SAFETY: geteuid has no preconditions and always succeeds.
        Some(unsafe { libc::geteuid() })
    }
    #[cfg(not(unix))]
    None
}

/// Creating with mode 0700 says nothing about a directory that was there already.
fn check_private(path: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    let mut is_private = metadata.is_dir();
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        is_private &= Some(metadata.uid()) == own_user() && metadata.mode() & 0o077 == 0;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // The folder inherits the rights of LocalAppData. Never follow a junction out of it.
        const REPARSE_POINT: u32 = 0x400;
        is_private &= metadata.file_attributes() & REPARSE_POINT == 0;
    }
    if !is_private {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("{} is not a private folder of this user", path.display()),
        ));
    }
    Ok(())
}

/// Only its owner may look into it.
fn private_folder(path: &Path) -> io::Result<()> {
    let mut folder = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut folder, 0o700);
    folder.recursive(true).create(path)
}

/// Afterwards the whole file is there, also when the power fails now, and only its owner can read it.
pub(crate) fn write_whole(to: &Path, unfinished: &Path, bytes: &[u8]) -> io::Result<()> {
    let part = unfinished.join(format!("{:032x}", rand::random::<u128>()));
    let write = || {
        let mut file = private_file(&part)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&part, to)
    };
    write().inspect_err(|_| {
        // The disk may be full, and then every bit helps.
        let _ = fs::remove_file(&part);
    })?;
    sync_folder(to.parent().expect("a file is in a folder"))
}

fn private_file(path: &Path) -> io::Result<File> {
    let mut options = File::options();
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.write(true).create_new(true).open(path)
}

/// The names in a folder reach the disk apart from the files. Windows has no such step.
pub(crate) fn sync_folder(folder: &Path) -> io::Result<()> {
    if cfg!(unix) {
        File::open(folder)?.sync_all()?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "folder_tests.rs"]
pub(crate) mod tests;
