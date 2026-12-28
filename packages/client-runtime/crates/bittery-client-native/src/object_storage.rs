//! The storage for the encrypted content of files.

use crate::{http::exact_http_url, NativeHttpClient};
use async_trait::async_trait;
use bittery_client_core::{
    ObjectDownload, ObjectStorage, ObjectUpload, ObjectUploadOutcome, TransferFailed,
};
use reqwest::{
    header::{CONTENT_LENGTH, CONTENT_TYPE, IF_NONE_MATCH},
    StatusCode,
};
use std::path::{Path, PathBuf};
use tokio::{
    fs::File,
    io::{AsyncSeekExt, AsyncWriteExt},
};
use tokio_util::io::ReaderStream;

pub(crate) struct NativeObjectStorage {
    client: NativeHttpClient,
    /// Uploads wait here. Android has no folder of the system for that.
    directory: PathBuf,
}

impl NativeObjectStorage {
    pub(crate) fn new(directory: &Path, client: NativeHttpClient) -> Self {
        Self {
            client,
            directory: directory.to_path_buf(),
        }
    }
}

fn transfer_error(error: bittery_client_core::RuntimeError) -> TransferFailed {
    match error.code {
        bittery_client_core::RuntimeErrorCode::ServerKeyMismatch => {
            TransferFailed::ServerKeyMismatch
        }
        _ => TransferFailed::Unavailable,
    }
}

struct Download(reqwest::Response);

struct Upload {
    client: NativeHttpClient,
    url: reqwest::Url,
    pin: Option<bittery_client_core::TlsPin>,
    /// Has no name, so the system deletes it even when the app crashes.
    content: File,
    length: u64,
}

#[async_trait]
impl ObjectStorage for NativeObjectStorage {
    async fn download(
        &self,
        url: &str,
        pin: Option<bittery_client_core::TlsPin>,
    ) -> Result<Box<dyn ObjectDownload>, TransferFailed> {
        let url = exact_http_url(url).map_err(|_| TransferFailed::Unavailable)?;
        let request = self.client.request(reqwest::Method::GET, url);
        let response = self
            .client
            .send(request, pin)
            .await
            .map_err(transfer_error)?
            .ok_or(TransferFailed::Unavailable)?;
        let response = response
            .error_for_status()
            .map_err(|_| TransferFailed::Unavailable)?;
        if response.status().is_redirection() {
            return Err(TransferFailed::Unavailable);
        }
        Ok(Box::new(Download(response)))
    }

    async fn upload(
        &self,
        url: &str,
        pin: Option<bittery_client_core::TlsPin>,
    ) -> Result<Box<dyn ObjectUpload>, TransferFailed> {
        let content =
            tempfile::tempfile_in(&self.directory).map_err(|_| TransferFailed::Unavailable)?;
        Ok(Box::new(Upload {
            client: self.client.clone(),
            pin,
            url: exact_http_url(url).map_err(|_| TransferFailed::Unavailable)?,
            content: File::from_std(content),
            length: 0,
        }))
    }
}

#[async_trait]
impl ObjectDownload for Download {
    async fn next_chunk(&mut self) -> Result<Option<Vec<u8>>, TransferFailed> {
        let chunk = self
            .0
            .chunk()
            .await
            .map_err(|_| TransferFailed::Unavailable)?;
        Ok(chunk.map(|chunk| chunk.to_vec()))
    }
}

#[async_trait]
impl ObjectUpload for Upload {
    async fn write(&mut self, bytes: &[u8]) -> Result<(), TransferFailed> {
        self.length += bytes.len() as u64;
        let written = self.content.write_all(bytes).await;
        written.map_err(|_| TransferFailed::Unavailable)
    }

