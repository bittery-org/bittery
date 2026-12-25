//! One connection of a browser. It hears the whole state whenever something changes, and may ask for
//! four things. Core decides about each of them.

use super::{extension, frames};
use bittery_client_core::{
    AppColors, BiometricHardware, DesktopAppAccount, FromDesktopApp, Runtime, ToDesktopApp,
};
use std::{io, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    sync::{mpsc, watch},
};

/// The native host says at once who has started it.
const GREETING: Duration = Duration::from_secs(5);
/// Whoever asks faster than the app answers has to wait.
const WAITING: usize = 8;

/// What every browser hears.
#[derive(Clone, Default, PartialEq)]
pub(super) struct State {
    pub accounts: Vec<DesktopAppAccount>,
    pub colors: AppColors,
    pub biometrics: Option<BiometricHardware>,
    /// The last thing that a browser hears, after somebody disconnected it.
    pub is_goodbye: bool,
}

/// Ends with the connection, or with the first message that is none. `ask_to_unlock` shows the person
/// something, with their finger or in the window, and does not wait for them.
pub(super) async fn serve(
    stream: impl AsyncRead + AsyncWrite + Send + 'static,
    core: &Runtime,
    mut state: watch::Receiver<State>,
    ask_to_unlock: impl Fn(bool),
) -> io::Result<()> {
    let (mut input, mut output) = tokio::io::split(stream);
    let greeting = frames::read(&mut input, frames::MOST_FROM_BROWSER);
    let origin = tokio::time::timeout(GREETING, greeting).await??;
    if !std::str::from_utf8(&origin).is_ok_and(extension::is_origin) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    // A message that was read halfway must not get lost, so somebody else reads.
    let (heard, mut messages) = mpsc::channel(WAITING);
    let reading = async move {
        loop {
            let message = frames::read(&mut input, frames::MOST_FROM_BROWSER).await?;
            let message: ToDesktopApp = serde_json::from_slice(&message)?;
            if heard.send(message).await.is_err() {
                return Ok(());
            }
        }
    };
    // Core may have to wait for its storage. A lock that it has told meanwhile does not wait for that.
    let (answered, mut answers) = mpsc::channel(WAITING);
    let working = async move {
        while let Some(message) = messages.recv().await {
            match message {
                ToDesktopApp::AskToUnlock { with_biometrics } => ask_to_unlock(with_biometrics),
                ToDesktopApp::Lock => {
                    if let Err(error) = core.lock_everything().await {
                        eprintln!("[browsers] locking failed: {:?}", error.code);
                    }
                }
                ToDesktopApp::NoteUse => {
                    let _ = core.note_use_in_extension().await;
                }
                ToDesktopApp::RequestUnlockKey { request } => {
                    // The state says why there is no answer.
                    let answer = core.seal_unlock_key(extension::EXTENSION, &request).await;
                    if let Ok(answer) = answer {
                        let answer = FromDesktopApp::UnlockKey { answer };
                        if answered.send(answer).await.is_err() {
                            break;
                        }
                    }
                }
            }
        }
        Ok(())
    };
    let writing = async move {
        state.mark_changed();
        loop {
            let message = tokio::select! {
                // First, so that a lock never waits behind an answer.
                biased;
                changed = state.changed() => {
                    changed.map_err(|_| io::ErrorKind::ConnectionAborted)?;
                    let State { mut accounts, colors, biometrics, is_goodbye } =
                        state.borrow_and_update().clone();
                    // Without an Account in the app the extension keeps nothing for it.
                    if is_goodbye {
                        accounts.clear();
                    }
                    let last = FromDesktopApp::State { accounts, colors, biometrics };
                    if is_goodbye {
                        return frames::write(&mut output, &serde_json::to_vec(&last)?).await;
                    }
                    last
                }
                Some(answer) = answers.recv() => answer,
            };
            frames::write(&mut output, &serde_json::to_vec(&message)?).await?;
        }
    };
    tokio::select! {
        ended = reading => ended,
        ended = working => ended,
        ended = writing => ended,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::io::{duplex, DuplexStream};

    async fn say(browser: &mut DuplexStream, message: &str) {
        frames::write(browser, message.as_bytes()).await.unwrap();
    }

    async fn hear(browser: &mut DuplexStream) -> serde_json::Value {
        let message = frames::read(browser, frames::MOST_FROM_APP).await.unwrap();
        serde_json::from_slice(&message).unwrap()
    }

    #[tokio::test]
    async fn a_browser_hears_the_whole_state_at_once_and_after_every_change() {
        let core = Runtime::new();
        let (told, state) = watch::channel(State::default());
        let (mut browser, app) = duplex(4096);
        let asked = AtomicUsize::new(0);
        let serving = serve(app, &core, state, |_| {
            asked.fetch_add(1, Ordering::SeqCst);
        });
        let talking = async {
            say(&mut browser, &extension::origin()).await;
            let state = hear(&mut browser).await;
            assert_eq!(state["type"], "state");
            assert_eq!(state["colors"], "system");

            told.send_modify(|state| state.colors = AppColors::Dark);
            assert_eq!(hear(&mut browser).await["colors"], "dark");

            // Nobody has this Account here, and so nothing is answered.
            say(
                &mut browser,
                r#"{"type":"requestUnlockKey","request":{"requestId":"1","serverUrl":"s","userId":"u","publicKey":"k"}}"#,
            )
            .await;
            say(
                &mut browser,
                r#"{"type":"askToUnlock","withBiometrics":true}"#,
            )
            .await;
            while asked.load(Ordering::SeqCst) == 0 {
                tokio::task::yield_now().await;
            }
            // The first message that is none ends it.
            say(&mut browser, r#"{"type":"unlockEverything"}"#).await;
            frames::read(&mut browser, 100).await.unwrap_err();
        };
        let (served, ()) = tokio::join!(serving, talking);
        served.unwrap_err();
    }

    #[tokio::test]
    async fn a_browser_that_is_disconnected_hears_that_there_is_no_account_any_more() {
        let core = Runtime::new();
        let account = DesktopAppAccount {
            server_url: "https://vault.example.test".into(),
            user_id: "user-1".into(),
            is_open: true,
        };
        let (told, state) = watch::channel(State {
            accounts: vec![account],
            ..State::default()
        });
        let (mut browser, app) = duplex(4096);
        let serving = serve(app, &core, state, |_| {});
        let talking = async {
            say(&mut browser, &extension::origin()).await;
            assert_eq!(hear(&mut browser).await["accounts"][0]["isOpen"], true);
            told.send_modify(|state| state.is_goodbye = true);
            let last = hear(&mut browser).await;
            assert_eq!(last["accounts"], serde_json::json!([]));
            frames::read(&mut browser, 100).await.unwrap_err();
        };
        let (served, ()) = tokio::join!(serving, talking);
        served.unwrap();
    }

    #[tokio::test]
    async fn whoever_was_not_started_by_the_extension_hears_nothing() {
        let core = Runtime::new();
        for origin in ["", "https://example.test/", "chrome-extension://other/"] {
            let (_told, state) = watch::channel(State::default());
            let (mut browser, app) = duplex(4096);
            browser_says(&mut browser, origin).await;
            serve(app, &core, state, |_| panic!("nobody may ask"))
                .await
                .unwrap_err();
            frames::read(&mut browser, 100).await.unwrap_err();
        }
    }

    async fn browser_says(browser: &mut DuplexStream, origin: &str) {
        use tokio::io::AsyncWriteExt;
        let length = u32::try_from(origin.len()).unwrap();
        browser.write_all(&length.to_ne_bytes()).await.unwrap();
        browser.write_all(origin.as_bytes()).await.unwrap();
    }
}
