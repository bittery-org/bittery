//! Who is at the other end. The system says which process it is, and both programs of Bittery accept only
//! each other.
//!
//! So nothing but the native host of this app talks to the app, and it talks to nothing but the app. It says
//! nothing about who has started that native host: every program with the rights of the person can do that.

// The app and its native host each use one half of this.
#![allow(dead_code, unused_imports)]

use std::{
    io,
    path::{Path, PathBuf},
};

/// Fails unless the process runs one of these files.
pub fn check(process: u32, expected: &[PathBuf]) -> io::Result<()> {
    let program = std::fs::canonicalize(program_of(process)?)?;
    let is_expected = |file: &PathBuf| std::fs::canonicalize(file).is_ok_and(|it| it == program);
    match expected.iter().any(is_expected) {
        true => Ok(()),
        false => Err(io::Error::from(io::ErrorKind::PermissionDenied)),
    }
}

/// Where the app can lie, seen from its native host: beside it, in the bundle of a Mac, or in the folders
/// of a Linux package.
pub fn apps_of(native_host: &Path) -> Vec<PathBuf> {
    let folder = native_host.parent().unwrap_or(native_host);
    let folders = [
        folder.to_owned(),
        folder.join("../MacOS"),
        folder.join("../../bin"),
    ];
    // Cargo and the bundle write the name in different ways.
    let names = ["bittery", "Bittery"];
    let file = |folder: &PathBuf, name: &str| {
        folder.join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
    };
    let of_folder = |folder: &PathBuf| names.map(|name| file(folder, name));
    folders.iter().flat_map(of_folder).collect()
}

/// The program that has started this one.
#[cfg(unix)]
pub fn parent() -> Option<PathBuf> {
    let parent = std::os::unix::process::parent_id();
    program_of(parent).ok()
}

/// A shell stands in between there, so it says nothing.
#[cfg(windows)]
pub fn parent() -> Option<PathBuf> {
    None
}

#[cfg(target_os = "linux")]
fn program_of(process: u32) -> io::Result<PathBuf> {
    // The link of a file that was replaced meanwhile leads nowhere, so that is refused too.
    std::fs::read_link(format!("/proc/{process}/exe"))
}

#[cfg(target_os = "macos")]
fn program_of(process: u32) -> io::Result<PathBuf> {
    use std::os::unix::ffi::OsStringExt;

    let process = i32::try_from(process).map_err(|_| io::ErrorKind::InvalidInput)?;
    let mut path = vec![0_u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: the system writes at most the length that it gets into the buffer.
    let length =
        unsafe { libc::proc_pidpath(process, path.as_mut_ptr().cast(), path.len() as u32) };
    if length <= 0 {
        return Err(io::Error::last_os_error());
    }
    path.truncate(length as usize);
    Ok(std::ffi::OsString::from_vec(path).into())
}

#[cfg(windows)]
fn program_of(process: u32) -> io::Result<PathBuf> {
    use std::os::windows::{ffi::OsStringExt, io::FromRawHandle, io::OwnedHandle};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };

    // SAFETY: a plain call. It answers null when it fails.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process) };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the handle was opened just now, and nobody else closes it.
    let _close = unsafe { OwnedHandle::from_raw_handle(handle) };
    // Windows knows no longer path.
    let mut path = vec![0_u16; 32_768];
    let mut length = path.len() as u32;
    // SAFETY: the handle is open, and the system writes at most `length` into the buffer.
    let worked = unsafe {
        QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, path.as_mut_ptr(), &mut length)
    };
    if worked == 0 {
        return Err(io::Error::last_os_error());
    }
    path.truncate(length as usize);
    Ok(std::ffi::OsString::from_wide(&path).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_expected_program_is_accepted() {
        let own = std::env::current_exe().unwrap();
        let process = std::process::id();
        check(process, &[own.with_file_name("nothing"), own.clone()]).unwrap();
        check(process, &[own.with_file_name("nothing")]).unwrap_err();
        check(process, &[own.parent().unwrap().to_owned()]).unwrap_err();
        check(process, &[]).unwrap_err();
        // Nobody has this number.
        check(0, &[own]).unwrap_err();
    }

    #[test]
    fn the_host_finds_the_app_in_every_package() {
        let is_app_of = |host: &str, app: &str| {
            let app = format!("{app}{}", std::env::consts::EXE_SUFFIX);
            apps_of(Path::new(host)).contains(&PathBuf::from(app))
        };
        assert!(is_app_of(
            "/target/debug/bittery-native-host",
            "/target/debug/Bittery"
        ));
        assert!(is_app_of(
            "/A/bittery.app/Contents/Resources/bittery-native-host",
            "/A/bittery.app/Contents/Resources/../MacOS/bittery"
        ));
        assert!(is_app_of(
            "/usr/lib/bittery/bittery-native-host",
            "/usr/lib/bittery/../../bin/bittery"
        ));
        assert!(!is_app_of(
            "/usr/lib/bittery/bittery-native-host",
            "/usr/bin/other"
        ));
    }
}
