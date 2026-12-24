//! Saves a file that a page has made or decrypted, where the person wants it.

use std::{io::Write, path::Path};
use tauri::{
    ipc::{InvokeBody, Request},
    WebviewWindow,
};
use tauri_plugin_dialog::DialogExt;

/// The name of the file, percent-encoded because a header holds only Western letters.
const NAME: &str = "file-name";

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
    write(&path, content).map_err(|_| not_saved())?;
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
fn write(path: &Path, content: &[u8]) -> std::io::Result<()> {
    let folder = path.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(content)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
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
            write(&path, content).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), content);
        }
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
        assert!(write(&folder.path().join("missing/scan.pdf"), b"").is_err());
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
