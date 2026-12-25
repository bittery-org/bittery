//! One connection of a browser. It hears the whole state whenever something changes, and may ask for
//! five things. Core decides about each of them.

use super::{extension, frames, program};
use bittery_client_core::{
    AccountsRequest, AppColors, BiometricHardware, DesktopAppAccount, FromDesktopApp,
    HandedAccounts, Runtime, ToDesktopApp,
};
use std::{future::Future, io, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    sync::{mpsc, watch},
};

/// The native host says at once who has started it.
const GREETING: Duration = Duration::from_secs(5);
/// The extension stores the Accounts at once. Without a word from it their Sessions end again.
const TAKEN_WITHIN: Duration = Duration::from_secs(30);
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
/// something, with their finger or in the window, and does not wait for them. `ask_for_accounts` waits for
/// their answer, and ends with the connection.
pub(super) async fn serve<Asking: Future<Output = Option<HandedAccounts>>>(
    stream: impl AsyncRead + AsyncWrite + Send + 'static,
    core: &Runtime,
    mut state: watch::Receiver<State>,
    ask_to_unlock: impl Fn(bool),
    ask_for_accounts: impl Fn(Option<&'static str>, AccountsRequest) -> Asking,
) -> io::Result<()> {
    let (mut input, mut output) = tokio::io::split(stream);
    let greeting = frames::read(&mut input, frames::MOST_FROM_BROWSER);
    let greeting = tokio::time::timeout(GREETING, greeting).await??;
    let greeting = String::from_utf8(greeting).unwrap_or_default();
    let (origin, program) = greeting.split_once('\n').unwrap_or((&greeting, ""));
    if !extension::is_origin(origin) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let browser = program::name_of(program);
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
    let handed = std::sync::Mutex::new(None::<HandedAccounts>);
    let working = async {
        let mut asking = std::pin::pin!(None);
        let mut taken_by = std::pin::pin!(None);
        loop {
            let message = tokio::select! {
                message = messages.recv() => match message {
                    Some(message) => message,
                    None => return Ok(()),
                },
                (request_id, accounts) = waited(asking.as_mut()) => {
                    asking.set(None);
                    let accounts: Option<HandedAccounts> = accounts;
                    let answer = match accounts {
                        Some(accounts) => {
                            let answer = accounts.answer.clone();
                            *handed.lock().expect("handed Accounts poisoned") = Some(accounts);
                            taken_by.set(Some(tokio::time::sleep(TAKEN_WITHIN)));
                            FromDesktopApp::Accounts { answer }
                        }
                        None => FromDesktopApp::AccountsRefused { request_id },
                    };
                    if answered.send(answer).await.is_err() {
                        return Ok(());
                    }
                    continue;
                }
                () = waited(taken_by.as_mut()) => {
                    taken_by.set(None);
                    let nobody_took = handed.lock().expect("handed Accounts poisoned").take();
                    if let Some(accounts) = nobody_took {
                        core.take_back_accounts(accounts).await;
                    }
                    continue;
                }
            };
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
                            return Ok(());
                        }
                    }
                }
                ToDesktopApp::RequestAccounts { request } => {
                    let is_busy = asking.is_some()
                        || handed.lock().expect("handed Accounts poisoned").is_some();
                    let request_id = request.request_id.clone();
                    if is_busy {
                        let answer = FromDesktopApp::AccountsRefused { request_id };
                        if answered.send(answer).await.is_err() {
                            return Ok(());
                        }
                        continue;
                    }
                    let answer = ask_for_accounts(browser, request);
                    asking.set(Some(async move { (request_id, answer.await) }));
                }
                ToDesktopApp::AccountsTaken { request_id } => {
                    let mut handed = handed.lock().expect("handed Accounts poisoned");
                    handed.take_if(|accounts| accounts.answer.request_id == request_id);
                }
            }
        }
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
    let ended = tokio::select! {
        ended = reading => ended,
        ended = working => ended,
        ended = writing => ended,
    };
    let nobody_took = handed.into_inner().expect("handed Accounts poisoned");
    if let Some(accounts) = nobody_took {
        core.take_back_accounts(accounts).await;
    }
    ended
}

/// Never, as long as there is nothing to wait for.
async fn waited<Waiting: Future>(waiting: std::pin::Pin<&mut Option<Waiting>>) -> Waiting::Output {
    match waiting.as_pin_mut() {
        Some(waiting) => waiting.await,
        None => std::future::pending().await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::io::{duplex, DuplexStream};

    async fn nobody_answers(_: Option<&'static str>, _: AccountsRequest) -> Option<HandedAccounts> {
        None
    }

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
        let ask = |_| {
            asked.fetch_add(1, Ordering::SeqCst);
        };
        let serving = serve(app, &core, state, ask, nobody_answers);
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
        let serving = serve(app, &core, state, |_| {}, nobody_answers);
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
    async fn the_question_for_the_accounts_names_the_browser_and_holds_nothing_up() {
        let core = Runtime::new();
        let (told, state) = watch::channel(State::default());
        let (mut browser, app) = duplex(4096);
        let person = tokio::sync::Semaphore::new(0);
        let asked = std::sync::Mutex::new(Vec::new());
        let ask = |browser, request: AccountsRequest| {
            asked.lock().unwrap().push((browser, request.request_id));
            async {
                person.acquire().await.unwrap().forget();
                None
            }
        };
        let serving = serve(app, &core, state, |_| {}, ask);
        let talking = async {
            let program = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
            say(&mut browser, &format!("{}\n{program}", extension::origin())).await;
            hear(&mut browser).await;
            let request = |id: &str| {
                format!(
                    r#"{{"type":"requestAccounts","request":{{"requestId":"{id}","publicKey":"k","clientId":"c","userAgent":"u"}}}}"#
                )
            };
            say(&mut browser, &request("1")).await;
            // The second one hears a "no" at once, and a lock comes through as well.
            say(&mut browser, &request("2")).await;
            assert_eq!(hear(&mut browser).await["requestId"], "2");
            told.send_modify(|state| state.colors = AppColors::Dark);
            assert_eq!(hear(&mut browser).await["colors"], "dark");
            person.add_permits(1);
            let answer = hear(&mut browser).await;
            assert_eq!(answer["type"], "accountsRefused");
            assert_eq!(answer["requestId"], "1");
            drop(browser);
        };
        let (served, ()) = tokio::join!(serving, talking);
        served.unwrap_err();
        let asked = asked.into_inner().unwrap();
        assert_eq!(asked, [(Some("Google Chrome"), "1".to_owned())]);
    }

    #[tokio::test]
    async fn whoever_was_not_started_by_the_extension_hears_nothing() {
        let core = Runtime::new();
        for origin in ["", "https://example.test/", "chrome-extension://other/"] {
            let (_told, state) = watch::channel(State::default());
            let (mut browser, app) = duplex(4096);
            browser_says(&mut browser, origin).await;
            serve(
                app,
                &core,
                state,
                |_| panic!("nobody may ask"),
                nobody_answers,
            )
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
