//! The native messaging host of the browser extension.
//!
//! The extension and the app do not talk to each other until ticket 76 connects them again. Until then
//! this program asks nobody and knows nothing: whatever a browser sends, the answer is that the app is
//! not available, so the extension goes on alone. How both sides used to check each other is in Git,
//! see `planning/evolutionary-rust-runtime/issues/76-extension-cutover.md`.

mod desktop_ipc;

use desktop_ipc::{
    read_frame_bounded, write_frame, DesktopEnvelope, DesktopRequest, DesktopResponse,
    DESKTOP_PROTOCOL_VERSION,
};
use tokio::io::{AsyncRead, AsyncWrite};

/// Questions are short.
const MOST_BYTES: usize = 64 * 1024;
const NOT_AVAILABLE: &str = "The Bittery app is not available";
const DEV_EXTENSION_ID: &str = "blnkglankmihhigfnediedhhighfajei";

/// Browsers start this program with the origin of the extension, with or without a slash at its end.
fn is_known_origin(origin: &str) -> bool {
    let released = option_env!("BITTERY_EXTENSION_ID").filter(|id| !id.is_empty());
    let origin = origin.strip_suffix('/').unwrap_or(origin);
    let id = origin.strip_prefix("chrome-extension://");
    id.is_some_and(|id| id == DEV_EXTENSION_ID || Some(id) == released)
}

fn refuse(request: DesktopRequest) -> DesktopResponse {
    let error = || NOT_AVAILABLE.to_owned();
    match request {
        DesktopRequest::GetDesktopStatus => DesktopResponse::DesktopStatus {
            available: false,
            locked: true,
            unlocked_accounts: Vec::new(),
            timestamp: 0,
            autolock_timeout_ms: -1,
            theme: None,
        },
        DesktopRequest::CheckBiometricAvailable => DesktopResponse::BiometricStatus {
            available: false,
            enabled: false,
            app_running: false,
        },
        DesktopRequest::UnsubscribeDesktopEvents => {
            DesktopResponse::DesktopEventSubscription { subscribed: false }
        }
        DesktopRequest::BiometricUnlockRequest { .. } => {
            DesktopResponse::BiometricUnlockFailed { error: error() }
        }
        DesktopRequest::BiometricUnlockAllRequest { .. } => {
            DesktopResponse::BiometricUnlockAllFailed { error: error() }
        }
        DesktopRequest::TriggerDesktopUnlock => DesktopResponse::TriggerDesktopUnlockResult {
            success: false,
            error: Some(error()),
        },
        DesktopRequest::OpenDesktopApp { .. } => DesktopResponse::OpenDesktopAppResult {
            success: false,
            error: Some(error()),
        },
        _ => DesktopResponse::Error { message: error() },
    }
}

/// Answers until the browser hangs up, or sends something that is no question.
async fn serve(mut input: impl AsyncRead + Unpin, mut output: impl AsyncWrite + Unpin) {
    loop {
        let asked = read_frame_bounded(&mut input, MOST_BYTES).await;
        let Ok(asked): Result<DesktopEnvelope<DesktopRequest>, _> = asked else {
            return;
        };
        let payload = if asked.protocol_version == Some(DESKTOP_PROTOCOL_VERSION) {
            refuse(asked.payload)
        } else {
            DesktopResponse::ProtocolMismatch {
                expected_version: DESKTOP_PROTOCOL_VERSION,
                received_version: asked.protocol_version,
            }
        };
        let answer = DesktopEnvelope::current(asked.request_id, payload);
        if write_frame(&mut output, &answer).await.is_err() {
            return;
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let origin = std::env::args().nth(1).unwrap_or_default();
    if !is_known_origin(&origin) {
        std::process::exit(1);
    }
    serve(tokio::io::stdin(), tokio::io::stdout()).await;
    // A read of the standard input cannot be called back, so nobody waits for it.
    std::process::exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use desktop_ipc::read_frame;

    #[test]
    fn only_the_extension_of_bittery_is_answered() {
        assert!(is_known_origin(&format!(
            "chrome-extension://{DEV_EXTENSION_ID}/"
        )));
        for origin in [
            DEV_EXTENSION_ID.to_owned(),
            format!("https://{DEV_EXTENSION_ID}/"),
            format!("chrome-extension://{DEV_EXTENSION_ID}/unexpected"),
            format!("chrome-extension://{DEV_EXTENSION_ID}//"),
            format!("chrome-extension://{DEV_EXTENSION_ID}.attacker/"),
            "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/".to_owned(),
            "chrome-extension://".to_owned(),
            String::new(),
        ] {
            assert!(!is_known_origin(&origin), "{origin}");
        }
    }

    #[tokio::test]
    async fn every_question_is_refused_without_a_word_about_accounts() {
        let account = r#""accountId":"account-1""#;
        let unlock = r#""challenge":"c","extension_id":"e""#;
        for (question, answer) in [
            (r#""type":"PING""#.to_owned(), "ERROR"),
            (r#""type":"GET_DESKTOP_STATUS""#.into(), "DESKTOP_STATUS"),
            (r#""type":"GET_DESKTOP_ACCOUNTS""#.into(), "ERROR"),
            (
                format!(r#""type":"GET_DESKTOP_AUTH_TOKEN",{account}"#),
                "ERROR",
            ),
            (
                format!(r#""type":"GET_DESKTOP_VAULT_KEYS",{account}"#),
                "ERROR",
            ),
            (r#""type":"GET_DESKTOP_ITEMS_SNAPSHOT""#.into(), "ERROR"),
            (r#""type":"SUBSCRIBE_DESKTOP_EVENTS""#.into(), "ERROR"),
            (
                format!(r#""type":"BIOMETRIC_UNLOCK_ALL_REQUEST",{unlock}"#),
                "BIOMETRIC_UNLOCK_ALL_FAILED",
            ),
            (
                r#""type":"OPEN_DESKTOP_APP""#.into(),
                "OPEN_DESKTOP_APP_RESULT",
            ),
        ] {
            let request = serde_json::from_str(&format!("{{{question}}}")).unwrap();
            let asked = DesktopEnvelope::<DesktopRequest>::current(Some("1".into()), request);
            let mut input = Vec::new();
            write_frame(&mut input, &asked).await.unwrap();
            let mut output = Vec::new();
            serve(input.as_slice(), &mut output).await;
            let answered: serde_json::Value = read_frame(&mut output.as_slice()).await.unwrap();
            let said = answered.to_string();
            assert!(said.contains(&format!(r#""type":"{answer}""#)), "{said}");
            assert!(!said.contains("account-1"), "{said}");
        }
    }
}
