use std::time::Duration;

use axum::body::Bytes;
use hmac::{Hmac, KeyInit, Mac};
use reqwest::{header::CONTENT_LENGTH, Method};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use url::Url;

use super::folder_storage::FolderStorage;
use crate::config::S3Config;

type HmacSha256 = Hmac<Sha256>;

#[derive(Default)]
struct PresignUploadBinding<'a> {
    content_type: Option<&'a str>,
    content_length: Option<i64>,
}

const AWS_ALGORITHM: &str = "AWS4-HMAC-SHA256";
const S3_SERVICE: &str = "s3";
/// S3 services expect this in a presigned URL. A hash of the content is refused by most of them.
const UNSIGNED_PAYLOAD: &str = "UNSIGNED-PAYLOAD";

#[async_trait::async_trait]
pub trait ObjectStorage: Send + Sync {
    /// The address that takes one file of this type and size, once.
    async fn presign_upload(
        &self,
        key: &str,
        content_type: &str,
        content_length: Option<i64>,
        expires_in_seconds: Option<u64>,
    ) -> Result<String, StorageError>;
    async fn presign_download(
        &self,
        key: &str,
        expires_in_seconds: Option<u64>,
    ) -> Result<String, StorageError>;
    /// Stores a file that the Server already holds. The service serves it as `content_type`.
    async fn put(&self, key: &str, content_type: &str, bytes: Bytes) -> Result<(), StorageError>;
    /// The size of a stored file.
    async fn head(&self, key: &str) -> Result<Option<i64>, StorageError>;
    /// Success proves this invocation's physical deletion completed. Accepted asynchronous work,
    /// lost responses and cancellation are not completion; callers must conserve that uncertainty.
    async fn delete(&self, key: &str) -> Result<(), StorageError>;
    fn public_url(&self, key: &str) -> Option<String>;
    /// The files themselves, if this Server keeps them in a folder.
    fn folder(&self) -> Option<&FolderStorage> {
        None
    }
}

pub struct S3CompatibleStorage {
    config: S3Config,
    cdn_url: Option<String>,
    client: reqwest::Client,
}

impl S3CompatibleStorage {
    pub fn new(config: S3Config, cdn_url: Option<String>) -> Result<Self, StorageError> {
        object_url(&config, "configuration-check")?;
        Ok(Self {
            config,
            cdn_url: normalize_cdn_url(cdn_url),
            client: reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(5))
                .timeout(Duration::from_secs(30))
                .build()
                .map_err(|error| StorageError::InvalidConfig(error.to_string()))?,
        })
    }

    fn request(
        &self,
        method: Method,
        key: &str,
        header: Option<(&'static str, &str)>,
        body: Bytes,
    ) -> Result<reqwest::RequestBuilder, StorageError> {
        signed_request(&self.client, &self.config, method, key, header, body)
    }
}

pub struct UnavailableObjectStorage {
    cdn_url: Option<String>,
}

impl UnavailableObjectStorage {
    pub fn new(cdn_url: Option<String>) -> Self {
        Self {
            cdn_url: normalize_cdn_url(cdn_url),
        }
    }
}

pub fn object_storage_from_config(
    settings: &crate::config::StorageConfig,
) -> Result<std::sync::Arc<dyn ObjectStorage>, StorageError> {
    match (&settings.s3, &settings.folder) {
        (Some(config), _) => Ok(std::sync::Arc::new(S3CompatibleStorage::new(
            config.clone(),
            settings.cdn_url.clone(),
        )?)),
        (None, Some(config)) => Ok(std::sync::Arc::new(FolderStorage::open(config))),
        (None, None) => Ok(std::sync::Arc::new(UnavailableObjectStorage::new(
            settings.cdn_url.clone(),
        ))),
    }
}

fn normalize_cdn_url(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().trim_end_matches('/').to_string())
        .filter(|value| !value.is_empty())
}

pub(super) fn resolve_public_url(cdn_url: Option<&str>, key: &str) -> Option<String> {
    let key = key.trim().trim_start_matches('/');
    if key.is_empty() || !(key.starts_with("teams/") || key.starts_with("vaults/")) {
        return None;
    }
    Some(format!("{}/{key}", cdn_url?))
}

