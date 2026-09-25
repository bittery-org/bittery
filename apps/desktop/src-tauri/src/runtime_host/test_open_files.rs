//! Test-only view of this process's open file descriptors, by path.
//!
//! Linux reads the `/proc/self/fd` links; a link to an unlinked file keeps its former path with a
//! ` (deleted)` suffix. macOS lists `/dev/fd` and asks the kernel for each descriptor's path with
//! `fcntl(F_GETPATH)`; an unlinked file keeps reporting its former path, without a suffix, while the
//! descriptor holds its vnode. Both report canonical paths, so compare them with
//! [`comparable_path`]. Other systems have no supported inspection and report an error.

use std::path::{Path, PathBuf};

#[cfg(target_os = "linux")]
pub(super) fn open_file_paths() -> Result<Vec<PathBuf>, String> {
    Ok(std::fs::read_dir("/proc/self/fd")
        .map_err(|_| "Cannot inspect this process's file descriptors")?
        .filter_map(|entry| std::fs::read_link(entry.ok()?.path()).ok())
        .collect())
}

#[cfg(target_os = "macos")]
pub(super) fn open_file_paths() -> Result<Vec<PathBuf>, String> {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    // Collect first so the directory handle used for listing is closed before inspection.
    let descriptors: Vec<libc::c_int> = std::fs::read_dir("/dev/fd")
        .map_err(|_| "Cannot inspect this process's file descriptors")?
        .filter_map(|entry| entry.ok()?.file_name().to_str()?.parse().ok())
        .collect();
    Ok(descriptors
        .into_iter()
        .filter_map(|descriptor| {
            let mut buffer = [0u8; libc::PATH_MAX as usize];
            // SAFETY: F_GETPATH writes at most MAXPATHLEN (== PATH_MAX) bytes, NUL included, into
            // the buffer. A descriptor closed since listing, or one without a path (a socket or
            // pipe), fails with -1 and is skipped.
            let status = unsafe { libc::fcntl(descriptor, libc::F_GETPATH, buffer.as_mut_ptr()) };
            if status == -1 {
                return None;
            }
            let length = buffer.iter().position(|byte| *byte == 0)?;
            Some(PathBuf::from(OsStr::from_bytes(&buffer[..length])))
        })
        .collect())
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(super) fn open_file_paths() -> Result<Vec<PathBuf>, String> {
    Err("Open file descriptor inspection is implemented only for Linux and macOS".into())
}

/// `path` in the form [`open_file_paths`] reports it.
///
/// Linux compares the path unchanged. macOS canonicalizes the nearest existing ancestor (the temp
/// directory is `/var/...`, reported as `/private/var/...`) and re-appends the rest, so a path whose
/// file is already unlinked still compares. It panics rather than return a path that could never
/// match, which would make a "handle closed" assertion pass vacuously.
pub(super) fn comparable_path(path: &Path) -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        let mut ancestor = path;
        let mut rest = Vec::new();
        loop {
            match std::fs::canonicalize(ancestor) {
                Ok(canonical) => {
                    return rest
                        .iter()
                        .rev()
                        .fold(canonical, |joined, name| joined.join(name));
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    let (Some(parent), Some(name)) = (ancestor.parent(), ancestor.file_name())
                    else {
                        panic!(
                            "No existing ancestor to canonicalize for {}",
                            path.display()
                        );
                    };
                    rest.push(name);
                    ancestor = parent;
                }
                Err(error) => panic!("Cannot canonicalize {}: {error}", ancestor.display()),
            }
        }
    }
    #[cfg(not(target_os = "macos"))]
    path.to_path_buf()
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
mod tests {
    use super::*;

    fn reports(path: &Path) -> bool {
        let path = comparable_path(path);
        let deleted = format!("{} (deleted)", path.display());
        open_file_paths()
            .unwrap()
            .iter()
            .any(|open| *open == path || open.to_string_lossy() == deleted)
    }

    #[test]
    fn reports_open_and_unlinked_files_until_their_descriptor_closes() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("held.bin");
        let file = std::fs::File::create(&path).unwrap();
        assert!(reports(&path), "An open file was not reported");
        std::fs::remove_file(&path).unwrap();
        assert!(reports(&path), "An open unlinked file was not reported");
        drop(file);
        assert!(!reports(&path), "A closed file was still reported");
    }

    #[test]
    fn comparable_path_resolves_the_nearest_existing_ancestor() {
        let directory = tempfile::tempdir().unwrap();
        let missing = directory.path().join("absent").join("file.bin");
        let expected = if cfg!(target_os = "macos") {
            std::fs::canonicalize(directory.path())
                .unwrap()
                .join("absent")
                .join("file.bin")
        } else {
            // Linux reports and compares paths unchanged.
            missing.clone()
        };
        assert_eq!(comparable_path(&missing), expected);
    }
}
