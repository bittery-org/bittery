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
    #[cfg(test)]
    pub fail_sync: bool,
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
            #[cfg(test)]
            fail_sync: false,
        };
        if setup {
            sync_portable(&drive.create(Path::new(marker))?)?;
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
        sync_portable(&self.create(&self.partial())?)?;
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

    fn create(&self, name: &Path) -> io::Result<File> {
        let mut options = OpenOptions::new();
        #[cfg(unix)]
        cap_std::fs::OpenOptionsExt::mode(&mut options, 0o600);
        self.dir
            .open_with(name, options.write(true).create_new(true))
            .map(cap_std::fs::File::into_std)
    }

    fn sync(&self) -> io::Result<()> {
        #[cfg(test)]
        if self.fail_sync {
            return Err(io::Error::other("Drive sync failed"));
        }
        #[cfg(unix)]
        sync_portable(&self.dir.try_clone()?.into_std_file())?;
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
        let copy = || -> Result<PathBuf, Failure> {
            io::copy(&mut File::open(ready)?, &mut file)?;
            sync_portable(&file)?;
            drop(file);
            if self.checksum(&partial)? != expected {
                return Err("Incomplete transfer.".into());
            }
            self.check()?;
            self.dir.rename(&partial, &self.dir, name)?;
            self.finish_publication(name, expected)
        };
        copy().inspect_err(|_| {
            let _ = self.dir.remove_file(&partial);
        })
    }

    pub fn finish_publication(&self, name: &Path, expected: &str) -> Result<PathBuf, Failure> {
        self.sync()?;
        if self.checksum(name)? != expected {
            return Err("The backup changed during publication.".into());
        }
        self.check()?;
        Ok(self.folder.join(name))
    }

    // The destination may have consumed the drive copy before the source recorded completion.
    pub fn previous_handoff(&self, target: &Path) -> io::Result<Option<PathBuf>> {
        if let Some(used) = receipt(&self.dir, target)? {
            return Ok(Some(used));
        }
        match self.dir.symlink_metadata(target) {
            Ok(_) => Ok(Some(target.to_owned())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }
}

// A receipt takes precedence even if a sync service recreated the original name.
fn receipt(dir: &Dir, target: &Path) -> io::Result<Option<PathBuf>> {
    for entry in dir.entries()? {
        let name = PathBuf::from(entry?.file_name());
        if name.extension().is_some_and(|ext| ext == "used")
            && name.with_extension("").file_stem() == target.file_stem()
        {
            return Ok(Some(name));
        }
    }
    Ok(None)
}

/// Both a new import and a restart before the rename must respect an existing claim.
pub(super) fn claim(from: &Path, used: &Path) -> Result<(), Failure> {
    let parent = from
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let dir = Dir::open_ambient_dir(parent, cap_std::ambient_authority())?;
    if receipt(&dir, from)?.is_some() {
        return Err("Another computer already claimed this move. Finish it there.".into());
    }
    // Reject media that cannot persist a rename before consuming the only handoff.
    sync_directory(parent)?;
    dir.rename(
        from.file_name().ok_or("Missing move file")?,
        &dir,
        used.file_name().ok_or("Missing receipt")?,
    )?;
    Ok(())
}

pub(super) fn sync_directory(folder: &Path) -> io::Result<()> {
    if cfg!(unix) {
        sync_portable(&File::open(folder)?)?;
    }
    Ok(())
}

fn sync_portable(file: &File) -> io::Result<()> {
    let result = file.sync_all();
    #[cfg(target_os = "macos")]
    let result = result.or_else(|error| retry_unsupported_sync(file, error));
    result
}

// Rust's sync_all and sync_data both use F_FULLFSYNC on macOS. Some removable
// media only support fsync. Never downgrade a real write error or skip a flush.
#[cfg(target_os = "macos")]
fn retry_unsupported_sync(file: &File, error: io::Error) -> io::Result<()> {
    use std::os::fd::AsRawFd;
    if !matches!(
        error.raw_os_error(),
        Some(libc::EINVAL | libc::ENOTSUP | libc::EOPNOTSUPP)
    ) {
        return Err(error);
    }
    // SAFETY: the borrowed File owns this descriptor for the whole call.
    if unsafe { libc::fsync(file.as_raw_fd()) } == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(all(test, target_os = "macos"))]
#[test]
fn portable_media_can_fall_back_only_for_unsupported_full_sync() {
    let root = crate::data_folder::tests::TestFolder::ready();
    let file = File::create(root.path().join("backup")).unwrap();
    for code in [libc::EIO, libc::ENOSPC, libc::ENOENT, libc::EACCES] {
        let failure =
            retry_unsupported_sync(&file, io::Error::from_raw_os_error(code)).unwrap_err();
        assert_eq!(failure.raw_os_error(), Some(code));
    }
    for code in [libc::EINVAL, libc::ENOTSUP, libc::EOPNOTSUPP] {
        retry_unsupported_sync(&file, io::Error::from_raw_os_error(code)).unwrap();
    }
}
