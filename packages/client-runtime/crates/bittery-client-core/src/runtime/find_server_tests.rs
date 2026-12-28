//! Whether a Bittery is at the address that somebody typed.
use super::operation_fixtures::*;
use super::*;
use crate::{http_transport::SerializedHttpExecutor, protocol::ServerSearch};
use async_trait::async_trait;
use serde_json::{json, Value};

/// One computer that answers every request in the same way.
struct Computer {
    answer: Value,
    asked: Mutex<Vec<String>>,
}

#[async_trait]
impl SerializedHttpExecutor for Computer {
    async fn invoke(&self, request: Zeroizing<String>) -> Result<String, RuntimeError> {
        let request: Value = serde_json::from_str(&request).unwrap();
        let url = request["url"].as_str().unwrap().to_owned();
        self.asked.lock().unwrap().push(url);
        Ok(self.answer.to_string())
    }
    fn cancel(&self, _: &str) {}
}

fn json_answer(body: &Value) -> Value {
    completed(200, serde_json::to_vec(body).unwrap())
}

pub(super) fn metadata() -> Value {
    metadata_with(&[])
}

pub(super) fn metadata_with(capabilities: &[&str]) -> Value {
    json!({
        "serverRelease": "1.0.0",
        "api": {"preferredMajor": 1, "supportedMajors": [1]},
        "capabilities": capabilities,
        "limits": {
            "bulkImportBytes": "1",
            "bulkImportItems": 1,
            "encryptedVaultKeyBytes": "1",
            "itemCiphertextBytes": "1",
        },
    })
}

async fn ask(answer: Value, request: RuntimeRequest) -> (RuntimeResponse, Vec<String>) {
    let seed = seeded_with_share_item(false).await;
    let computer = Arc::new(Computer {
        answer,
        asked: Mutex::default(),
    });
    let runtime = Runtime::with_test_dispatch_environment(
        seed.replica,
        seed.platform,
        computer.clone(),
        auth_config(),
        seed.clock,
        seed.timer,
    );
    let answer = runtime.request(request, RequestCancellation::new()).await;
    let asked = computer.asked.lock().unwrap().clone();
    (answer.unwrap(), asked)
}

fn found_without_mail(server_url: String) -> ServerSearch {
    ServerSearch::Found {
        server_url,
        sends_mail: false,
    }
}

async fn find(answer: Value, address: &str, confirmed: bool) -> (ServerSearch, Vec<String>) {
    let request = RuntimeRequest::FindServer {
        address: address.into(),
        insecure_transport_confirmed: confirmed,
    };
    match ask(answer, request).await {
        (RuntimeResponse::ServerSearched { answer }, asked) => (answer, asked),
        (other, _) => panic!("expected a search, got {other:?}"),
    }
}

#[tokio::test]
async fn a_bittery_is_found_under_what_people_type() {
    let (found, asked) = find(json_answer(&metadata()), " bittery.brandt.example/ ", false).await;
    let server_url = "https://bittery.brandt.example".to_owned();
    assert_eq!(found, found_without_mail(server_url));
    assert_eq!(
        asked,
        [
            "https://bittery.brandt.example/api/meta",
            "https://bittery.brandt.example/api/v1/auth/registration-status"
        ]
    );
}

#[tokio::test]
async fn a_server_says_whether_it_sends_mail() {
    let answer = json_answer(&metadata_with(&["attachments", "mail"]));
    let (found, _) = find(answer, "bittery.brandt.example", false).await;
    let ServerSearch::Found { sends_mail, .. } = found else {
        panic!("it is there")
    };
    assert!(sends_mail);
}

#[tokio::test]
async fn nobody_is_asked_without_encryption_before_the_person_agrees() {
    let address = "http://nas.brandt.example";
    let (found, asked) = find(json_answer(&metadata()), address, false).await;
    assert_eq!((found, asked.len()), (ServerSearch::NotEncrypted, 0));
    let (found, asked) = find(json_answer(&metadata()), address, true).await;
    let server_url = address.to_owned();
    assert_eq!((found, asked.len()), (found_without_mail(server_url), 2));
}

/// The page says whether the part behind the `#` is missing or a wrong one.
#[tokio::test]
async fn a_closed_server_is_a_bittery_that_wants_its_whole_address() {
    let closed = json!({
        "code": "SERVER_CLOSED", "status": 403, "title": "", "detail": "", "instance": "",
        "requestId": "", "retryable": false, "type": "",
    });
    let closed = json!({
        "type": "completed", "status": 403,
        "headers": [{ "name": "content-type", "value": "application/problem+json" }],
        "body": serde_json::to_vec(&closed).unwrap(),
    });
    for (address, has_secret) in [
        ("bittery.brandt.example", false),
        ("bittery.brandt.example/open#k7qm-x2pd", false),
        ("bittery.brandt.example/open#k7qm-x2pd-9rtw-h4vz-c3nb", true),
    ] {
        let (found, asked) = find(closed.clone(), address, false).await;
        assert_eq!(found, ServerSearch::Closed { has_secret }, "{address}");
        assert!(asked.iter().all(|url| !url.contains("k7qm")));
    }
}

#[tokio::test]
async fn what_is_found_opens_with_the_secret_that_was_typed() {
    let address = "bittery.brandt.example/open#K7QMX2PD9RTWH4VZC3NB/invitation";
    let (found, asked) = find(json_answer(&metadata()), address, false).await;
    let server_url = "https://bittery.brandt.example/open#k7qm-x2pd-9rtw-h4vz-c3nb".to_owned();
    assert_eq!(found, found_without_mail(server_url));
    assert!(asked.iter().all(|url| !url.contains('#')));
}

#[tokio::test]
async fn something_else_and_silence_are_told_apart() {
    let blog = json_answer(&json!({"name": "a blog"}));
    for (answer, address, expected) in [
        (blog.clone(), "blog.example", ServerSearch::NoBittery),
        (blog, "not an address", ServerSearch::NoBittery),
        (
            json!({"type": "networkFailure"}),
            "bittery.brandt.example",
            ServerSearch::Silent,
        ),
    ] {
        assert_eq!(find(answer, address, false).await.0, expected, "{address}");
    }
}

#[tokio::test]
async fn the_server_says_how_the_secret_key_begins() {
    let request = RuntimeRequest::ReadSecretKeyHint {
        server_url: "https://bittery.brandt.example".into(),
        email: "Lena@Brandt.example ".into(),
        insecure_transport_confirmed: false,
    };
    let answer = json_answer(&json!({"exists": true, "secretKeyHint": "A3-ABCDEF"}));
    let (answer, _) = ask(answer, request).await;
    let RuntimeResponse::SecretKeyHintRead { hint } = answer else {
        panic!("expected a hint, got {answer:?}")
    };
    assert_eq!(hint.as_deref(), Some("A3-ABCDEF"));
}
