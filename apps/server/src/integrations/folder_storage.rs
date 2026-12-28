//! Attachments and pictures in a folder of this computer, for a Server without an object storage (ADR 0020).
//!
//! It gives out signed addresses as S3 does, and they lead to `/files` of this Server. A signature holds for one
//! method, name, type, size and end. Whoever asks for anything else has no signature.
use std::{
    collections::HashSet,
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    body::{Body, Bytes},
    http::{
        header::{CONTENT_LENGTH, CONTENT_TYPE},
        HeaderMap, Method,
    },
};
use base64::{engine::general_purpose::STANDARD, Engine};
use futures_util::StreamExt;
use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use time::OffsetDateTime;
use tokio::{
    fs::{self, File},
    io::AsyncWriteExt,
};

use super::storage::{resolve_public_url, ObjectStorage, StorageError};
use crate::{config::FolderConfig, data_folder::sync_folder};

/// Where the router has the files.
pub(crate) const FILES_PATH: &str = "/files/";
/// Changing this text ends every address that is on its way.
const SIGNING_KEY: &[u8] = b"bittery-files-v1";
/// Clients that know the hash of what they send name it here, as they do for S3.
const CHECKSUM_HEADER: &str = "x-amz-checksum-sha256";

#[derive(Clone)]
pub struct FolderStorage {
    files: PathBuf,
    /// Files that are not complete yet. On the same disk, so that a complete one moves in one step.
    unfinished: PathBuf,
    work_lock: PathBuf,
    /// The names that something is being sent for. Each takes room for one file, however often it is sent.
    arriving: Arc<Mutex<HashSet<String>>>,
    address: String,
    signing_key: Vec<u8>,
}

// Cancelling a connection drops the upload future without returning an
// error to its caller. The file stays temporary until the atomic rename.
struct Incoming(PathBuf);

impl Drop for Incoming {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

struct Arriving<'a>(&'a FolderStorage, String);

impl Drop for Arriving<'_> {
    fn drop(&mut self) {
        let mut arriving = self.0.arriving.lock().unwrap_or_else(|it| it.into_inner());
        arriving.remove(&self.1);
    }
}

#[derive(Debug)]
pub(crate) enum UploadError {
    /// It came too late, was cut off or is not what its hash says.
    NotWhole,
    /// The same file is on its way already.
    Twice,
    Disk(io::Error),
}

impl From<io::Error> for UploadError {
    fn from(error: io::Error) -> Self {
        Self::Disk(error)
    }
}

impl FolderStorage {
    pub(crate) fn at(&self, address: String) -> Self {
        Self {
            address,
            ..self.clone()
        }
    }

    pub(crate) fn open(config: &FolderConfig) -> Self {
        Self {
            files: config.folder.files(),
            unfinished: config.folder.unfinished(),
            work_lock: config.folder.work_lock(),
            arriving: Arc::default(),
            address: config.address.trim_end_matches('/').to_owned(),
            signing_key: mac(config.secret.as_bytes(), SIGNING_KEY),
        }
    }

    /// Names come from the Server itself. Still, one that could lead out of the folder has no place in it.
    fn place(&self, key: &str) -> Option<PathBuf> {
        let is_plain = |part: &str| {
            !part.is_empty()
                && !part.starts_with('.')
                && part
                    .bytes()
                    .all(|sign| sign.is_ascii_alphanumeric() || b"-_.".contains(&sign))
        };
        key.split('/').all(is_plain).then(|| self.files.join(key))
    }

