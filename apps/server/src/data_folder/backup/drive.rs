//! All reads, publication and pruning are relative to one open directory. Losing the mount
//! cannot redirect a write to an empty mount point or somebody else's drive.
use super::{schedule::checksum_reader, Failure};
use cap_std::fs::{Dir, OpenOptions};
use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

pub(super) struct Drive {
    dir: Dir,
    folder: PathBuf,
    marker: String,
}

impl Drive {
    pub fn open(folder: &Path, marker: &str, setup: bool) -> Result<Self, Failure> {
        if Path::new(marker).file_name() != Some(marker.as_ref()) {
            return Err("Invalid backup folder marker.".into());
        }
        // On Linux open_ambient_dir uses O_PATH, which cannot fsync the directory.
        #[cfg(unix)]
        let dir = Dir::from_std_file(File::open(folder)?);
        #[cfg(not(unix))]
        let dir = Dir::open_ambient_dir(folder, cap_std::ambient_authority())?;
        let drive = Self {
            dir,
            folder: folder.into(),
            marker: marker.into(),
        };
        if setup {
            drive.create(Path::new(marker))?.sync_all()?;
            drive.sync()?;
        }
        drive.check()?;
        // A crash leaves at most the single private temporary name for this plan.
        // Never sweep unrelated .part files on a shared drive.
        match drive.dir.remove_file(drive.partial()) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        Ok(drive)
    }

    fn partial(&self) -> PathBuf {
        PathBuf::from(format!("{}.part", self.marker))
    }

    pub fn preflight(&self, bytes: u64) -> Result<(), Failure> {
        self.check()?;
        self.create(&self.partial())?.sync_all()?;
        self.dir.remove_file(self.partial())?;
        if fs4::available_space(&self.folder)? < bytes {
            return Err("There is not enough space for the final backup.".into());
        }
        self.check()
    }

    pub fn check(&self) -> Result<(), Failure> {
        if !self
            .dir
            .symlink_metadata(&self.marker)
            .is_ok_and(|m| m.is_file())
            || !fs::symlink_metadata(self.folder.join(&self.marker)).is_ok_and(|m| m.is_file())
        {
            return Err("The backup folder is unavailable. Reconnect the drive.".into());
        }
        Ok(())
    }

    fn create(&self, name: &Path) -> io::Result<cap_std::fs::File> {
        let mut options = OpenOptions::new();
        #[cfg(unix)]
        cap_std::fs::OpenOptionsExt::mode(&mut options, 0o600);
        self.dir
            .open_with(name, options.write(true).create_new(true))
    }

    fn sync(&self) -> io::Result<()> {
        #[cfg(unix)]
        self.dir.try_clone()?.into_std_file().sync_all()?;
        Ok(())
    }

    pub fn checksum(&self, name: &Path) -> io::Result<String> {
        if !self.dir.symlink_metadata(name)?.is_file() {
            return Err(io::Error::other("Expected a regular backup file."));
        }
        checksum_reader(self.dir.open(name)?)
    }

    pub fn remove(&self, name: &str) -> io::Result<()> {
        self.dir.remove_file(name)
    }

    pub fn publish(&self, ready: &Path, name: &Path, expected: &str) -> Result<PathBuf, Failure> {
        self.check()?;
        let partial = self.partial();
        let mut file = self.create(&partial)?;
        let copy = || -> Result<(), Failure> {
            io::copy(&mut File::open(ready)?, &mut file)?;
            file.sync_all()?;
            drop(file);
            if self.checksum(&partial)? != expected {
                return Err("Incomplete transfer.".into());
            }
            self.check()?;
            self.dir.rename(&partial, &self.dir, name)?;
            self.sync()?;
            if self.checksum(name)? != expected {
                return Err("The backup changed during publication.".into());
            }
            self.check()
        };
        copy().inspect_err(|_| {
            let _ = self.dir.remove_file(&partial);
        })?;
        Ok(self.folder.join(name))
    }

    // The destination may have consumed the drive copy before the source recorded completion.
    pub fn previous_handoff(&self, target: &Path) -> io::Result<Option<PathBuf>> {
        // A receipt takes precedence even if a sync service recreated the original name.
        for entry in self.dir.entries()? {
            let name = PathBuf::from(entry?.file_name());
            if name.extension().is_some_and(|ext| ext == "used")
                && name.with_extension("").file_stem() == target.file_stem()
            {
                return Ok(Some(name));
            }
        }
        match self.dir.symlink_metadata(target) {
            Ok(_) => Ok(Some(target.to_owned())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }
}
