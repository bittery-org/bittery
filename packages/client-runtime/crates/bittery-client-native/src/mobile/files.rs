//! The file of an upload or a download, as the app has opened it: what somebody chose in the picker of the
//! system, or where they want to have it. Only its descriptor comes in, so nothing of it lies in a folder of
//! the app on the way.
use super::failure;
use async_trait::async_trait;
use bittery_client_core::{
    FileSource, FileTarget, RequestFile, RuntimeError, RuntimeErrorCode, RuntimeRequest,
};
use std::{
    fs::File,
    io::{ErrorKind, Read, Write},
    os::fd::OwnedFd,
};
use zeroize::Zeroizing;

/// What this request does with the file. `None` when it needs none.
pub(super) fn file_of(request: &RuntimeRequest, file: OwnedFd) -> Option<RequestFile> {
    let file = File::from(file);
    match request {
        RuntimeRequest::UploadAttachment { .. } => {
            Some(RequestFile::Source(Box::new(Chosen(Some(file)))))
        }
        RuntimeRequest::DownloadAttachment { .. } => {
            let file = Unfinished(Some(file));
            Some(RequestFile::Target(Box::new(Wanted(Some(file)))))
        }
        _ => None,
    }
}

/// Reads and writes may wait, for a slow card or for another app at the other end. `file` is away for as
/// long as that takes. When nobody waits for it any more, the last read or write drops it.
async fn with<F: Send + 'static, T: Send + 'static>(
    file: &mut Option<F>,
    code: RuntimeErrorCode,
    work: impl FnOnce(&mut F) -> std::io::Result<T> + Send + 'static,
) -> Result<T, RuntimeError> {
    let mut taken = file.take().ok_or_else(|| failure(code))?;
    let work = tokio::task::spawn_blocking(move || (work(&mut taken), taken));
    let (done, taken) = work.await.map_err(|_| failure(code))?;
    *file = Some(taken);
    done.map_err(|_| failure(code))
}

struct Chosen(Option<File>);

#[async_trait]
impl FileSource for Chosen {
    async fn read(&mut self, max_bytes: usize) -> Result<Zeroizing<Vec<u8>>, RuntimeError> {
        let read = move |file: &mut File| {
            let mut bytes = Zeroizing::new(vec![0; max_bytes]);
            loop {
                match file.read(&mut bytes) {
                    Err(error) if error.kind() == ErrorKind::Interrupted => {}
                    read => {
                        bytes.truncate(read?);
                        return Ok(bytes);
                    }
                }
            }
        };
        with(&mut self.0, RuntimeErrorCode::SourceFailure, read).await
    }
}

/// Half of a file helps nobody, so it is emptied. The app deletes it, because only the app knows where it is.
struct Unfinished(Option<File>);

impl Drop for Unfinished {
    fn drop(&mut self) {
        if let Some(file) = &self.0 {
            let _ = file.set_len(0);
        }
    }
}

struct Wanted(Option<Unfinished>);

#[async_trait]
impl FileTarget for Wanted {
    async fn write(&mut self, bytes: &[u8]) -> Result<(), RuntimeError> {
        let bytes = Zeroizing::new(bytes.to_vec());
        let write = move |Unfinished(file): &mut Unfinished| {
            let file = file.as_mut().ok_or(ErrorKind::NotFound)?;
            file.write_all(&bytes)
        };
        with(&mut self.0, RuntimeErrorCode::SinkFailure, write).await
    }

    fn finish(self: Box<Self>) -> Result<(), RuntimeError> {
        let finished = self.0.and_then(|mut file| file.0.take());
        finished
            .map(drop)
            .ok_or(failure(RuntimeErrorCode::SinkFailure))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Seek;

    fn request(json: &str) -> RuntimeRequest {
        serde_json::from_str(json).unwrap()
    }

    const DOWNLOAD: &str =
        r#"{"type":"downloadAttachment","accountId":"lena","attachmentId":"passport"}"#;
    const UPLOAD: &str = r#"{"type":"uploadAttachment","accountId":"lena","itemId":"identity",
        "name":"passport.pdf","contentType":"application/pdf","fileSize":"8"}"#;

    #[tokio::test]
    async fn a_chosen_file_is_read_in_parts_to_its_end() {
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(b"passport").unwrap();
        file.rewind().unwrap();
        let Some(RequestFile::Source(mut source)) = file_of(&request(UPLOAD), file.into()) else {
            panic!("an upload reads its file")
        };
        assert_eq!(**source.read(5).await.unwrap(), *b"passp");
        assert_eq!(**source.read(5).await.unwrap(), *b"ort");
        assert!(source.read(5).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_download_that_does_not_come_to_its_end_leaves_nothing_behind() {
        for is_finished in [false, true] {
            let mut file = tempfile::tempfile().unwrap();
            let own = file.try_clone().unwrap();
            let Some(RequestFile::Target(mut target)) = file_of(&request(DOWNLOAD), own.into())
            else {
                panic!("a download writes its file")
            };
            target.write(b"pass").await.unwrap();
            target.write(b"port").await.unwrap();
            if is_finished {
                target.finish().unwrap();
            } else {
                drop(target);
            }
            let mut text = String::new();
            file.rewind().unwrap();
            file.read_to_string(&mut text).unwrap();
            assert_eq!(text, if is_finished { "passport" } else { "" });
        }
    }

    #[test]
    fn nobody_waits_for_a_write_that_is_under_way_and_still_nothing_is_left() {
        let file = tempfile::tempfile().unwrap();
        let own = file.try_clone().unwrap();
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async {
            let mut wanted = Some(Unfinished(Some(own)));
            let write = |Unfinished(file): &mut Unfinished| {
                std::thread::sleep(std::time::Duration::from_millis(100));
                file.as_mut().unwrap().write_all(b"passport")
            };
            let writing = with(&mut wanted, RuntimeErrorCode::SinkFailure, write);
            let gave_up = std::time::Duration::from_millis(20);
            assert!(tokio::time::timeout(gave_up, writing).await.is_err());
        });
        // Waits for whatever still runs.
        drop(runtime);
        assert_eq!(file.metadata().unwrap().len(), 0);
    }

    #[test]
    fn whatever_is_about_no_file_gets_none() {
        let file = tempfile::tempfile().unwrap();
        assert!(file_of(&request(r#"{"type":"networkReturned"}"#), file.into()).is_none());
    }
}
