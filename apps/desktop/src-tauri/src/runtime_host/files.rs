//! The files of a page. They cross the bridge as bytes: what the person picked in the dialog of the
//! system comes with an upload, and what Core has opened waits here until the page takes it.

use async_trait::async_trait;
use bittery_client_core::{FileSource, FileTarget, RequestFile, RuntimeError};
use std::sync::{Arc, Mutex};
use zeroize::Zeroizing;

type Bytes = Zeroizing<Vec<u8>>;

/// The file of an upload, and how much of it Core has read.
struct Given {
    bytes: Bytes,
    read: usize,
}

/// The file of a download. Nothing is in here until Core hands over its answer.
#[derive(Clone, Default)]
pub(crate) struct Opened(Arc<Mutex<Option<Bytes>>>);

struct Opening {
    bytes: Bytes,
    opened: Opened,
}

pub(crate) fn given(bytes: Bytes) -> RequestFile {
    RequestFile::Source(Box::new(Given { bytes, read: 0 }))
}

impl Opened {
    pub(crate) fn target(&self) -> RequestFile {
        RequestFile::Target(Box::new(Opening {
            bytes: Bytes::default(),
            opened: self.clone(),
        }))
    }

    pub(crate) fn take(&self) -> Option<Bytes> {
        self.0.lock().expect("Opened file poisoned").take()
    }
}

#[async_trait]
impl FileSource for Given {
    async fn read(&mut self, max_bytes: usize) -> Result<Bytes, RuntimeError> {
        let end = self.bytes.len().min(self.read + max_bytes);
        let part = self.bytes[self.read..end].to_vec();
        self.read = end;
        Ok(Bytes::new(part))
    }
}

#[async_trait]
impl FileTarget for Opening {
    async fn write(&mut self, bytes: &[u8]) -> Result<(), RuntimeError> {
        // A vector that grows by itself would leave its old memory behind as it is.
        if self.bytes.capacity() - self.bytes.len() < bytes.len() {
            let room = (self.bytes.len() + bytes.len()) * 2;
            let mut larger = Bytes::new(Vec::with_capacity(room));
            larger.extend_from_slice(&self.bytes);
            self.bytes = larger;
        }
        self.bytes.extend_from_slice(bytes);
        Ok(())
    }

    fn finish(self: Box<Self>) -> Result<(), RuntimeError> {
        let mut opened = self.opened.0.lock().expect("Opened file poisoned");
        *opened = Some(self.bytes);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_given_file_is_read_in_parts_to_its_end() {
        let RequestFile::Source(mut source) = given(Bytes::new(b"passport".to_vec())) else {
            panic!("a given file is a source")
        };
        assert_eq!(**source.read(5).await.unwrap(), *b"passp");
        assert_eq!(**source.read(5).await.unwrap(), *b"ort");
        assert!(source.read(5).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn an_opened_file_is_there_once_and_only_when_it_is_complete() {
        let opened = Opened::default();
        for is_complete in [false, true] {
            let RequestFile::Target(mut target) = opened.target() else {
                panic!("an opened file is a target")
            };
            target.write(b"pass").await.unwrap();
            target.write(b"port").await.unwrap();
            assert!(opened.take().is_none());
            if is_complete {
                target.finish().unwrap();
            }
        }
        assert_eq!(**opened.take().unwrap(), *b"passport");
        assert!(opened.take().is_none());
    }
}
