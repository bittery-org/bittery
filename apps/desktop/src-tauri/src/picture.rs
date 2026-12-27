//! An <img> cannot reach the in-process Server or check a paired key. Core restricts these
//! requests to pictures from a known Server. No WebView headers or cookies pass through.
use crate::ask_server::PublicClient;
use bittery_client_core::TlsPin;
use bittery_client_native::{NativeHttpClient, NativeRuntime};
use std::{sync::Arc, time::Duration};
use tauri::{
    http::{Request, Response},
    Manager, UriSchemeContext, UriSchemeResponder,
};

pub(crate) fn serve(
    context: UriSchemeContext<'_, tauri::Wry>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = context.app_handle();
    let client = app
        .try_state::<PublicClient>()
        .map(|client| client.0.clone());
    let picture = app.try_state::<Arc<NativeRuntime>>().and_then(|runtime| {
        let address = picture_address(&request)?;
        runtime.core().server_picture(address)
    });
    tauri::async_runtime::spawn(async move {
        let response = match (client, picture) {
            (Some(client), Some((address, pin))) => {
                tokio::time::timeout(Duration::from_secs(10), read(&client, &address, pin))
                    .await
                    .ok()
                    .flatten()
            }
            _ => None,
        };
        responder.respond(
            response.unwrap_or_else(|| Response::builder().status(404).body(vec![]).unwrap()),
        );
    });
}

fn picture_address(request: &Request<Vec<u8>>) -> Option<String> {
    if request.method() != "GET" {
        return None;
    }
    let encoded = request.uri().path().strip_prefix('/')?;
    let address = percent_encoding::percent_decode_str(encoded)
        .decode_utf8()
        .ok()?;
    let url = bittery_client_native::exact_http_url(&address).ok()?;
    Some(url.into())
}

async fn read(
    client: &NativeHttpClient,
    address: &str,
    pin: Option<TlsPin>,
) -> Option<Response<Vec<u8>>> {
    let url = bittery_client_native::exact_http_url(address).ok()?;
    let request = client.request(reqwest::Method::GET, url);
    let mut answer = client.send_picture(request, pin).await.ok()??;
    let kind = answer.headers().get(reqwest::header::CONTENT_TYPE)?.clone();
    if answer.status() != 200 || !kind.to_str().ok()?.starts_with("image/") {
        return None;
    }
    let mut bytes = vec![];
    while let Some(part) = answer.chunk().await.ok()? {
        if bytes.len() + part.len() > 512 * 1024 {
            return None;
        }
        bytes.extend_from_slice(&part);
    }
    Response::builder()
        .header("content-type", kind)
        .header("x-content-type-options", "nosniff")
        .header("content-security-policy", "default-src 'none'; sandbox")
        .body(bytes)
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_get_with_no_url_credentials_reaches_the_picture_check() {
        let get = |address: &str| {
            let path =
                percent_encoding::utf8_percent_encode(address, percent_encoding::NON_ALPHANUMERIC);
            Request::get(format!("bittery-picture://localhost/{path}"))
                .body(vec![])
                .unwrap()
        };
        for url in [
            "http://127.0.0.1:0/cdn/vaults/one/sign.png?k=test",
            "https://home.test/favicon/example.org?k=test",
        ] {
            assert_eq!(picture_address(&get(url)).unwrap(), url);
            let mut post = get(url);
            *post.method_mut() = reqwest::Method::POST;
            assert!(picture_address(&post).is_none());
        }
        for refused in [
            "https://user@home.test/favicon/example.org",
            "file:///cdn/key",
        ] {
            assert!(picture_address(&get(refused)).is_none());
        }
    }
}
