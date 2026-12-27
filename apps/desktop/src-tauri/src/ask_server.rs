//! What a page asks a Server before anybody has signed in to it. The Server does not know the address
//! of a page inside an app, so it would not let the page read the answer. Only these questions get
//! through, they carry nothing that belongs to an Account, and everything else goes through Core.

use crate::tauri_api::{AskServerArgs, ServerAnswer};
use bittery_client_core::{Runtime, RuntimeErrorCode, ServerAddress, TlsPin};
use bittery_client_native::{exact_http_url, NativeHttpClient, NativeRuntime};
use std::{sync::Arc, time::Duration};
use tauri::State;

const QUESTIONS: [(&str, &str); 4] = [
    ("GET", "/api/meta"),
    ("GET", "/api/v1/auth/registration-status"),
    ("POST", "/api/v1/auth/email-checks"),
    ("POST", "/api/v1/auth/recovery-verifications"),
];
/// The answers are a few lines long.
const MOST_BYTES: usize = 64 * 1024;
const TIME: Duration = Duration::from_secs(30);

pub(crate) struct PublicClient(pub(crate) NativeHttpClient);

impl PublicClient {
    #[cfg(test)]
    fn new() -> Result<Self, String> {
        let client = NativeHttpClient::new().map_err(|error| error.message)?;
        Ok(Self(client))
    }

    pub(crate) async fn ask(&self, args: AskServerArgs) -> Result<ServerAnswer, String> {
        let question = QUESTIONS
            .iter()
            .find(|(method, path)| *method == args.method && *path == args.path);
        let (method, path) = question.ok_or("This is no public question")?;
        // The rules of Core: plain HTTP to another computer needs the yes of the person.
        let server = ServerAddress::parse(&args.server_url, args.insecure_transport_confirmed)
            .map_err(|_| "This is no address of a Server")?;
        let url = format!("{}{path}", server.url.as_str().trim_end_matches('/'));
        let url = exact_http_url(&url).map_err(|_| "This is no address of a Server")?;
        let mut request = match *method {
            "POST" => self
                .0
                .request(reqwest::Method::POST, url)
                .body(args.body.unwrap_or_default()),
            _ => self.0.request(reqwest::Method::GET, url),
        };
        for (name, value) in [
            ("accept", "application/json"),
            ("content-type", "application/json"),
            ("bittery-client-platform", "desktop"),
            ("bittery-client-version", env!("CARGO_PKG_VERSION")),
        ] {
            request = request.header(name, value);
        }
        if let Some((name, secret)) = server.header().filter(|_| !args.as_stranger) {
            request = request.header(name, &*secret);
        }
        let answer = tokio::time::timeout(TIME, read(&self.0, request, server.tls_pin())).await;
        answer.map_err(|_| "The Server took too long")?
    }
}

