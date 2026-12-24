//! Files that the person picked in a dialog of the system.

use async_trait::async_trait;
use bittery_client_core::{FileSource, FileTarget, RequestFile, RuntimeError, RuntimeErrorCode};
use std::{
    fs::File,
    io::{Read, Write},
    path::PathBuf,
};
use tempfile::NamedTempFile;
use zeroize::Zeroizing;

/// The file of an upload.
struct Chosen(File);

/// Where a download goes. The person sees the file only when it is complete.
struct Saved {
    file: NamedTempFile,
    destination: PathBuf,
}

pub(super) fn chosen(file: File) -> RequestFile {
    RequestFile::Source(Box::new(Chosen(file)))
}

pub(super) fn saved_at(destination: PathBuf) -> Result<RequestFile, RuntimeError> {
    let folder = destination.parent().ok_or_else(not_saved)?;
    let file = NamedTempFile::new_in(folder).map_err(|_| not_saved())?;
    Ok(RequestFile::Target(Box::new(Saved { file, destination })))
}

#[async_trait]
impl FileSource for Chosen {
    async fn read(&mut self, max_bytes: usize) -> Result<Zeroizing<Vec<u8>>, RuntimeError> {
        let mut bytes = Zeroizing::new(Vec::with_capacity(max_bytes));
        let mut part = (&mut self.0).take(max_bytes as u64);
        let read = part.read_to_end(&mut bytes);
        read.map_err(|_| {
            failure(
                RuntimeErrorCode::SourceFailure,
                "The file could not be read",
            )
        })?;
        Ok(bytes)
    }
}

#[async_trait]
impl FileTarget for Saved {
    async fn write(&mut self, bytes: &[u8]) -> Result<(), RuntimeError> {
        self.file.write_all(bytes).map_err(|_| not_saved())
    }

    fn finish(self: Box<Self>) -> Result<(), RuntimeError> {
        let saved = self.file.persist(&self.destination);
        saved.map(drop).map_err(|_| not_saved())
    }
}

fn not_saved() -> RuntimeError {
    failure(RuntimeErrorCode::SinkFailure, "The file could not be saved")
}

fn failure(code: RuntimeErrorCode, message: &str) -> RuntimeError {
    RuntimeError {
        code,
        message: message.into(),
        team_page_problem: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_chosen_file_is_read_in_parts_to_its_end() {
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(b"passport").unwrap();
        std::io::Seek::rewind(&mut file).unwrap();
        let RequestFile::Source(mut source) = chosen(file) else {
            panic!("a chosen file is a source")
        };
        assert_eq!(**source.read(5).await.unwrap(), *b"passp");
        assert_eq!(**source.read(5).await.unwrap(), *b"ort");
        assert!(source.read(5).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_download_replaces_the_file_only_when_it_is_complete() {
        let folder = tempfile::tempdir().unwrap();
        let destination = folder.path().join("scan.pdf");
        std::fs::write(&destination, b"before").unwrap();
        for is_complete in [false, true] {
            let RequestFile::Target(mut target) = saved_at(destination.clone()).unwrap() else {
                panic!("a place to save is a target")
            };
            target.write(b"opened").await.unwrap();
            assert_eq!(std::fs::read(&destination).unwrap(), b"before");
            if is_complete {
                target.finish().unwrap();
            }
        }
        assert_eq!(std::fs::read(&destination).unwrap(), b"opened");
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
    }
}