    async fn finish(&mut self) -> Result<ObjectUploadOutcome, TransferFailed> {
        self.content
            .flush()
            .await
            .map_err(|_| TransferFailed::Unavailable)?;
        self.content
            .rewind()
            .await
            .map_err(|_| TransferFailed::Unavailable)?;
        let content = self
            .content
            .try_clone()
            .await
            .map_err(|_| TransferFailed::Unavailable)?;
        let request = self
            .client
            .request(reqwest::Method::PUT, self.url.clone())
            .header(CONTENT_TYPE, "application/octet-stream")
            .header(CONTENT_LENGTH, self.length)
            // Its address is good for one file, and the storage asks for this.
            .header(IF_NONE_MATCH, "*")
            .body(reqwest::Body::wrap_stream(ReaderStream::new(content)));
        match self
            .client
            .send(request, self.pin)
            .await
            .map_err(transfer_error)?
        {
            Some(response) if response.status().is_success() => Ok(ObjectUploadOutcome::Uploaded),
            // Something is there already. The Server looks at it, as after a lost answer.
            Some(response) if response.status() == StatusCode::PRECONDITION_FAILED => {
                Ok(ObjectUploadOutcome::Unanswered)
            }
            Some(_) => Err(TransferFailed::Unavailable),
            None => Ok(ObjectUploadOutcome::Unanswered),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::AsyncReadExt,
        net::{TcpListener, TcpStream},
    };

    /// Answers one request, and gives what was asked.
    async fn storage(
        answer: &'static [u8],
        body: usize,
    ) -> (String, tokio::task::JoinHandle<Vec<u8>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/object?signed=1", listener.local_addr().unwrap());
        let asked = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let asked = request(&mut socket, body).await;
            socket.write_all(answer).await.unwrap();
            asked
        });
        (url, asked)
    }

    async fn request(socket: &mut TcpStream, body: usize) -> Vec<u8> {
        let mut read = Vec::new();
        while !read.ends_with(b"\r\n\r\n") {
            read.push(socket.read_u8().await.unwrap());
        }
        let mut content = vec![0; body];
        socket.read_exact(&mut content).await.unwrap();
        read.extend(content);
        read
    }

    #[tokio::test]
    async fn a_download_gives_the_content_and_nothing_after_a_refusal() {
        let objects =
            NativeObjectStorage::new(&std::env::temp_dir(), NativeHttpClient::new().unwrap());
        let content = b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\nConnection: close\r\n\r\nsealed";
        let (url, asked) = storage(content, 0).await;
        let mut download = objects.download(&url, None).await.unwrap();
        let mut received = Vec::new();
        while let Some(chunk) = download.next_chunk().await.unwrap() {
            received.extend(chunk);
        }
        assert_eq!(received, b"sealed");
        let asked = String::from_utf8(asked.await.unwrap()).unwrap();
        assert!(asked.starts_with("GET /object?signed=1 "), "{asked}");

        for refusal in [
            &b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n"[..],
            b"HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: 0\r\n\r\n",
        ] {
            let (url, _asked) = storage(refusal, 0).await;
            assert!(objects.download(&url, None).await.is_err());
        }
    }

    #[tokio::test]
    async fn an_upload_arrives_whole_and_says_what_the_storage_answered() {
        let objects =
            NativeObjectStorage::new(&std::env::temp_dir(), NativeHttpClient::new().unwrap());
        for (answer, expected) in [
            (
                &b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n"[..],
                Ok(ObjectUploadOutcome::Uploaded),
            ),
            (
                b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n",
                Err(TransferFailed::Unavailable),
            ),
            (
                b"HTTP/1.1 412 Precondition Failed\r\nContent-Length: 0\r\n\r\n",
                Ok(ObjectUploadOutcome::Unanswered),
            ),
            (b"", Ok(ObjectUploadOutcome::Unanswered)),
        ] {
            let (url, asked) = storage(answer, 6).await;
            let mut upload = objects.upload(&url, None).await.unwrap();
            upload.write(b"sea").await.unwrap();
            upload.write(b"led").await.unwrap();
            assert_eq!(upload.finish().await, expected);
            let asked = String::from_utf8(asked.await.unwrap()).unwrap();
            assert!(asked.starts_with("PUT /object?signed=1 "), "{asked}");
            assert!(asked.contains("content-length: 6\r\n"), "{asked}");
            assert!(asked.contains("if-none-match: *\r\n"), "{asked}");
            assert!(asked.ends_with("\r\n\r\nsealed"), "{asked}");
        }
    }
}
