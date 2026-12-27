use std::fs;

use axum::{
    body::{to_bytes, Body},
    http::{HeaderMap, Method, Request, StatusCode},
    Router,
};
use tower::ServiceExt;

use super::around;
use crate::{config::Config, create_app, data_folder::tests::TestFolder, AppState, EdgeHttpConfig};

/// As the build of the Web app leaves it.
fn built() -> TestFolder {
    let folder = TestFolder::new();
    let files = folder.path().join("files");
    fs::create_dir_all(files.join("assets")).unwrap();
    for (name, text) in [
        ("index.html", "<html>the page"),
        ("robots.txt", "robots"),
        ("assets/app-1a2b.js", "the script"),
        ("assets/app-1a2b.js.gz", "the compressed script"),
    ] {
        fs::write(files.join(name), text).unwrap();
    }
    fs::write(folder.path().join("secret.txt"), "beside the files").unwrap();
    fs::write(
        folder.path().join("headers.json"),
        r#"{"Content-Security-Policy":"default-src 'self'; connect-src 'self' https://leaks.example","X-Frame-Options":"DENY"}"#,
    )
    .unwrap();
    folder
}

fn server(folder: &TestFolder, settings: &[(&str, &str)]) -> Router {
    let path = folder.path().to_str().unwrap();
    let settings = [settings, &[("BITTERY_WEB_DIR", path)]].concat();
    let config = Config::for_test_with(&settings);
    let app = create_app(AppState::database_free_test(), EdgeHttpConfig::default());
    around(app, &config).unwrap()
}

async fn ask(
    server: &Router,
    method: Method,
    path: &str,
    headers: &[(&str, &str)],
) -> (StatusCode, HeaderMap, String) {
    let mut request = Request::builder().method(method).uri(path);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let request = request.body(Body::empty()).unwrap();
    let response = server.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let body = to_bytes(body, usize::MAX).await.unwrap();
    let text = String::from_utf8_lossy(&body).into_owned();
    (parts.status, parts.headers, text)
}

async fn get(server: &Router, path: &str) -> (StatusCode, HeaderMap, String) {
    ask(server, Method::GET, path, &[]).await
}

#[tokio::test]
async fn the_web_app_answers_for_everything_that_is_not_of_the_server() {
    let folder = built();
    let server = server(&folder, &[]);
    for page in ["/", "/open", "/vaults/x/items/y", "/index.html", "/apis"] {
        let (status, headers, body) = get(&server, page).await;
        assert_eq!(
            (status, &*body),
            (StatusCode::OK, "<html>the page"),
            "{page}"
        );
        assert_eq!(headers["content-type"], "text/html", "{page}");
        assert_eq!(headers["cache-control"], "no-cache", "{page}");
        assert_eq!(headers["x-frame-options"], "DENY", "{page}");
        let policy = headers["content-security-policy"].to_str().unwrap();
        assert!(policy.contains("default-src 'self'"), "{page}");
    }
    assert_eq!(get(&server, "/robots.txt").await.2, "robots");

    // The door of the Server stays in front of what is behind it.
    for closed in ["/api", "/api/v1/vaults", "/cdn/vaults/x/y", "/files/x"] {
        let (status, _, body) = get(&server, closed).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{closed}");
        assert!(body.contains("SERVER_CLOSED"), "{closed}");
    }
    assert_eq!(get(&server, "/healthz").await.2, r#"{"status":"ok"}"#);
}

#[tokio::test]
async fn nothing_beside_its_files_comes_out() {
    let folder = built();
    let server = server(&folder, &[]);
    for path in [
        "/../secret.txt",
        "/assets/../../secret.txt",
        "/%2e%2e/secret.txt",
        "/..%2fsecret.txt",
        "//secret.txt",
        "/headers.json",
    ] {
        let (_, headers, body) = get(&server, path).await;
        assert!(
            !body.contains("beside") && !body.contains("connect-src"),
            "{path}"
        );
        assert!(headers.contains_key("content-security-policy"), "{path}");
    }
    let (status, ..) = ask(&server, Method::POST, "/", &[]).await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn a_script_with_a_hash_is_kept_and_a_missing_one_is_no_page() {
    let folder = built();
    let server = server(&folder, &[]);
    let (status, headers, body) = get(&server, "/assets/app-1a2b.js").await;
    assert_eq!((status, &*body), (StatusCode::OK, "the script"));
    assert_eq!(headers["content-type"], "text/javascript");
    let kept = "public, max-age=31536000, immutable";
    assert_eq!(headers["cache-control"], kept);
    assert!(headers.contains_key("content-security-policy"));

    let gzip = [("accept-encoding", "gzip, br")];
    let (_, headers, body) = ask(&server, Method::GET, "/assets/app-1a2b.js", &gzip).await;
    assert_eq!(body, "the compressed script");
    assert_eq!(headers["content-encoding"], "gzip");
    assert_eq!(headers["content-type"], "text/javascript");

    let (status, headers, _) = get(&server, "/assets/app-0000.js").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(headers["cache-control"], "no-cache");
}

/// After a step back to an older release the page in the browser is newer than the one of the Server.
#[tokio::test]
async fn a_newer_page_in_the_browser_does_not_count_as_the_current_one() {
    let folder = built();
    let server = server(&folder, &[]);
    let later = [("if-modified-since", "Fri, 01 Jan 2100 00:00:00 GMT")];
    let (status, headers, body) = ask(&server, Method::GET, "/", &later).await;
    assert_eq!((status, &*body), (StatusCode::OK, "<html>the page"));
    assert!(!headers.contains_key("last-modified"));
}

#[tokio::test]
async fn the_page_may_connect_to_the_storage_service_and_insists_on_https_if_it_has_it() {
    let folder = built();
    let (_, headers, _) = get(&server(&folder, &[]), "/").await;
    assert_eq!(headers["strict-transport-security"], "max-age=31536000");

    let settings = [
        ("WEB_APP_URL", "http://localhost:3000"),
        ("BITTERY_STORAGE_ENDPOINT", "https://s3.example.com/path"),
        ("BITTERY_STORAGE_BUCKET", "bittery"),
        ("BITTERY_STORAGE_ACCESS_KEY_ID", "x"),
        ("BITTERY_STORAGE_SECRET_ACCESS_KEY", "x"),
        ("BITTERY_STORAGE_URL_STYLE", "virtual"),
    ];
    let (_, headers, _) = get(&server(&folder, &settings), "/").await;
    assert!(!headers.contains_key("strict-transport-security"));
    let policy = headers["content-security-policy"].to_str().unwrap();
    assert!(
        policy.contains("connect-src 'self' https://bittery.s3.example.com https://leaks.example"),
        "{policy}"
    );
}

#[test]
fn a_web_app_without_its_headers_stops_the_start() {
    let folder = built();
    let path = folder.path().to_str().unwrap();
    let config = Config::for_test_with(&[("BITTERY_WEB_DIR", path)]);
    for headers in [None, Some("{}"), Some(r#"{"X-Frame-Options":"DENY"}"#)] {
        let file = folder.path().join("headers.json");
        match headers {
            None => fs::remove_file(file).unwrap(),
            Some(text) => fs::write(file, text).unwrap(),
        }
        assert!(around(Router::new(), &config).is_err(), "{headers:?}");
    }
}