/// Where browsers send and fetch files. The Web app may only connect there if its page says so.
pub(crate) fn storage_origin(config: &S3Config) -> Result<String, StorageError> {
    Ok(bucket_url(config)?.origin().ascii_serialization())
}

/// Names come from the Server itself. Still, one that could lead somewhere else has no place in any storage:
/// an address drops tabs and line breaks, so two dots with a tab between them would leave their folder.
pub(crate) fn is_plain_key(key: &str) -> bool {
    key.split('/').all(|part| {
        !part.is_empty()
            && !part.starts_with('.')
            && part
                .bytes()
                .all(|sign| sign.is_ascii_alphanumeric() || b"-_.".contains(&sign))
    })
}

fn object_url(config: &S3Config, key: &str) -> Result<Url, StorageError> {
    if !is_plain_key(key) {
        return Err(StorageError::InvalidConfig("the name of a file".to_owned()));
    }
    let mut url = bucket_url(config)?;
    url.path_segments_mut()
        .map_err(|()| not_a_base())?
        .extend(key.split('/'));
    Ok(url)
}

fn not_a_base() -> StorageError {
    StorageError::InvalidConfig("storage endpoint cannot be a base URL".into())
}

fn bucket_url(config: &S3Config) -> Result<Url, StorageError> {
    let mut url = Url::parse(config.endpoint.trim())
        .map_err(|error| StorageError::InvalidConfig(error.to_string()))?;
    let bucket = config.bucket.trim_matches('/');
    if config.is_bucket_in_host {
        let host = format!("{bucket}.{}", url.host_str().unwrap_or_default());
        url.set_host(Some(&host))
            .map_err(|error| StorageError::InvalidConfig(error.to_string()))?;
    }
    {
        let mut segments = url.path_segments_mut().map_err(|()| not_a_base())?;
        segments.pop_if_empty();
        if !config.is_bucket_in_host {
            segments.push(bucket);
        }
    }
    Ok(url)
}

/// The time of a signature as `YYYYMMDDTHHMMSSZ`. Its first eight characters are the signing date.
fn amz_date(now: OffsetDateTime) -> String {
    let (hour, minute, second) = now.to_hms();
    format!(
        "{:04}{:02}{:02}T{hour:02}{minute:02}{second:02}Z",
        now.year(),
        u8::from(now.month()),
        now.day(),
    )
}

fn presigned_url(
    config: &S3Config,
    method: &str,
    key: &str,
    binding: PresignUploadBinding<'_>,
    expires_in: Duration,
    now: OffsetDateTime,
) -> Result<String, StorageError> {
    let mut url = object_url(config, key)?;
    let amz_date = amz_date(now);
    let date = amz_date[..8].to_owned();
    let scope = credential_scope(&date, &config.region);

    let mut headers = vec![("host".to_string(), host_header(&url)?)];
    if let Some(content_type) = binding.content_type {
        headers.push(("content-type".to_string(), content_type.to_string()));
    }
    if let Some(content_length) = binding.content_length {
        headers.push(("content-length".to_string(), content_length.to_string()));
    }
    if method == "PUT" {
        // The address holds longer than the upload takes. The service keeps the first file and refuses others.
        headers.push(("if-none-match".to_string(), "*".to_string()));
    }
    headers.sort_by(|left, right| left.0.cmp(&right.0));
    let signed_headers = headers
        .iter()
        .map(|(name, _)| name.as_str())
        .collect::<Vec<_>>()
        .join(";");

    let mut query_params = vec![
        ("X-Amz-Algorithm".to_string(), AWS_ALGORITHM.to_string()),
        (
            "X-Amz-Credential".to_string(),
            format!("{}/{}", config.access_key_id, scope),
        ),
        ("X-Amz-Date".to_string(), amz_date.clone()),
        (
            "X-Amz-Expires".to_string(),
            expires_in.as_secs().to_string(),
        ),
        ("X-Amz-SignedHeaders".to_string(), signed_headers.clone()),
    ];
    let canonical_query = canonical_query_string(&query_params);
    let canonical_request = canonical_request(
        method,
        url.path(),
        &canonical_query,
        &headers,
        &signed_headers,
        UNSIGNED_PAYLOAD,
    );
    let signature = signature(
        &config.secret_access_key,
        &date,
        &config.region,
        &string_to_sign(&amz_date, &scope, &canonical_request),
    )?;

    query_params.push(("X-Amz-Signature".to_string(), signature));
    url.set_query(Some(&canonical_query_string(&query_params)));
    Ok(url.to_string())
}