async fn read(
    client: &NativeHttpClient,
    request: reqwest::RequestBuilder,
    pin: Option<TlsPin>,
) -> Result<ServerAnswer, String> {
    let unreachable = |_| "The Server could not be reached";
    let mut response = client
        .send(request, pin)
        .await
        .map_err(|error| match error.code {
            RuntimeErrorCode::ServerKeyMismatch => "SERVER_KEY_MISMATCH",
            _ => "The Server could not be reached",
        })?
        .ok_or("The Server could not be reached")?;
    let content_type = response.headers().get(reqwest::header::CONTENT_TYPE);
    let content_type = content_type.and_then(|value| value.to_str().ok());
    let content_type = content_type.unwrap_or_default().to_owned();
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(unreachable)? {
        if body.len() + chunk.len() > MOST_BYTES {
            return Err("The answer is too long".into());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(ServerAnswer {
        status: response.status().as_u16(),
        content_type,
        body: String::from_utf8(body).map_err(|_| "The answer is no text")?,
    })
}

/// Takes its arguments as one, because there are more than a function should have.
#[tauri::command]
pub(crate) async fn ask_server(
    client: State<'_, PublicClient>,
    runtime: State<'_, Arc<NativeRuntime>>,
    question: AskServerArgs,
) -> Result<ServerAnswer, String> {
    let server_url = public_address(runtime.core(), &question.server_url)?;
    client
        .ask(AskServerArgs {
            server_url,
            ..question
        })
        .await
}

// A page of an Account knows only the first half of the address. Core has the other one.
fn public_address(core: &Runtime, address: &str) -> Result<String, &'static str> {
    core.setup_address(address)
        .map_err(|error| match error.code {
            RuntimeErrorCode::ServerKeyMismatch => "SERVER_KEY_MISMATCH",
            _ => "This is no address of a Server",
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    #[test]
    fn an_invalid_address_is_not_a_changed_key() {
        let core = Runtime::new();
        assert_eq!(
            public_address(&core, "file:///etc/passwd").unwrap_err(),
            "This is no address of a Server"
        );
    }

    fn question(server_url: &str, method: &str, path: &str) -> AskServerArgs {
        AskServerArgs {
            server_url: server_url.into(),
            as_stranger: false,
            insecure_transport_confirmed: false,
            method: method.into(),
            path: path.into(),
            body: None,
        }
    }

    /// A Server that answers once, and says what it was asked.
    async fn server(answer: String) -> (String, tokio::task::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let asked = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut read = vec![0; 4096];
            let length = socket.read(&mut read).await.unwrap();
            // Whoever refuses a long answer hangs up in the middle of it.
            let _ = socket.write_all(answer.as_bytes()).await;
            String::from_utf8_lossy(&read[..length]).into_owned()
        });
        (url, asked)
    }

    fn json(body: &str) -> String {
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    #[tokio::test]
    async fn a_public_question_reaches_the_server_below_its_path() {
        let (url, asked) = server(json("{}")).await;
        let client = PublicClient::new().unwrap();
        let answer = client
            .ask(question(&format!("{url}/bittery/"), "GET", "/api/meta"))
            .await
            .unwrap();
        assert_eq!((answer.status, answer.body.as_str()), (200, "{}"));
        let asked = asked.await.unwrap();
        assert!(asked.starts_with("GET /bittery/api/meta "), "{asked}");
        assert!(!asked.to_lowercase().contains("authorization"), "{asked}");
    }

    #[tokio::test]
    async fn the_secret_goes_along_in_its_header_and_a_stranger_has_none() {
        const SECRET: &str = "k7qm-x2pd-9rtw-h4vz-c3nb";
        for as_stranger in [false, true] {
            let (url, asked) = server(json("{}")).await;
            let client = PublicClient::new().unwrap();
            let address = format!("{url}/open#{SECRET}");
            let args = AskServerArgs {
                as_stranger,
                ..question(&address, "GET", "/api/meta")
            };
            client.ask(args).await.unwrap();
            let asked = asked.await.unwrap().to_lowercase();
            assert!(asked.starts_with("get /api/meta "), "{asked}");
            let header = format!("bittery-door: {SECRET}\r\n");
            assert_eq!(asked.contains(&header), !as_stranger, "{asked}");
            assert_eq!(asked.contains(SECRET), !as_stranger, "{asked}");
        }
    }

    #[tokio::test]
    async fn everything_else_is_refused_before_anybody_is_asked() {
        let client = PublicClient::new().unwrap();
        for (server_url, method, path) in [
            ("http://127.0.0.1:1", "GET", "/api/v1/users/me"),
            ("http://127.0.0.1:1", "DELETE", "/api/meta"),
            ("http://127.0.0.1:1", "GET", "/api/meta/../v1/users/me"),
            ("http://127.0.0.1:1", "GET", "/api/meta?x=1"),
            ("file:///etc/passwd", "GET", "/api/meta"),
            ("https://name:word@bittery.example", "GET", "/api/meta"),
            ("http://bittery.example", "GET", "/api/meta"),
        ] {
            let refused = client.ask(question(server_url, method, path)).await;
            let reason = refused.err().unwrap();
            assert!(reason.starts_with("This is no"), "{path}: {reason}");
        }
    }

    #[tokio::test]
    async fn an_answer_that_is_too_long_ends_and_a_redirect_leads_nowhere() {
        let client = PublicClient::new().unwrap();
        let (url, _asked) = server(json(&"x".repeat(MOST_BYTES + 1))).await;
        let long = client.ask(question(&url, "GET", "/api/meta")).await;
        assert_eq!(long.err().unwrap(), "The answer is too long");

        let elsewhere =
            "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: 0\r\n\r\n";
        let (url, _asked) = server(elsewhere.into()).await;
        let answer = client.ask(question(&url, "GET", "/api/meta")).await;
        assert_eq!(answer.unwrap().status, 302);
    }
}
