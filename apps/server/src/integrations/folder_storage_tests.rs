//! Files go through the whole Server here, sent by somebody who has only the signed address.
use std::sync::Arc;

use axum::{
    body::{to_bytes, Body, Bytes},
    http::{HeaderMap, Method, Request, StatusCode},
    response::Response,
    Router,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use tower::ServiceExt;

use super::{described, FolderStorage, ObjectStorage, FILES_PATH};
use crate::{
    config::FolderConfig,
    create_app,
    data_folder::{tests::TestFolder, DataFolder},
    test_support::TEST_DOOR_KEY,
    AppState, EdgeHttpConfig,
};

const KEY: &str = "attachments/user_1/item-1/file";
const FILE: &[u8] = b"the encrypted file";
const TYPE: &str = "application/octet-stream";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nthe rest of a picture";

fn storage(folder: &DataFolder) -> Arc<FolderStorage> {
    Arc::new(FolderStorage::open(&FolderConfig {
        folder: folder.clone(),
        address: "https://bittery.test/".to_owned(),
        secret: "secret".to_owned(),
    }))
}

fn server(storage: &Arc<FolderStorage>) -> Router {
    let state = AppState::database_free_test().with_object_storage(storage.clone());
    create_app(state, EdgeHttpConfig::default())
}

async fn send(
    server: &Router,
    method: Method,
    address: &str,
    headers: &[(&str, &str)],
    body: Body,
) -> Response {
    let path = address.strip_prefix("https://bittery.test").unwrap();
    let mut request = Request::builder().method(method).uri(path);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let request = request.body(body).unwrap();
    server.clone().oneshot(request).await.unwrap()
}

async fn put(server: &Router, address: &str, kind: &str, length: &str, body: Body) -> StatusCode {
    let headers = [("content-type", kind), ("content-length", length)];
    send(server, Method::PUT, address, &headers, body)
        .await
        .status()
}

async fn upload_address(storage: &FolderStorage) -> String {
    let size = Some(FILE.len() as i64);
    storage.presign_upload(KEY, TYPE, size, None).await.unwrap()
}

fn unfinished(folder: &DataFolder) -> usize {
    std::fs::read_dir(folder.unfinished()).unwrap().count()
}

#[tokio::test]
async fn a_file_goes_up_and_comes_back_with_nothing_but_its_address() {
    let folder = TestFolder::ready();
    let storage = storage(&folder);
    let server = server(&storage);
    assert_eq!(storage.head(KEY).await.unwrap(), None);

    let address = upload_address(&storage).await;
    let length = FILE.len().to_string();
    let answer = put(&server, &address, TYPE, &length, FILE.into()).await;
    assert_eq!(answer, StatusCode::OK);
    assert_eq!(storage.head(KEY).await.unwrap(), Some(FILE.len() as i64));

    let address = storage.presign_download(KEY, None).await.unwrap();
    let response = send(&server, Method::GET, &address, &[], Body::empty()).await;
    assert_eq!(response.status(), StatusCode::OK);
    // It is a file from somebody else on the address of the Web app.
    let headers = response.headers();
    assert_eq!(headers["content-type"], TYPE);
    assert_eq!(headers["content-disposition"], "attachment");
    assert_eq!(headers["x-content-type-options"], "nosniff");
    assert_eq!(
        headers["content-security-policy"],
        "sandbox; default-src 'none'"
    );
    assert_eq!(headers["cache-control"], "private, no-store");
    assert_eq!(headers["access-control-allow-origin"], "*");
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    assert_eq!(body, FILE);

    storage.delete(KEY).await.unwrap();
    // The cleanup may repeat what it has done.
    storage.delete(KEY).await.unwrap();
    assert_eq!(storage.head(KEY).await.unwrap(), None);
    let response = send(&server, Method::GET, &address, &[], Body::empty()).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn an_address_is_good_for_exactly_one_request() {
    let folder = TestFolder::ready();
    let storage = storage(&folder);
    let server = server(&storage);
    let address = upload_address(&storage).await;
    let length = FILE.len().to_string();
    let other_file = address.replace("/file?", "/other?");
    let later = address.replace("ends=", "ends=9");
    let unsigned = address.split('?').next().unwrap();

    for (what, address, kind, length) in [
        ("another type", &*address, "text/html", &*length),
        ("more", &address, TYPE, "1000000"),
        ("less", &address, TYPE, "1"),
        ("another file", &other_file, TYPE, &length),
        ("a later end", &later, TYPE, &length),
        ("no signature", unsigned, TYPE, &length),
    ] {
        let answer = put(&server, address, kind, length, FILE.into()).await;
        assert_eq!(answer, StatusCode::FORBIDDEN, "{what}");
    }
    let secret = [("bittery-door", TEST_DOOR_KEY)];
    for method in [Method::GET, Method::HEAD, Method::DELETE] {
        for headers in [&[][..], &secret] {
            let answer = send(&server, method.clone(), &address, headers, Body::empty()).await;
            assert!(!answer.status().is_success(), "{method}");
        }
    }
    // Whoever knows the address of the Server still has no address of a file.
    let response = send(&server, Method::GET, unsigned, &secret, Body::empty()).await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(storage.head(KEY).await.unwrap(), None);

    // The signature of a Server with another secret.
    let mut stranger = FolderStorage::open(&FolderConfig {
        folder: (*folder).clone(),
        address: "https://bittery.test".to_owned(),
        secret: "another".to_owned(),
    });
    let foreign = upload_address(&stranger).await;
    let answer = put(&server, &foreign, TYPE, &length, FILE.into()).await;
    assert_eq!(answer, StatusCode::FORBIDDEN);
    stranger.signing_key = storage.signing_key.clone();
    assert_eq!(
        put(
            &server,
            &upload_address(&stranger).await,
            TYPE,
            &length,
            FILE.into()
        )
        .await,
        StatusCode::OK
    );
}

#[tokio::test]
async fn an_address_ends() {
    let folder = TestFolder::ready();
    let storage = storage(&folder);
    let mut headers = HeaderMap::new();
    headers.insert("content-type", TYPE.parse().unwrap());
    headers.insert("content-length", "18".parse().unwrap());
    let now = OffsetDateTime::now_utc().unix_timestamp();
    for (ends_at, is_open) in [(now - 1, false), (now + 60, true)] {
        let signature = storage.signature(&Method::PUT, KEY, &described(TYPE, 18), ends_at);
        let query = format!("ends={ends_at}&signature={signature}");
        let path = format!("{FILES_PATH}{KEY}");
        let until = storage.signed_until(&Method::PUT, &path, Some(&query), &headers);
        assert_eq!(until.is_some(), is_open);
    }
}

#[tokio::test]
async fn half_a_file_never_counts() {
    let folder = TestFolder::ready();
    let storage = storage(&folder);
    let server = server(&storage);
    let address = upload_address(&storage).await;
    let length = FILE.len().to_string();

    let breaks_off = Body::from_stream(async_stream::stream! {
        yield Ok(Bytes::from_static(b"the encrypted "));
        yield Err(std::io::Error::other("the connection is gone"));
    });
    for (what, body) in [
        ("too short", Body::from("the")),
        ("too long", Body::from("the encrypted file and more")),
        ("broken off", breaks_off),
    ] {
        let answer = put(&server, &address, TYPE, &length, body).await;
        assert_eq!(answer, StatusCode::BAD_REQUEST, "{what}");
    }

    let checksum = |bytes: &[u8]| STANDARD.encode(Sha256::digest(bytes));
    for (sent, expected) in [
        (checksum(b"another file"), StatusCode::BAD_REQUEST),
        (checksum(FILE), StatusCode::OK),
    ] {
        assert_eq!(unfinished(&folder), 0);
        assert_eq!(storage.head(KEY).await.unwrap(), None);
        let headers = [
            ("content-type", TYPE),
            ("content-length", &length),
            ("x-amz-checksum-sha256", &sent),
        ];
        let response = send(&server, Method::PUT, &address, &headers, FILE.into()).await;
        assert_eq!(response.status(), expected);
    }
}

/// Each address takes room for one file.
#[tokio::test]
async fn one_file_is_sent_only_once_at_a_time() {
    let folder = TestFolder::ready();
    let storage = storage(&folder);
    let server = server(&storage);
    let address = upload_address(&storage).await;
    let length = FILE.len().to_string();

    let (first_part, goes_on) = tokio::sync::oneshot::channel();
    let slow = Body::from_stream(async_stream::stream! {
        yield Ok::<_, std::io::Error>(Bytes::from_static(b"the encrypted "));
        goes_on.await.unwrap();
        yield Ok(Bytes::from_static(b"file"));
    });
    let first = put(&server, &address, TYPE, &length, slow);
    let second = async {
        while unfinished(&folder) == 0 {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        let answer = put(&server, &address, TYPE, &length, FILE.into()).await;
        first_part.send(()).unwrap();
        answer
    };
    let answers = tokio::join!(first, second);
    assert_eq!(answers, (StatusCode::OK, StatusCode::CONFLICT));
    assert_eq!(unfinished(&folder), 0);
    let again = put(&server, &address, TYPE, &length, FILE.into()).await;
    assert_eq!(again, StatusCode::PRECONDITION_FAILED);
}

/// The address still holds after the file was registered, and after its person was removed.
#[tokio::test]
async fn a_stored_file_is_never_replaced() {
    let folder = TestFolder::ready();
    let storage = storage(&folder);
    let server = server(&storage);
    let address = upload_address(&storage).await;
    let length = FILE.len().to_string();
    let first = put(&server, &address, TYPE, &length, FILE.into()).await;
    assert_eq!(first, StatusCode::OK);
    let other = vec![b'x'; FILE.len()];
    let second = put(&server, &address, TYPE, &length, other.into()).await;
    assert_eq!(second, StatusCode::PRECONDITION_FAILED);
    assert_eq!(storage.read(KEY).await.unwrap().unwrap(), FILE);
}

/// Somebody who sends one byte an hour must not keep a place for ever.
#[tokio::test]
async fn an_upload_ends_with_its_address() {
    let folder = TestFolder::ready();
    let storage = storage(&folder);
    let mut headers = HeaderMap::new();
    headers.insert("content-length", "18".parse().unwrap());
    let never = Body::from_stream(async_stream::stream! {
        yield Ok::<_, std::io::Error>(Bytes::from_static(b"the"));
        std::future::pending::<()>().await;
    });
    let soon = OffsetDateTime::now_utc() + time::Duration::milliseconds(50);
    let path = format!("{FILES_PATH}{KEY}");
    let received = storage.receive(&path, &headers, never, soon);
    let received = tokio::time::timeout(std::time::Duration::from_secs(10), received);
    assert!(received.await.expect("it has an end").is_err());
    assert_eq!(unfinished(&folder), 0);
}

#[tokio::test]
async fn no_name_leads_out_of_the_folder() {
    let folder = TestFolder::ready();
    let storage = storage(&folder);
    for name in [
        "../secrets.env",
        "vaults/../../secrets.env",
        "vaults/./x",
        "/etc/passwd",
        "vaults//x",
        "vaults/x/",
        "vaults/%2e%2e/x",
        "vaults\\..\\x",
        "vaults/.hidden",
        "vaults/a\nb",
        "",
    ] {
        assert!(
            storage.presign_download(name, None).await.is_err(),
            "{name}"
        );
        assert!(
            storage.put(name, TYPE, FILE.into()).await.is_err(),
            "{name}"
        );
        assert!(storage.head(name).await.is_err(), "{name}");
        assert!(storage.delete(name).await.is_err(), "{name}");
        assert!(storage.read(name).await.unwrap().is_none(), "{name}");
        let path = format!("{FILES_PATH}{name}");
        assert!(storage.stored(&path).is_none(), "{name}");
    }
}

#[tokio::test]
async fn a_picture_is_shown_as_what_it_is() {
    let folder = TestFolder::ready();
    let storage = storage(&folder);
    let server = server(&storage);
    let secret = [("bittery-door", TEST_DOOR_KEY)];
    let picture = "vaults/vault_1/picture";
    storage.put(picture, "image/png", PNG.into()).await.unwrap();
    let address = storage.public_url(picture).unwrap();
    assert_eq!(address, "https://bittery.test/cdn/vaults/vault_1/picture");

    let response = send(&server, Method::GET, &address, &secret, Body::empty()).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["content-type"], "image/png");
    assert_eq!(response.headers()["x-content-type-options"], "nosniff");
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    assert_eq!(body, PNG);

    storage
        .put("vaults/vault_1/page", "image/png", "<html>".into())
        .await
        .unwrap();
    for missing in ["page", "nothing"] {
        let address = address.replace("picture", missing);
        let response = send(&server, Method::GET, &address, &secret, Body::empty()).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{missing}");
    }
}

#[tokio::test]
async fn nothing_is_deleted_while_a_backup_reads_the_files() {
    let folder = TestFolder::ready();
    let storage = storage(&folder);
    storage.put(KEY, TYPE, FILE.into()).await.unwrap();

    let backup = folder.work_alone().unwrap();
    assert!(storage.delete(KEY).await.is_err());
    assert_eq!(storage.head(KEY).await.unwrap(), Some(FILE.len() as i64));

    drop(backup);
    storage.delete(KEY).await.unwrap();
    assert_eq!(storage.head(KEY).await.unwrap(), None);
}

#[tokio::test]
async fn closing_a_connection_during_upload_removes_the_partial_file() {
    let folder = TestFolder::ready();
    let storage = storage(&folder);
    let server = server(&storage);
    let address = upload_address(&storage).await;
    let length = FILE.len().to_string();
    let partial = Body::from_stream(async_stream::stream! {
        yield Ok::<_, std::io::Error>(Bytes::from_static(b"the encrypted "));
        std::future::pending::<()>().await;
    });
    let written = async {
        while !std::fs::read_dir(folder.unfinished())
            .unwrap()
            .any(|entry| entry.unwrap().metadata().unwrap().len() > 0)
        {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    };
    // Off drops the in-flight service future, without sending an error frame.
    tokio::select! {
        _ = put(&server, &address, TYPE, &length, partial) => panic!("the upload should still be pending"),
        result = tokio::time::timeout(std::time::Duration::from_secs(5),written) => result.unwrap(),
    }
    assert_eq!(unfinished(&folder), 0);
    assert_eq!(storage.head(KEY).await.unwrap(), None);
    assert_eq!(
        put(&server, &address, TYPE, &length, FILE.into()).await,
        StatusCode::OK
    );
}