fn signed_request(
    client: &reqwest::Client,
    config: &S3Config,
    method: Method,
    key: &str,
    header: Option<(&'static str, &str)>,
    body: Bytes,
) -> Result<reqwest::RequestBuilder, StorageError> {
    let url = object_url(config, key)?;
    let amz_date = amz_date(OffsetDateTime::now_utc());
    let date = amz_date[..8].to_owned();
    let scope = credential_scope(&date, &config.region);
    let payload_hash = hex::encode(Sha256::digest(&body));
    let mut headers = vec![
        ("host".to_string(), host_header(&url)?),
        ("x-amz-content-sha256".to_string(), payload_hash.clone()),
        ("x-amz-date".to_string(), amz_date.clone()),
    ];
    headers.extend(header.map(|(name, value)| (name.to_owned(), value.to_owned())));
    headers.sort_by(|left, right| left.0.cmp(&right.0));
    let signed_headers = headers
        .iter()
        .map(|(name, _)| name.as_str())
        .collect::<Vec<_>>()
        .join(";");
    let canonical_request = canonical_request(
        method.as_str(),
        url.path(),
        url.query().unwrap_or_default(),
        &headers,
        &signed_headers,
        &payload_hash,
    );
    let signature = signature(
        &config.secret_access_key,
        &date,
        &config.region,
        &string_to_sign(&amz_date, &scope, &canonical_request),
    )?;
    let authorization = format!(
        "{AWS_ALGORITHM} Credential={}/{scope}, SignedHeaders={signed_headers}, Signature={signature}",
        config.access_key_id,
    );

    let mut request = client.request(method, url).body(body);
    for (name, value) in headers {
        request = request.header(name, value);
    }
    Ok(request.header("Authorization", authorization))
}

#[async_trait::async_trait]
impl ObjectStorage for S3CompatibleStorage {
    async fn presign_upload(
        &self,
        key: &str,
        content_type: &str,
        content_length: Option<i64>,
        expires_in_seconds: Option<u64>,
    ) -> Result<String, StorageError> {
        presigned_url(
            &self.config,
            "PUT",
            key,
            PresignUploadBinding {
                content_type: Some(content_type),
                content_length,
            },
            Duration::from_secs(expires_in_seconds.unwrap_or(300)),
            OffsetDateTime::now_utc(),
        )
    }
    async fn presign_download(
        &self,
        key: &str,
        expires_in_seconds: Option<u64>,
    ) -> Result<String, StorageError> {
        presigned_url(
            &self.config,
            "GET",
            key,
            PresignUploadBinding::default(),
            Duration::from_secs(expires_in_seconds.unwrap_or(300)),
            OffsetDateTime::now_utc(),
        )
    }
    async fn put(&self, key: &str, content_type: &str, bytes: Bytes) -> Result<(), StorageError> {
        let header = Some(("content-type", content_type));
        let response = self
            .request(Method::PUT, key, header, bytes)?
            .send()
            .await
            .map_err(|error| StorageError::PutObject(error.to_string()))?;
        if response.status().is_success() {
            Ok(())
        } else {
            let answer = format!("storage returned {}", response.status());
            Err(StorageError::PutObject(answer))
        }
    }
    async fn head(&self, key: &str) -> Result<Option<i64>, StorageError> {
        let response = self
            .request(Method::HEAD, key, None, Bytes::new())?
            .send()
            .await
            .map_err(|error| StorageError::HeadObject(error.to_string()))?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !response.status().is_success() {
            let answer = format!("storage returned {}", response.status());
            return Err(StorageError::HeadObject(answer));
        }
        let size = response
            .headers()
            .get(CONTENT_LENGTH)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse().ok());
        Ok(Some(size.unwrap_or_default()))
    }
    async fn delete(&self, key: &str) -> Result<(), StorageError> {
        let response = self
            .request(Method::DELETE, key, None, Bytes::new())?
            .send()
            .await
            .map_err(|error| StorageError::DeleteObject(error.to_string()))?;
        if response.status() == reqwest::StatusCode::NO_CONTENT {
            Ok(())
        } else {
            let answer = format!("storage returned {}", response.status());
            Err(StorageError::DeleteObject(answer))
        }
    }
    fn public_url(&self, key: &str) -> Option<String> {
        resolve_public_url(self.cdn_url.as_deref(), key)
    }
}

