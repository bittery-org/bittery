//! Uploads against a real S3 service. Run it with an empty bucket:
//! `BITTERY_STORAGE_ENDPOINT=… cargo test real_storage_service -- --ignored`
use super::{object_storage_from_config, ObjectStorage, PresignedUploadResult};
use crate::config::{S3Config, StorageConfig};
use sha2::{Digest, Sha256};

fn service() -> std::sync::Arc<dyn ObjectStorage> {
    let variable = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"));
    object_storage_from_config(&StorageConfig {
        s3: Some(S3Config {
            endpoint: variable("BITTERY_STORAGE_ENDPOINT"),
            region: variable("BITTERY_STORAGE_REGION"),
            bucket: variable("BITTERY_STORAGE_BUCKET"),
            access_key_id: variable("BITTERY_STORAGE_ACCESS_KEY_ID"),
            secret_access_key: variable("BITTERY_STORAGE_SECRET_ACCESS_KEY"),
        }),
        cdn_url: None,
        attachment_upload_secret: String::new(),
    })
    .unwrap()
}

async fn put(grant: &PresignedUploadResult, body: &'static [u8]) -> bool {
    let mut request = reqwest::Client::new().put(&grant.upload_url).body(body);
    for header in &grant.required_headers {
        if !header.name.eq_ignore_ascii_case("content-length") {
            request = request.header(&header.name, &header.value);
        }
    }
    request.send().await.unwrap().status().is_success()
}

#[tokio::test]
#[ignore = "needs a real S3 service"]
async fn a_real_storage_service_takes_the_announced_file_and_no_other() {
    const FILE: &[u8] = b"the encrypted file";
    const CHANGED: &[u8] = b"The encrypted file";
    let storage = service();
    let sha256 = hex::encode(Sha256::digest(FILE));
    let length = Some(FILE.len() as i64);

    for (key, announced) in [("exact", Some(sha256.as_str())), ("plain", None)] {
        let grant = storage
            .presign_upload(key, "application/octet-stream", length, announced, None)
            .await
            .unwrap();
        assert!(!put(&grant, b"short").await, "{key}: another size");
        if announced.is_some() {
            assert!(!put(&grant, CHANGED).await, "{key}: another content");
        }
        assert!(put(&grant, FILE).await, "{key}: the announced file");

        let head = storage.head(key).await.unwrap().expect("a stored file");
        assert_eq!(Some(head.size), length);
        assert_eq!(
            head.content_type.as_deref(),
            Some("application/octet-stream")
        );
        assert_eq!(head.payload_sha256.as_deref(), announced);

        storage.delete(key).await.unwrap();
        assert!(storage.head(key).await.unwrap().is_none());
    }
}
