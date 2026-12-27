//! An <img> cannot reach the in-process Server. Only GETs for its stored Vault and Team
//! pictures pass here, with the picture key supplied by Core and no other headers or credentials.
use crate::ask_server::PublicClient;
use bittery_client_core::LOCAL_ORIGIN;
use bittery_client_native::NativeHttpClient;
use tauri::{
    http::{Request, Response},
    Manager, UriSchemeContext, UriSchemeResponder,
};

pub(crate) fn serve(
    context: UriSchemeContext<'_, tauri::Wry>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let client = context
        .app_handle()
        .try_state::<PublicClient>()
        .map(|client| client.0.clone());
    tauri::async_runtime::spawn(async move {
        let response = match client {
            Some(client) => read(&client, request).await,
            None => None,
        };
        responder.respond(
            response.unwrap_or_else(|| Response::builder().status(404).body(vec![]).unwrap()),
        );
    });
}

fn picture_url(request: &Request<Vec<u8>>) -> Option<reqwest::Url> {
    if request.method() != "GET" {
        return None;
    }
    let encoded = request.uri().path().strip_prefix('/')?;
    let address = percent_encoding::percent_decode_str(encoded)
        .decode_utf8()
        .ok()?;
    let url = bittery_client_native::exact_http_url(&address).ok()?;
    (url.origin().ascii_serialization() == LOCAL_ORIGIN && url.path().starts_with("/cdn/"))
        .then_some(url)
}

async fn read(client: &NativeHttpClient, request: Request<Vec<u8>>) -> Option<Response<Vec<u8>>> {
    let url = picture_url(&request)?;
    let request = client.request(reqwest::Method::GET, url);
    let answer = client.send(request).await?;
    if !answer.status().is_success() {
        return None;
    }
    let mut response = Response::builder();
    *response.headers_mut()? = answer.headers().clone();
    response.body(answer.bytes().await.ok()?.to_vec()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_picture_inside_this_app_can_be_read() {
        let get = |address: &str| {
            let path =
                percent_encoding::utf8_percent_encode(address, percent_encoding::NON_ALPHANUMERIC);
            Request::get(format!("bittery-picture://localhost/{path}"))
                .body(vec![])
                .unwrap()
        };
        let url = "http://127.0.0.1:0/cdn/vaults/one/sign.png?k=test";
        assert_eq!(picture_url(&get(url)).unwrap().as_str(), url);
        for refused in [
            "http://127.0.0.1:4000/cdn/vaults/one/sign.png",
            "https://example.test/cdn/vaults/one/sign.png",
            "http://127.0.0.1:0/cdn/../api/meta",
            "http://127.0.0.1:0/files/one",
        ] {
            assert!(picture_url(&get(refused)).is_none());
        }
        let mut post = get(url);
        *post.method_mut() = reqwest::Method::POST;
        assert!(picture_url(&post).is_none());
    }
}