#[async_trait::async_trait]
impl ObjectStorage for UnavailableObjectStorage {
    async fn presign_upload(
        &self,
        _key: &str,
        _content_type: &str,
        _content_length: Option<i64>,
        _expires_in_seconds: Option<u64>,
    ) -> Result<String, StorageError> {
        Err(StorageError::MissingConfig)
    }
    async fn presign_download(
        &self,
        _key: &str,
        _expires_in_seconds: Option<u64>,
    ) -> Result<String, StorageError> {
        Err(StorageError::MissingConfig)
    }
    async fn put(
        &self,
        _key: &str,
        _content_type: &str,
        _bytes: Bytes,
    ) -> Result<(), StorageError> {
        Err(StorageError::MissingConfig)
    }
    async fn head(&self, _key: &str) -> Result<Option<i64>, StorageError> {
        Err(StorageError::MissingConfig)
    }
    async fn delete(&self, _key: &str) -> Result<(), StorageError> {
        Err(StorageError::MissingConfig)
    }
    fn public_url(&self, key: &str) -> Option<String> {
        resolve_public_url(self.cdn_url.as_deref(), key)
    }
}

fn credential_scope(date: &str, region: &str) -> String {
    format!("{date}/{region}/{S3_SERVICE}/aws4_request")
}

fn canonical_request(
    method: &str,
    path: &str,
    query: &str,
    headers: &[(String, String)],
    signed_headers: &str,
    payload_hash: &str,
) -> String {
    let canonical_headers = headers
        .iter()
        .map(|(name, value)| format!("{name}:{}\n", value.trim()))
        .collect::<String>();
    format!("{method}\n{path}\n{query}\n{canonical_headers}\n{signed_headers}\n{payload_hash}")
}

fn canonical_query_string(params: &[(String, String)]) -> String {
    let mut encoded = params
        .iter()
        .map(|(key, value)| (percent_encode(key), percent_encode(value)))
        .collect::<Vec<_>>();
    encoded.sort();
    encoded
        .into_iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("&")
}

fn string_to_sign(amz_date: &str, scope: &str, canonical_request: &str) -> String {
    let request_hash = hex::encode(Sha256::digest(canonical_request.as_bytes()));
    format!("{AWS_ALGORITHM}\n{amz_date}\n{scope}\n{request_hash}")
}

fn signature(
    secret_access_key: &str,
    date: &str,
    region: &str,
    string_to_sign: &str,
) -> Result<String, StorageError> {
    let date_key = hmac_sha256(
        format!("AWS4{secret_access_key}").as_bytes(),
        date.as_bytes(),
    )?;
    let region_key = hmac_sha256(&date_key, region.as_bytes())?;
    let service_key = hmac_sha256(&region_key, S3_SERVICE.as_bytes())?;
    let signing_key = hmac_sha256(&service_key, b"aws4_request")?;
    Ok(hex::encode(hmac_sha256(
        &signing_key,
        string_to_sign.as_bytes(),
    )?))
}

fn hmac_sha256(key: &[u8], payload: &[u8]) -> Result<Vec<u8>, StorageError> {
    let mut mac = HmacSha256::new_from_slice(key)
        .map_err(|error| StorageError::InvalidConfig(error.to_string()))?;
    mac.update(payload);
    Ok(mac.finalize().into_bytes().to_vec())
}