    fn known_place(&self, key: &str) -> io::Result<PathBuf> {
        self.place(key)
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))
    }

    fn signature(&self, method: &Method, key: &str, what: &str, ends_at: i64) -> String {
        // No part can hold a line break, so two different requests never give the same text.
        let text = format!("{method}\n{key}\n{what}\n{ends_at}");
        hex::encode(mac(&self.signing_key, text.as_bytes()))
    }

    fn address(
        &self,
        method: &Method,
        key: &str,
        what: &str,
        lifetime: Duration,
    ) -> Result<String, StorageError> {
        if self.place(key).is_none() {
            return Err(StorageError::InvalidConfig("the name of a file".to_owned()));
        }
        let ends_at = OffsetDateTime::now_utc().unix_timestamp() + lifetime.as_secs().cast_signed();
        let signature = self.signature(method, key, what, ends_at);
        Ok(format!(
            "{}{FILES_PATH}{key}?ends={ends_at}&signature={signature}",
            self.address
        ))
    }

    /// When the address of this request ends, or `None` if the Server has not signed exactly this request.
    pub(crate) fn signed_until(
        &self,
        method: &Method,
        path: &str,
        query: Option<&str>,
        headers: &HeaderMap,
    ) -> Option<OffsetDateTime> {
        let key = path.strip_prefix(FILES_PATH)?;
        self.place(key)?;
        let value = |name: &str| {
            query?
                .split('&')
                .find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
        };
        let ends_at: i64 = value("ends")?.parse().ok()?;
        let what = if method == Method::PUT {
            described(
                header(headers, CONTENT_TYPE.as_str())?,
                header(headers, CONTENT_LENGTH.as_str())?.parse().ok()?,
            )
        } else {
            String::new()
        };
        let expected = self.signature(method, key, &what, ends_at);
        let is_signed = bool::from(expected.as_bytes().ct_eq(value("signature")?.as_bytes()));
        let ends_at = OffsetDateTime::from_unix_timestamp(ends_at).ok()?;
        (is_signed && OffsetDateTime::now_utc() < ends_at).then_some(ends_at)
    }

    /// Where a stored file is, for whoever has shown a signature for it.
    pub(crate) fn stored(&self, path: &str) -> Option<PathBuf> {
        self.place(path.strip_prefix(FILES_PATH)?)
    }

    /// Takes a file whose request was signed. Nobody sees it before all of it is on the disk.
    pub(crate) async fn receive(
        &self,
        path: &str,
        headers: &HeaderMap,
        body: Body,
        until: OffsetDateTime,
    ) -> Result<(), UploadError> {
        let key = path.strip_prefix(FILES_PATH).unwrap_or_default();
        let target = self.known_place(key)?;
        let _arriving = self.announce(key).ok_or(UploadError::Twice)?;
        let length: u64 = header(headers, CONTENT_LENGTH.as_str())
            .and_then(|length| length.parse().ok())
            .ok_or(UploadError::NotWhole)?;
        let checksum = header(headers, CHECKSUM_HEADER).map(str::to_owned);
        let left = (until - OffsetDateTime::now_utc()).max(time::Duration::ZERO);
        let received = async {
            let (incoming, mut file) = self.incoming().await?;
            let mut hash = Sha256::new();
            let mut size = 0;
            let mut parts = body.into_data_stream();
            while let Some(part) = parts.next().await {
                let part = part.map_err(|_| UploadError::NotWhole)?;
                size += part.len() as u64;
                if size > length {
                    return Err(UploadError::NotWhole);
                }
                hash.update(&part);
                file.write_all(&part).await?;
            }
            let is_right = checksum.is_none_or(|sent| sent == STANDARD.encode(hash.finalize()));
            if size != length || !is_right {
                return Err(UploadError::NotWhole);
            }
            // Without this, an error of the last part would not come up.
            file.flush().await?;
            file.sync_all().await?;
            Ok::<_, UploadError>(incoming)
        };
        let incoming = tokio::time::timeout(left.unsigned_abs(), received)
            .await
            .map_err(|_| UploadError::NotWhole)??;
        self.move_into_place(&incoming.0, &target).await?;
        Ok(())
    }

    fn announce(&self, key: &str) -> Option<Arriving<'_>> {
        let mut arriving = self.arriving.lock().unwrap_or_else(|it| it.into_inner());
        arriving
            .insert(key.to_owned())
            .then(|| Arriving(self, key.to_owned()))
    }

    async fn incoming(&self) -> io::Result<(Incoming, File)> {
        let path = self
            .unfinished
            .join(format!("{:032x}", rand::random::<u128>()));
        // Create the guard with the file, even if the caller leaves during creation.
        tokio::task::spawn_blocking(move || {
            let file = std::fs::File::create_new(&path)?;
            Ok((Incoming(path), File::from_std(file)))
        })
        .await?
    }

    async fn write(&self, key: &str, bytes: &[u8]) -> io::Result<()> {
        let target = self.known_place(key)?;
        let (incoming, mut file) = self.incoming().await?;
        file.write_all(bytes).await?;
        file.flush().await?;
        file.sync_all().await?;
        drop(file);
        self.move_into_place(&incoming.0, &target).await
    }

    /// After this a loss of power does not take the file away again.
    async fn move_into_place(&self, from: &Path, to: &Path) -> io::Result<()> {
        let folder = to.parent().expect("a file is in a folder");
        fs::create_dir_all(folder).await?;
        fs::rename(from, to).await?;
        // The name of a new folder is in the one around it.
        for folder in folder.ancestors() {
            sync(folder).await?;
            if folder == self.files {
                break;
            }
        }
        Ok(())
    }

    async fn remove(&self, key: &str) -> io::Result<()> {
        let place = self.known_place(key)?;
        // No file goes that the database of a backup still names.
        let lock = std::fs::File::create(&self.work_lock)?;
        lock.try_lock_shared()
            .map_err(|_| io::Error::other("a backup is reading the files"))?;
        if unless_missing(fs::remove_file(&place)).await?.is_some() {
            sync(place.parent().expect("a file is in a folder")).await?;
        }
        Ok(())
    }

    /// A stored picture. Only the Server shows them, and it looks itself what they are.
    pub(crate) async fn read(&self, key: &str) -> io::Result<Option<Bytes>> {
        let Some(place) = self.place(key) else {
            return Ok(None);
        };
        Ok(unless_missing(fs::read(place)).await?.map(Bytes::from))
    }
}

