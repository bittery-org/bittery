use std::time::Duration;

use hmac::{Hmac, KeyInit, Mac};
use rand::random;
use reqwest::{
    header::{CONTENT_LENGTH, CONTENT_TYPE, HOST},
    Method,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use url::Url;

type HmacSha256 = Hmac<Sha256>;

#[derive(Default)]
struct PresignUploadBinding<'a> {
    content_type: Option<&'a str>,
    content_length: Option<i64>,
    payload_sha256: Option<&'a str>,
    checksum_sha256: Option<&'a str>,
}

const AWS_ALGORITHM: &str = "AWS4-HMAC-SHA256";
const S3_SERVICE: &str = "s3";
const UNSIGNED_PAYLOAD: &str = "UNSIGNED-PAYLOAD";

#[derive(Clone)]
pub struct S3StorageConfig {
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    pub access_key_id: String,
    pub secret_access_key: String,
}

#[async_trait::async_trait]
pub trait ObjectStorage: Send + Sync {
    async fn presign_upload(
        &self,
        key: &str,
        content_type: &str,
        content_length: Option<i64>,
        payload_sha256: Option<&str>,
        expires_in_seconds: Option<u64>,
    ) -> Result<PresignedUploadResult, StorageError>;
    async fn presign_exact_upload(
        &self,
        key: &str,
        content_type: &str,
        content_length: i64,
        payload_sha256: &str,
        expires_in_seconds: Option<u64>,
    ) -> Result<PresignedUploadResult, StorageError> {
        self.presign_upload(
            key,
            content_type,
            Some(content_length),
            Some(payload_sha256),
            expires_in_seconds,
        )
        .await
    }
    async fn presign_download(
        &self,
        key: &str,
        expires_in_seconds: Option<u64>,
    ) -> Result<String, StorageError>;
    async fn head(&self, key: &str) -> Result<Option<StorageObjectHead>, StorageError>;
    /// Success proves this invocation's physical deletion completed. Accepted asynchronous work,
    /// lost responses and cancellation are not completion; callers must conserve that uncertainty.
    async fn delete(&self, key: &str) -> Result<(), StorageError>;
    fn public_url(&self, key: &str) -> Option<String>;
}

pub struct S3CompatibleStorage {
    config: S3StorageConfig,
    cdn_url: Option<String>,
    client: reqwest::Client,
}

impl S3CompatibleStorage {
    pub fn new(config: S3StorageConfig, cdn_url: Option<String>) -> Result<Self, StorageError> {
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
    match &settings.s3 {
        Some(config) => Ok(std::sync::Arc::new(S3CompatibleStorage::new(
            S3StorageConfig {
                endpoint: config.endpoint.clone(),
                region: config.region.clone(),
                bucket: config.bucket.clone(),
                access_key_id: config.access_key_id.clone(),
                secret_access_key: config.secret_access_key.clone(),
            },
            settings.cdn_url.clone(),
        )?)),
        None => Ok(std::sync::Arc::new(UnavailableObjectStorage::new(
            settings.cdn_url.clone(),
        ))),
    }
}

fn normalize_cdn_url(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().trim_end_matches('/').to_string())
        .filter(|value| !value.is_empty())
}