fn host_header(url: &Url) -> Result<String, StorageError> {
    let host = url
        .host_str()
        .ok_or_else(|| StorageError::InvalidConfig("storage endpoint is missing a host".into()))?;
    match url.port() {
        Some(port) => Ok(format!("{host}:{port}")),
        None => Ok(host.to_string()),
    }
}

fn percent_encode(value: &str) -> String {
    value
        .bytes()
        .flat_map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                vec![byte as char]
            }
            _ => format!("%{byte:02X}").chars().collect(),
        })
        .collect()
}

#[derive(Debug, Clone)]
pub enum StorageError {
    MissingConfig,
    InvalidConfig(String),
    PutObject(String),
    DeleteObject(String),
    HeadObject(String),
}

impl std::fmt::Display for StorageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
			Self::MissingConfig => write!(
				f,
				"Missing storage config. Set BITTERY_STORAGE_ENDPOINT, BITTERY_STORAGE_BUCKET, BITTERY_STORAGE_ACCESS_KEY_ID, and BITTERY_STORAGE_SECRET_ACCESS_KEY.",
			),
            Self::InvalidConfig(error) => write!(f, "invalid storage config: {error}"),
            Self::PutObject(error) => write!(f, "failed to store storage object: {error}"),
            Self::DeleteObject(error) => write!(f, "failed to delete storage object: {error}"),
            Self::HeadObject(error) => write!(f, "failed to inspect storage object: {error}"),
        }
    }
}

impl std::error::Error for StorageError {}