fn described(content_type: &str, length: i64) -> String {
    format!("{content_type}\n{length}")
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name)?.to_str().ok()
}

fn mac(key: &[u8], text: &[u8]) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC takes a key of any length");
    mac.update(text);
    mac.finalize().into_bytes().to_vec()
}

async fn sync(folder: &Path) -> io::Result<()> {
    let folder = folder.to_owned();
    tokio::task::spawn_blocking(move || sync_folder(&folder)).await?
}

async fn unless_missing<T>(
    result: impl std::future::Future<Output = io::Result<T>>,
) -> io::Result<Option<T>> {
    match result.await {
        Ok(found) => Ok(Some(found)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

#[async_trait::async_trait]
impl ObjectStorage for FolderStorage {
    async fn presign_upload(
        &self,
        key: &str,
        content_type: &str,
        content_length: Option<i64>,
        expires_in_seconds: Option<u64>,
    ) -> Result<String, StorageError> {
        let length = content_length
            .ok_or_else(|| StorageError::InvalidConfig("an upload without a size".to_owned()))?;
        let lifetime = Duration::from_secs(expires_in_seconds.unwrap_or(300));
        self.address(
            &Method::PUT,
            key,
            &described(content_type, length),
            lifetime,
        )
    }

    async fn presign_download(
        &self,
        key: &str,
        expires_in_seconds: Option<u64>,
    ) -> Result<String, StorageError> {
        let lifetime = Duration::from_secs(expires_in_seconds.unwrap_or(300));
        self.address(&Method::GET, key, "", lifetime)
    }

    /// The type is not kept. Only pictures are stored this way, and their first bytes say what they are.
    async fn put(&self, key: &str, _content_type: &str, bytes: Bytes) -> Result<(), StorageError> {
        self.write(key, &bytes)
            .await
            .map_err(|error| StorageError::PutObject(error.to_string()))
    }

    async fn head(&self, key: &str) -> Result<Option<i64>, StorageError> {
        let look = async { fs::metadata(self.known_place(key)?).await };
        let found = unless_missing(look)
            .await
            .map_err(|error| StorageError::HeadObject(error.to_string()))?;
        Ok(found.map(|file| file.len().cast_signed()))
    }

    async fn delete(&self, key: &str) -> Result<(), StorageError> {
        self.remove(key)
            .await
            .map_err(|error| StorageError::DeleteObject(error.to_string()))
    }

    fn public_url(&self, key: &str) -> Option<String> {
        resolve_public_url(Some(&format!("{}/cdn", self.address)), key)
    }

    fn folder(&self) -> Option<&FolderStorage> {
        Some(self)
    }
}

#[cfg(test)]
#[path = "folder_storage_tests.rs"]
mod tests;