fn resolve_public_url(cdn_url: Option<&str>, key: &str) -> Option<String> {
    let key = key.trim().trim_start_matches('/');
    if key.is_empty() || !(key.starts_with("teams/") || key.starts_with("vaults/")) {
        return None;
    }
    Some(format!("{}/{key}", cdn_url?))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresignedUploadResult {
    pub key: String,
    pub upload_url: String,
    pub public_url: Option<String>,
    /// Headers whose exact values were included in the upload signature (excluding Host).
    pub required_headers: Vec<PresignedUploadHeader>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresignedUploadHeader {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageObjectHead {
    pub size: i64,
    pub content_type: Option<String>,
    /// Provider-reported SHA-256 of the exact uploaded bytes, normalized to lowercase hex.
    pub payload_sha256: Option<String>,
}

pub fn create_team_image_key(team_id: &str, file_name: &str) -> String {
    let safe_name = sanitize_file_name(file_name);
    format!("teams/{team_id}/{:016x}-{safe_name}", random::<u64>())
}

/// Where one User uploads images for one Vault. No other key becomes that Vault's image.
pub fn vault_image_prefix(user_id: &str, vault_id: &str) -> String {
    format!("vaults/{user_id}/{vault_id}/")
}

pub fn create_vault_image_key(user_id: &str, vault_id: &str, file_name: &str) -> String {
    let safe_name = sanitize_file_name(file_name);
    format!(
        "{}{:016x}-{safe_name}",
        vault_image_prefix(user_id, vault_id),
        random::<u64>()
    )
}

async fn create_presigned_upload(
    storage: &S3CompatibleStorage,
    key: &str,
    content_type: &str,
    content_length: Option<i64>,
    payload_sha256: Option<&str>,
    expires_in_seconds: Option<u64>,
) -> Result<PresignedUploadResult, StorageError> {
    let config = &storage.config;
    let upload_url = presigned_url(
        config,
        "PUT",
        key,
        PresignUploadBinding {
            content_type: Some(content_type),
            content_length,
            payload_sha256,
            checksum_sha256: None,
        },
        Duration::from_secs(expires_in_seconds.unwrap_or(300)),
    )?;

    Ok(PresignedUploadResult {
        key: key.to_string(),
        upload_url,
        public_url: storage.public_url(key),
        required_headers: {
            let mut headers = vec![PresignedUploadHeader {
                name: "Content-Type".to_owned(),
                value: content_type.to_owned(),
            }];
            if let Some(content_length) = content_length {
                headers.push(PresignedUploadHeader {
                    name: "Content-Length".to_owned(),
                    value: content_length.to_string(),
                });
            }
            if let Some(payload_sha256) = payload_sha256 {
                headers.push(PresignedUploadHeader {
                    name: "x-amz-content-sha256".to_owned(),
                    value: payload_sha256.to_owned(),
                });
            }
            headers
        },
    })
}

async fn create_exact_presigned_upload(
    storage: &S3CompatibleStorage,
    key: &str,
    content_type: &str,
    content_length: i64,
    payload_sha256: &str,
    expires_in_seconds: Option<u64>,
) -> Result<PresignedUploadResult, StorageError> {
    let upload_url = presigned_url(
        &storage.config,
        "PUT",
        key,
        PresignUploadBinding {
            content_type: Some(content_type),
            content_length: Some(content_length),
            payload_sha256: Some(payload_sha256),
            checksum_sha256: Some(payload_sha256),
        },
        Duration::from_secs(expires_in_seconds.unwrap_or(300)),
    )?;
    Ok(PresignedUploadResult {
        key: key.to_owned(),
        upload_url,
        public_url: storage.public_url(key),
        required_headers: exact_upload_headers(content_type, content_length, payload_sha256)?,
    })
}

fn exact_upload_headers(
    content_type: &str,
    content_length: i64,
    payload_sha256: &str,
) -> Result<Vec<PresignedUploadHeader>, StorageError> {
    use base64::Engine as _;
    let checksum = hex::decode(payload_sha256)
        .map_err(|error| StorageError::InvalidConfig(error.to_string()))?;
    if checksum.len() != 32 {
        return Err(StorageError::InvalidConfig(
            "exact upload SHA-256 must contain 32 bytes".to_owned(),
        ));
    }
    Ok(vec![
        PresignedUploadHeader {
            name: "Content-Length".to_owned(),
            value: content_length.to_string(),
        },
        PresignedUploadHeader {
            name: "Content-Type".to_owned(),
            value: content_type.to_owned(),
        },
        PresignedUploadHeader {
            name: "x-amz-content-sha256".to_owned(),
            value: payload_sha256.to_owned(),
        },
        PresignedUploadHeader {
            name: "x-amz-checksum-sha256".to_owned(),
            value: base64::engine::general_purpose::STANDARD.encode(checksum),
        },
    ])
}

async fn delete_object(storage: &S3CompatibleStorage, key: &str) -> Result<(), StorageError> {
    let config = &storage.config;
    let response = signed_request(&storage.client, config, Method::DELETE, key, false)?
        .send()
        .await
        .map_err(|error| StorageError::DeleteObject(error.to_string()))?;
    if response.status() != reqwest::StatusCode::NO_CONTENT {
        return Err(StorageError::DeleteObject(format!(
            "storage returned {}",
            response.status()
        )));
    }

    Ok(())
}

async fn create_presigned_download(
    storage: &S3CompatibleStorage,
    key: &str,
    expires_in_seconds: Option<u64>,
) -> Result<String, StorageError> {
    let config = &storage.config;
    presigned_url(
        config,
        "GET",
        key,
        PresignUploadBinding::default(),
        Duration::from_secs(expires_in_seconds.unwrap_or(300)),
    )
}

async fn head_object(
    storage: &S3CompatibleStorage,
    key: &str,
) -> Result<Option<StorageObjectHead>, StorageError> {
    let config = &storage.config;
    let response = signed_request(&storage.client, config, Method::HEAD, key, true)?
        .send()
        .await
        .map_err(|error| StorageError::HeadObject(error.to_string()))?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !response.status().is_success() {
        return Err(StorageError::HeadObject(format!(
            "storage returned {}",
            response.status()
        )));
    }

    let size = response
        .headers()
        .get(CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or_default();
    let content_type = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(ToOwned::to_owned);

    let payload_sha256 = response
        .headers()
        .get("x-amz-checksum-sha256")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| {
            use base64::Engine as _;
            base64::engine::general_purpose::STANDARD.decode(value).ok()
        })
        .filter(|value| value.len() == 32)
        .map(hex::encode);

    Ok(Some(StorageObjectHead {
        size,
        content_type,
        payload_sha256,
    }))
}

fn object_url(config: &S3StorageConfig, key: &str) -> Result<Url, StorageError> {
    let mut url = Url::parse(config.endpoint.trim())
        .map_err(|error| StorageError::InvalidConfig(error.to_string()))?;
    {
        let mut segments = url.path_segments_mut().map_err(|_| {
            StorageError::InvalidConfig("storage endpoint cannot be a base URL".into())
        })?;
        segments.pop_if_empty();
        segments.push(config.bucket.trim_matches('/'));
        for segment in key.trim_start_matches('/').split('/') {
            segments.push(segment);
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
    config: &S3StorageConfig,
    method: &str,
    key: &str,
    binding: PresignUploadBinding<'_>,
    expires_in: Duration,
) -> Result<String, StorageError> {
    let mut url = object_url(config, key)?;
    let amz_date = amz_date(OffsetDateTime::now_utc());
    let date = amz_date[..8].to_owned();
    let scope = credential_scope(&date, &config.region);

    let mut headers = vec![("host".to_string(), host_header(&url)?)];
    if let Some(content_type) = binding.content_type {
        headers.push(("content-type".to_string(), content_type.to_string()));
    }
    if let Some(content_length) = binding.content_length {
        headers.push(("content-length".to_string(), content_length.to_string()));
    }
    if let Some(payload_sha256) = binding.payload_sha256 {
        headers.push((
            "x-amz-content-sha256".to_string(),
            payload_sha256.to_string(),
        ));
    }
    if let Some(checksum_sha256) = binding.checksum_sha256 {
        use base64::Engine as _;
        let checksum = hex::decode(checksum_sha256)
            .map_err(|error| StorageError::InvalidConfig(error.to_string()))?;
        if checksum.len() != 32 {
            return Err(StorageError::InvalidConfig(
                "exact upload SHA-256 must contain 32 bytes".to_owned(),
            ));
        }
        headers.push((
            "x-amz-checksum-sha256".to_owned(),
            base64::engine::general_purpose::STANDARD.encode(checksum),
        ));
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
        binding.payload_sha256.unwrap_or(UNSIGNED_PAYLOAD),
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
    config: &S3StorageConfig,
    method: Method,
    key: &str,
    checksum_mode: bool,
) -> Result<reqwest::RequestBuilder, StorageError> {
    let url = object_url(config, key)?;
    let amz_date = amz_date(OffsetDateTime::now_utc());
    let date = amz_date[..8].to_owned();
    let scope = credential_scope(&date, &config.region);
    let payload_hash = hex::encode(Sha256::digest([]));
    let mut headers = vec![
        ("host".to_string(), host_header(&url)?),
        ("x-amz-content-sha256".to_string(), payload_hash.clone()),
        ("x-amz-date".to_string(), amz_date.clone()),
    ];
    if checksum_mode {
        headers.push(("x-amz-checksum-mode".to_owned(), "ENABLED".to_owned()));
        headers.sort_by(|left, right| left.0.cmp(&right.0));
    }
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

    let request = client
        .request(method, url)
        .header(HOST, host_header(&object_url(config, key)?)?)
        .header("x-amz-content-sha256", payload_hash)
        .header("x-amz-date", amz_date)
        .header("Authorization", authorization);
    Ok(if checksum_mode {
        request.header("x-amz-checksum-mode", "ENABLED")
    } else {
        request
    })
}

#[async_trait::async_trait]
impl ObjectStorage for S3CompatibleStorage {
    async fn presign_upload(
        &self,
        key: &str,
        content_type: &str,
        content_length: Option<i64>,
        payload_sha256: Option<&str>,
        expires_in_seconds: Option<u64>,
    ) -> Result<PresignedUploadResult, StorageError> {
        create_presigned_upload(
            self,
            key,
            content_type,
            content_length,
            payload_sha256,
            expires_in_seconds,
        )
        .await
    }
    async fn presign_exact_upload(
        &self,
        key: &str,
        content_type: &str,
        content_length: i64,
        payload_sha256: &str,
        expires_in_seconds: Option<u64>,
    ) -> Result<PresignedUploadResult, StorageError> {
        create_exact_presigned_upload(
            self,
            key,
            content_type,
            content_length,
            payload_sha256,
            expires_in_seconds,
        )
        .await
    }
    async fn presign_download(
        &self,
        key: &str,
        expires_in_seconds: Option<u64>,
    ) -> Result<String, StorageError> {
        create_presigned_download(self, key, expires_in_seconds).await
    }
    async fn head(&self, key: &str) -> Result<Option<StorageObjectHead>, StorageError> {
        head_object(self, key).await
    }
    async fn delete(&self, key: &str) -> Result<(), StorageError> {
        delete_object(self, key).await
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
        _payload_sha256: Option<&str>,
        _expires_in_seconds: Option<u64>,
    ) -> Result<PresignedUploadResult, StorageError> {
        Err(StorageError::MissingConfig)
    }
    async fn presign_download(
        &self,
        _key: &str,
        _expires_in_seconds: Option<u64>,
    ) -> Result<String, StorageError> {
        Err(StorageError::MissingConfig)
    }
    async fn head(&self, _key: &str) -> Result<Option<StorageObjectHead>, StorageError> {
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

pub(crate) fn sanitize_file_name(file_name: &str) -> String {
    let trimmed = file_name.trim();
    let base = if trimmed.is_empty() { "image" } else { trimmed };
    let safe: String = base
        .chars()
        .map(|character| match character {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '.' | '_' | '-' => character,
            _ => '_',
        })
        .take(120)
        .collect();
    if safe.is_empty() {
        "image".to_string()
    } else {
        safe
    }
}

#[derive(Debug, Clone)]
pub enum StorageError {
    MissingConfig,
    MissingAttachmentUploadSecret,
    InvalidConfig(String),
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
			Self::MissingAttachmentUploadSecret => write!(
				f,
				"Missing attachment upload signing secret. Set BITTERY_ATTACHMENT_UPLOAD_SECRET or JWT_SECRET.",
			),
            Self::InvalidConfig(error) => write!(f, "invalid storage config: {error}"),
            Self::DeleteObject(error) => write!(f, "failed to delete storage object: {error}"),
            Self::HeadObject(error) => write!(f, "failed to inspect storage object: {error}"),
        }
    }
}

impl std::error::Error for StorageError {}

#[cfg(test)]
mod tests {
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
    };

    use super::{
        amz_date, canonical_request, create_team_image_key, create_vault_image_key,
        object_storage_from_config, ObjectStorage, StorageError, UnavailableObjectStorage,
        UNSIGNED_PAYLOAD,
    };
    use crate::config::{S3Config, StorageConfig};

    const ATTACHMENT_TEST_SECRET: &str = "attachment-test-secret";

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
            }),
            cdn_url: None,
            attachment_upload_secret: ATTACHMENT_TEST_SECRET.to_string(),
        })
        .expect("storage configuration should be valid")
    }

    fn unavailable_storage(cdn_url: Option<&str>) -> std::sync::Arc<dyn ObjectStorage> {
        object_storage_from_config(&StorageConfig {
            s3: None,
            cdn_url: cdn_url.map(str::to_string),
            attachment_upload_secret: ATTACHMENT_TEST_SECRET.to_string(),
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

    #[test]
    fn create_vault_image_key_keeps_vault_prefix() {
        let key = create_vault_image_key("user_123", "vault_456", "avatar.png");
        assert!(key.starts_with("vaults/user_123/vault_456/"));
        assert!(key.ends_with("avatar.png"));
    }

    #[test]
    fn create_team_image_key_keeps_team_prefix() {
        let key = create_team_image_key("team_123", "avatar file.png");
        assert!(key.starts_with("teams/team_123/"));
        assert!(key.ends_with("avatar_file.png"));
    }

    #[tokio::test]
    async fn presigned_upload_uses_path_style_bucket_and_signed_content_type() {
        let result = storage("https://storage.example.invalid")
            .presign_upload(
                "vaults/user_123/avatar file.png",
                "image/png",
                None,
                None,
                None,
            )
            .await
            .expect("presigned upload should be created");
        let url = Url::parse(&result.upload_url).expect("upload URL should parse");
        let params = url.query_pairs().collect::<Vec<_>>();

        assert_eq!(
            url.path(),
            "/bittery-test/vaults/user_123/avatar%20file.png"
        );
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
            Some("content-type;host"),
        );
        assert!(params.iter().any(|(key, _)| key == "X-Amz-Signature"));
    }

    #[tokio::test]
    async fn presigned_upload_binds_the_ciphertext_payload_sha256() {
        let digest = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let result = storage("https://storage.example.invalid")
            .presign_upload(
                "attachments/staging/ciphertext",
                "application/octet-stream",
                Some(128),
                Some(digest),
                Some(300),
            )
            .await
            .expect("hash-bound presigned upload should be created");
        let url = Url::parse(&result.upload_url).expect("upload URL should parse");
        let signed_headers = url
            .query_pairs()
            .find(|(key, _)| key == "X-Amz-SignedHeaders")
            .map(|(_, value)| value.into_owned());

        assert_eq!(
            signed_headers.as_deref(),
            Some("content-length;content-type;host;x-amz-content-sha256")
        );
        let headers = vec![
            ("content-length".to_string(), "128".to_string()),
            (
                "content-type".to_string(),
                "application/octet-stream".to_string(),
            ),
            ("host".to_string(), "storage.example.invalid".to_string()),
            ("x-amz-content-sha256".to_string(), digest.to_string()),
        ];
        let canonical = canonical_request(
            "PUT",
            "/bittery-test/attachments/staging/ciphertext",
            "query",
            &headers,
            signed_headers.as_deref().unwrap(),
            digest,
        );
        assert!(canonical.ends_with(digest));
        assert!(!canonical.contains(UNSIGNED_PAYLOAD));
    }

    #[tokio::test]
    async fn exact_presigned_upload_binds_provider_checksum_for_later_head_confirmation() {
        let digest = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let result = storage("https://storage.example.invalid")
            .presign_exact_upload(
                "vaults/user_123/vault_456/create/operation-aaaaaaaa",
                "image/png",
                2_097_152,
                digest,
                Some(300),
            )
            .await
            .expect("exact upload should be created");
        let url = Url::parse(&result.upload_url).expect("upload URL should parse");
        let signed_headers = url
            .query_pairs()
            .find(|(key, _)| key == "X-Amz-SignedHeaders")
            .map(|(_, value)| value.into_owned());

        assert_eq!(
            signed_headers.as_deref(),
            Some("content-length;content-type;host;x-amz-checksum-sha256;x-amz-content-sha256")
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
            }),
            cdn_url: None,
            attachment_upload_secret: ATTACHMENT_TEST_SECRET.to_string(),
        };
        assert!(matches!(
            object_storage_from_config(&settings),
            Err(StorageError::InvalidConfig(_))
        ));
    }

    #[tokio::test]
    async fn head_object_reads_metadata_from_storage_response() {
        let (endpoint, request) = spawn_storage_response(
            "HTTP/1.1 200 OK\r\nContent-Length: 42\r\nContent-Type: image/png\r\nx-amz-checksum-sha256: qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqo=\r\n\r\n",
        );

        let head = storage(&endpoint)
            .head("vaults/user/avatar.png")
            .await
            .expect("head request should succeed")
            .expect("object should exist");

        assert_eq!(head.size, 42);
        assert_eq!(head.content_type.as_deref(), Some("image/png"));
        assert_eq!(
            head.payload_sha256.as_deref(),
            Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
        );

        let request = request.join().expect("mock server should finish");
        assert!(request.starts_with("HEAD /bittery-test/vaults/user/avatar.png "));
        assert!(request
            .to_ascii_lowercase()
            .contains("authorization: aws4-hmac-sha256"));
        assert!(request
            .to_ascii_lowercase()
            .contains("x-amz-checksum-mode: enabled"));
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