#[cfg(test)]
#[path = "storage_service_tests.rs"]
mod service_tests;
#[cfg(test)]
mod tests {
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
    };

    use super::{
        amz_date, object_storage_from_config, presigned_url, Duration, ObjectStorage, StorageError,
        UnavailableObjectStorage,
    };
    use crate::config::{S3Config, StorageConfig};

    #[test]
    fn the_signing_time_is_padded_utc_and_starts_with_the_signing_date() {
        let time = time::macros::datetime!(2026-01-02 03:04:05.987 UTC);
        assert_eq!(amz_date(time), "20260102T030405Z");
    }

    fn storage(endpoint: &str) -> std::sync::Arc<dyn ObjectStorage> {
        object_storage_from_config(&StorageConfig {
            s3: Some(S3Config {
                endpoint: endpoint.to_string(),
                region: "auto".to_string(),
                bucket: "bittery-test".to_string(),
                access_key_id: "test-access-key".to_string(),
                secret_access_key: "test-secret-key".to_string(),
                is_bucket_in_host: false,
            }),
            folder: None,
            cdn_url: None,
        })
        .expect("storage configuration should be valid")
    }

    fn unavailable_storage(cdn_url: Option<&str>) -> std::sync::Arc<dyn ObjectStorage> {
        object_storage_from_config(&StorageConfig {
            s3: None,
            folder: None,
            cdn_url: cdn_url.map(str::to_string),
        })
        .expect("absent object storage is intentional")
    }

    #[test]
    fn public_urls_are_resolved_by_the_adapter() {
        let storage =
            UnavailableObjectStorage::new(Some("https://cdn.example.invalid/assets".into()));

        assert_eq!(
            storage.public_url("vaults/user/avatar.png").as_deref(),
            Some("https://cdn.example.invalid/assets/vaults/user/avatar.png")
        );
        assert_eq!(storage.public_url("attachments/user/item/file.enc"), None);
    }

    #[tokio::test]
    async fn a_name_that_leads_somewhere_else_is_never_signed() {
        let storage = storage("https://storage.example.invalid");
        for key in [
            "vaults/.\t./secret",
            "vaults/../secret",
            "vaults//secret",
            "",
            "a b",
        ] {
            assert!(
                storage.presign_download(key, None).await.is_err(),
                "{key:?}"
            );
            assert!(storage.head(key).await.is_err(), "{key:?}");
        }
    }

    #[tokio::test]
    async fn presigned_upload_uses_path_style_bucket_and_signed_content_type() {
        let result = storage("https://storage.example.invalid")
            .presign_upload("vaults/user_123/avatar.png", "image/png", None, None)
            .await
            .expect("presigned upload should be created");
        let url = Url::parse(&result).expect("upload URL should parse");
        let params = url.query_pairs().collect::<Vec<_>>();

        assert_eq!(url.path(), "/bittery-test/vaults/user_123/avatar.png");
        assert_eq!(
            params
                .iter()
                .find(|(key, _)| key == "X-Amz-Expires")
                .map(|(_, value)| value.as_ref()),
            Some("300"),
        );
        assert_eq!(
            params
                .iter()
                .find(|(key, _)| key == "X-Amz-SignedHeaders")
                .map(|(_, value)| value.as_ref()),
            Some("content-type;host;if-none-match"),
        );
        assert!(params.iter().any(|(key, _)| key == "X-Amz-Signature"));
    }

    /// The example that AWS publishes for signed addresses. Its bucket is a subdomain, as on Railway.
    #[test]
    fn a_bucket_in_the_host_is_signed_as_s3_documents_it() {
        let mut config = S3Config {
            endpoint: "https://s3.amazonaws.com".into(),
            region: "us-east-1".into(),
            bucket: "examplebucket".into(),
            access_key_id: "AKIAIOSFODNN7EXAMPLE".into(),
            secret_access_key: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY".into(),
            is_bucket_in_host: true,
        };
        let signed = |config: &S3Config| {
            let now = time::macros::datetime!(2013-05-24 0:00 UTC);
            let day = Duration::from_secs(86_400);
            presigned_url(config, "GET", "test.txt", Default::default(), day, now).unwrap()
        };
        let address = signed(&config);
        assert!(address.starts_with("https://examplebucket.s3.amazonaws.com/test.txt?"));
        let signature = "aeeed9bbccd4d02ee5c0109b86d86835f995330da4c265957d157751f604d404";
        assert!(address.contains(&format!("X-Amz-Signature={signature}")));

        // Everybody else keeps the bucket in the path, such as R2 and the bundled storage.
        config.is_bucket_in_host = false;
        let in_the_path = signed(&config);
        assert!(in_the_path.starts_with("https://s3.amazonaws.com/examplebucket/test.txt?"));
    }

    #[tokio::test]
    async fn presigned_upload_binds_size_and_type() {
        let result = storage("https://storage.example.invalid")
            .presign_upload(
                "attachments/file",
                "application/octet-stream",
                Some(128),
                None,
            )
            .await
            .expect("presigned upload should be created");
        let url = Url::parse(&result).expect("upload URL should parse");
        let signed_headers = url
            .query_pairs()
            .find(|(key, _)| key == "X-Amz-SignedHeaders")
            .map(|(_, value)| value.into_owned());

        assert_eq!(
            signed_headers.as_deref(),
            Some("content-length;content-type;host;if-none-match")
        );
    }

    #[tokio::test]
    async fn presigned_download_uses_custom_expiration() {
        let url = storage("https://storage.example.invalid")
            .presign_download("attachments/user/item/file.enc", Some(900))
            .await
            .expect("presigned download should be created");
        let url = Url::parse(&url).expect("download URL should parse");

        assert_eq!(url.path(), "/bittery-test/attachments/user/item/file.enc");
        assert_eq!(
            url.query_pairs()
                .find(|(key, _)| key == "X-Amz-Expires")
                .map(|(_, value)| value.into_owned()),
            Some("900".to_string()),
        );
    }

    #[tokio::test]
    async fn storage_requires_config() {
        let error = unavailable_storage(None)
            .presign_download("file.txt", None)
            .await
            .expect_err("missing config should fail");
        assert!(matches!(error, StorageError::MissingConfig));
    }

    #[tokio::test]
    async fn absent_storage_selects_unavailable_adapter_with_cdn_resolution() {
        let storage = unavailable_storage(Some("https://cdn.example.invalid"));
        assert_eq!(
            storage.public_url("teams/team/image.png").as_deref(),
            Some("https://cdn.example.invalid/teams/team/image.png")
        );
        assert!(matches!(
            storage.head("anything").await,
            Err(StorageError::MissingConfig)
        ));
    }

    #[test]
    fn malformed_storage_endpoint_is_rejected() {
        let settings = StorageConfig {
            s3: Some(S3Config {
                endpoint: "not a url".to_string(),
                region: "auto".to_string(),
                bucket: "bittery-test".to_string(),
                access_key_id: "test-access-key".to_string(),
                secret_access_key: "test-secret-key".to_string(),
                is_bucket_in_host: false,
            }),
            folder: None,
            cdn_url: None,
        };
        assert!(matches!(
            object_storage_from_config(&settings),
            Err(StorageError::InvalidConfig(_))
        ));
    }

    #[tokio::test]
    async fn head_object_reads_metadata_from_storage_response() {
        let (endpoint, request) = spawn_storage_response(
            "HTTP/1.1 200 OK\r\nContent-Length: 42\r\nContent-Type: image/png\r\n\r\n",
        );

        let head = storage(&endpoint)
            .head("vaults/user/avatar.png")
            .await
            .expect("head request should succeed")
            .expect("object should exist");

        assert_eq!(head, 42);

        let request = request.join().expect("mock server should finish");
        assert!(request.starts_with("HEAD /bittery-test/vaults/user/avatar.png "));
        assert!(request
            .to_ascii_lowercase()
            .contains("authorization: aws4-hmac-sha256"));
    }

    #[tokio::test]
    async fn head_object_returns_none_for_not_found() {
        let (endpoint, _request) = spawn_storage_response("HTTP/1.1 404 Not Found\r\n\r\n");

        let head = storage(&endpoint)
            .head("missing.txt")
            .await
            .expect("not found should not be an error");

        assert!(head.is_none());
    }

    #[tokio::test]
    async fn put_object_sends_the_signed_type_and_content() {
        let (endpoint, request) = spawn_storage_response("HTTP/1.1 200 OK\r\n\r\n");

        storage(&endpoint)
            .put("vaults/vault/picture", "image/png", "picture bytes".into())
            .await
            .expect("put request should succeed");

        let request = request.join().expect("mock server should finish");
        assert!(request.starts_with("PUT /bittery-test/vaults/vault/picture "));
        assert!(request.contains("content-type: image/png\r\n"));
        assert!(request.contains("SignedHeaders=content-type;host;x-amz-content-sha256;x-amz-date"));
        assert!(request.ends_with("picture bytes"));
    }

    #[tokio::test]
    async fn delete_object_sends_signed_delete_request() {
        let (endpoint, request) = spawn_storage_response("HTTP/1.1 204 No Content\r\n\r\n");

        storage(&endpoint)
            .delete("attachments/user/item/file.enc")
            .await
            .expect("delete request should succeed");

        let request = request.join().expect("mock server should finish");
        assert!(request.starts_with("DELETE /bittery-test/attachments/user/item/file.enc "));
        assert!(request
            .to_ascii_lowercase()
            .contains("authorization: aws4-hmac-sha256"));
    }

    #[tokio::test]
    async fn delete_object_requires_definite_completion_instead_of_async_acceptance() {
        let (endpoint, request) =
            spawn_storage_response("HTTP/1.1 202 Accepted\r\nContent-Length: 0\r\n\r\n");
        let result = storage(&endpoint)
            .delete("attachments/unfinished-delete")
            .await;
        request.join().expect("mock provider should finish");
        assert!(
            result.is_err(),
            "202 acceptance cannot prove physical DELETE completion"
        );
    }

    fn spawn_storage_response(response: &'static str) -> (String, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("mock storage should bind");
        let address = listener
            .local_addr()
            .expect("mock storage address should load");
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("request should connect");
            let mut buffer = [0_u8; 8192];
            let bytes_read = stream.read(&mut buffer).expect("request should read");
            stream
                .write_all(response.as_bytes())
                .expect("response should write");
            String::from_utf8_lossy(&buffer[..bytes_read]).into_owned()
        });

        (format!("http://{address}"), handle)
    }

    use url::Url;
}
