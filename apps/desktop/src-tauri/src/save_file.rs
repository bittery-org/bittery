//! Saves a file that a page has made or decrypted, where the person wants it.

use std::{io::Write, path::Path};
use tauri::{
    ipc::{InvokeBody, Request},
    WebviewWindow,
};
use tauri_plugin_dialog::DialogExt;

/// The name of the file, percent-encoded because a header holds only Western letters.
const NAME: &str = "file-name";

/// There for a file that Bittery itself has made. Everything else comes from an Attachment.
const IS_OWN: &str = "is-own";

/// Answers `false` when the person changed their mind. The bytes are the body of the request.
#[tauri::command]
pub(crate) async fn save_file(window: WebviewWindow, request: Request<'_>) -> Result<bool, String> {
    let InvokeBody::Raw(content) = request.body() else {
        return Err("A file comes as bytes".into());
    };
    let name = request
        .headers()
        .get(NAME)
        .and_then(|name| name.to_str().ok());
    let name = plain_name(name.unwrap_or_default());
    let (chosen, choice) = tokio::sync::oneshot::channel();
    let dialog = window.dialog().file().set_parent(&window);
    dialog.set_file_name(name).save_file(move |path| {
        let _ = chosen.send(path);
    });
    let Ok(Some(path)) = choice.await else {
        return Ok(false);
    };
    let path = path.into_path().map_err(|_| not_saved())?;
    let is_own = request.headers().contains_key(IS_OWN);
    write(&path, content, is_own).map_err(|_| not_saved())?;
    Ok(true)
}

fn not_saved() -> String {
    "The file could not be saved".into()
}

/// Only a suggestion for the dialog, so it never leads into another folder.
fn plain_name(encoded: &str) -> String {
    let name = percent_encoding::percent_decode_str(encoded).decode_utf8_lossy();
    let is_unusable = |sign: char| sign.is_control() || "/\\:*?\"<>|".contains(sign);
    let name = name.replace(is_unusable, " ");
    match name.trim_start_matches(['.', ' ']).trim_end() {
        "" => "bittery".into(),
        name => name.into(),
    }
}

/// The person sees the file only when it is complete, and what was there stays until then.
fn write(path: &Path, content: &[u8], is_own: bool) -> std::io::Result<()> {
    let folder = path.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(content)?;
    if !is_own {
        // Not every disk can keep the mark, and the file is wanted there too.
        let _ = mark_as_download(&file);
    }
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

/// As a browser does it, so that the system asks before it runs something of somebody else.
#[cfg(target_os = "macos")]
fn mark_as_download(file: &tempfile::NamedTempFile) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let mark = format!("0081;{:x};Bittery;", now.unwrap_or_default().as_secs());
    // SAFETY: the file is open, and both texts live until the call is over.
    let answer = unsafe {
        libc::fsetxattr(
            file.as_file().as_raw_fd(),
            c"com.apple.quarantine".as_ptr(),
            mark.as_ptr().cast(),
            mark.len(),
            0,
            0,
        )
    };
    match answer {
        0 => Ok(()),
        _ => Err(std::io::Error::last_os_error()),
    }
}

#[cfg(windows)]
fn mark_as_download(file: &tempfile::NamedTempFile) -> std::io::Result<()> {
    let mut stream = file.path().as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    std::fs::write(stream, "[ZoneTransfer]\r\nZoneId=3\r\n")
}

/// Linux has no such mark. There a new file cannot be run anyway.
#[cfg(target_os = "linux")]
fn mark_as_download(_: &tempfile::NamedTempFile) -> std::io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_replaces_the_one_before_and_nothing_else_is_left() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("scan.pdf");
        for content in [&b"before"[..], b"now"] {
            write(&path, content, true).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), content);
        }
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
        assert!(write(&folder.path().join("missing/scan.pdf"), b"", true).is_err());
    }

    #[cfg(target_os = "macos")]
    fn mark(path: &Path) -> Option<String> {
        use std::os::unix::ffi::OsStrExt;
        let path = std::ffi::CString::new(path.as_os_str().as_bytes()).unwrap();
        let mut mark = [0u8; 256];
        // SAFETY: the buffer is as long as the call hears.
        let length = unsafe {
            libc::getxattr(
                path.as_ptr(),
                c"com.apple.quarantine".as_ptr(),
                mark.as_mut_ptr().cast(),
                mark.len(),
                0,
                0,
            )
        };
        let mark = mark.get(..usize::try_from(length).ok()?)?;
        Some(String::from_utf8_lossy(mark).into())
    }

    #[cfg(windows)]
    fn mark(path: &Path) -> Option<String> {
        std::fs::read_to_string(format!("{}:Zone.Identifier", path.display())).ok()
    }

    #[cfg(any(target_os = "macos", windows))]
    #[test]
    fn only_a_file_from_an_attachment_is_marked_as_a_download() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("invoice.command");
        write(&path, b"from Tom", false).unwrap();
        let written = mark(&path).unwrap();
        let expected = if cfg!(windows) {
            "ZoneId=3"
        } else {
            ";Bittery;"
        };
        assert!(written.contains(expected), "{written}");
        write(&path, b"own", true).unwrap();
        assert_eq!(mark(&path), None);
    }

    #[test]
    fn a_name_is_a_name_and_no_path() {
        for (encoded, name) in [
            (
                "Notfall-Kit%20f%C3%BCr%20Lena.pdf",
                "Notfall-Kit für Lena.pdf",
            ),
            ("..%2F..%2F.zshrc", "zshrc"),
            (".hidden", "hidden"),
            ("%0A", "bittery"),
            ("", "bittery"),
        ] {
            assert_eq!(plain_name(encoded), name);
        }
    }
}
