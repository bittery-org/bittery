//! Uploads against a real S3 service. Run it with an empty bucket:
//! `BITTERY_STORAGE_ENDPOINT=… cargo test real_storage_service -- --ignored`
//! With `BITTERY_STORAGE_URL_STYLE=virtual` the bucket is a subdomain. MinIO needs `MINIO_DOMAIN` for it.
use super::{object_storage_from_config, ObjectStorage, PresignedUploadResult};
use crate::config::{S3Config, StorageConfig};

fn service() -> std::sync::Arc<dyn ObjectStorage> {
    let variable = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"));
    object_storage_from_config(&StorageConfig {
        s3: Some(S3Config {
            endpoint: variable("BITTERY_STORAGE_ENDPOINT"),
            region: variable("BITTERY_STORAGE_REGION"),
            bucket: variable("BITTERY_STORAGE_BUCKET"),
            access_key_id: variable("BITTERY_STORAGE_ACCESS_KEY_ID"),
            secret_access_key: variable("BITTERY_STORAGE_SECRET_ACCESS_KEY"),
            is_bucket_in_host: std::env::var("BITTERY_STORAGE_URL_STYLE")
                .is_ok_and(|style| style == "virtual"),
        }),
        cdn_url: None,
        attachment_upload_secret: String::new(),
    })
    .unwrap()
}

async fn put(grant: &PresignedUploadResult, body: &'static [u8]) -> bool {
    let request = reqwest::Client::new()
        .put(&grant.upload_url)
        .header("Content-Type", "application/octet-stream")
        .body(body);
    request.send().await.unwrap().status().is_success()
}

#[tokio::test]
#[ignore = "needs a real S3 service"]
async fn a_real_storage_service_takes_a_file_of_the_announced_size_only() {
    const FILE: &[u8] = b"the encrypted file";
    let storage = service();
    let length = Some(FILE.len() as i64);
    let grant = storage
        .presign_upload("file", "application/octet-stream", length, None)
        .await
        .unwrap();
    assert!(!put(&grant, b"short").await);
    assert!(put(&grant, FILE).await);

    let head = storage.head("file").await.unwrap().expect("a stored file");
    assert_eq!(Some(head.size), length);
    assert_eq!(
        head.content_type.as_deref(),
        Some("application/octet-stream")
    );

    storage.delete("file").await.unwrap();
    assert!(storage.head("file").await.unwrap().is_none());
}
