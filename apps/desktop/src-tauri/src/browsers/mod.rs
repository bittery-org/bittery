//! The connection to the browser extension (ADR 0004). The browser starts the native host, which meets
//! the app at `endpoint`. The app then says which Accounts are open, and hands the key of an open one
//! over as Core has sealed it.
//!
//! While it is switched off, no browser has an entry and nothing listens.

#[cfg(test)]
mod acceptance;
mod endpoint;
mod entries;
mod extension;
mod frames;
mod link;
mod peer;
mod place;
mod program;
mod question;

use crate::tauri_api::{AnswerBrowserArgs, BrowserLink, BrowserQuestion, BrowserRefusal};
use bittery_client_core::{
    AccountAccessState, AccountId, AccountsRequest, AppColors, BiometricFailure, BiometricHardware,
    DesktopAppAccount, HandedAccounts, ObservationHandle, ObservationRequest, ObservationSink,
    PersonProof, RequestCancellation, Runtime, RuntimeErrorCode, RuntimeProjection, RuntimeRequest,
    RuntimeResponse,
};
use link::State;
use question::{Questions, Refused, What};
use std::{
    future::Future,
    io,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::{async_runtime::JoinHandle, AppHandle, Emitter, Manager};
use tokio::{sync::watch, task::JoinSet};

/// Several browsers and profiles. Nobody has more.
const MOST_CONNECTIONS: usize = 8;
/// After a connection that failed, so that nobody keeps the app busy.
const PAUSE: Duration = Duration::from_millis(200);
/// For the last word to every browser.
const GOODBYE: Duration = Duration::from_secs(2);
/// Tells the page to look for a question of a browser, or that there is none any more.
const ASKS: &str = "browser-asks";
/// Lies in the folder of the app while the person has switched the connection off.
const OFF: &str = "browsers-off";

pub(crate) struct Browsers<R: tauri::Runtime> {
    app: AppHandle<R>,
    core: Arc<Runtime>,
    state: watch::Sender<State>,
    locked: Arc<Locked>,
    /// What the prompt of the system says, in the language of the page.
    prompt_message: Mutex<Option<String>>,
    /// The person sees one question at a time.
    asking: tokio::sync::Mutex<()>,
    /// Which browser wants the Accounts.
    questions: Questions,
    listening: Mutex<Option<JoinHandle<()>>>,
    _observation: Arc<ObservationHandle>,
}

/// The Accounts that wait for an unlock, from the last thing the Runtime said.
#[derive(Default)]
struct Locked {
    accounts: Mutex<Vec<AccountId>>,
    changed: tokio::sync::Notify,
}

impl ObservationSink for Locked {
    fn publish(&self, projection: RuntimeProjection) {
        let RuntimeProjection::RuntimeStatus(status) = projection else {
            return;
        };
        let accounts = status.accounts.into_iter();
        let locked = accounts.filter(|account| account.access == AccountAccessState::Locked);
        let locked = locked.map(|account| account.account_id).collect();
        *self.accounts.lock().expect("locked Accounts poisoned") = locked;
        self.changed.notify_one();
    }

    fn retract(&self) {}
}

impl<R: tauri::Runtime> Browsers<R> {
    pub(crate) fn start(app: &AppHandle<R>, core: Arc<Runtime>) -> Result<Arc<Self>, String> {
        let locked = Arc::new(Locked::default());
        let request = ObservationRequest::RuntimeStatus { account_id: None };
        let observation = core.observe(request, locked.clone());
        let browsers = Arc::new(Self {
            app: app.clone(),
            core,
            state: watch::Sender::default(),
            locked,
            prompt_message: Mutex::default(),
            asking: tokio::sync::Mutex::default(),
            questions: Questions::default(),
            listening: Mutex::default(),
            _observation: observation.map_err(|error| error.message)?,
        });
        // Before anybody listens: a state without its Accounts would mean that the app has none.
        let accounts = browsers.core.accounts_for_extension();
        let accounts = accounts.ok_or("the Runtime has ended")?;
        browsers
            .state
            .send_modify(|state| state.accounts = accounts);
        tauri::async_runtime::spawn(browsers.clone().follow_core());
        if browsers.is_on() {
            browsers.listen();
        }
        Ok(browsers)
    }

    /// For the settings. Whoever looks there may also let a browser ask again.
    pub(crate) fn link(&self) -> BrowserLink {
        self.questions.allow_again();
        match self.native_host() {
            Ok(host) if !place::is_lasting(&host, place::is_app_image()) => {
                BrowserLink::NotInstalled
            }
            _ if self.is_on() => BrowserLink::On,
            _ => BrowserLink::Off,
        }
    }

    fn is_on(&self) -> bool {
        self.off().is_ok_and(|off| !off.exists())
    }

    pub(crate) async fn turn(self: &Arc<Self>, is_on: bool) -> io::Result<()> {
        let off = self.off()?;
        if is_on {
            match std::fs::remove_file(off) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => self.listen(),
            }
        } else {
            std::fs::write(off, [])?;
            entries::remove(&self.home()?);
            // The extension locks what the app has opened there and keeps nothing for it.
            self.state.send_modify(|state| state.is_goodbye = true);
            let listening = self.listening.lock().expect("listener poisoned").take();
            if let Some(mut listening) = listening {
                if tokio::time::timeout(GOODBYE, &mut listening).await.is_err() {
                    listening.abort();
                }
            }
        }
        Ok(())
    }

    /// What only the page knows.
    pub(crate) fn tell(&self, colors: AppColors, prompt_message: String) {
        *self.prompt_message.lock().expect("prompt poisoned") = Some(prompt_message);
        self.state.send_if_modified(|state| {
            let is_new = state.colors != colors;
            state.colors = colors;
            is_new
        });
    }

    fn off(&self) -> io::Result<PathBuf> {
        let folder = self.app.path().app_data_dir().map_err(io::Error::other)?;
        Ok(folder.join(OFF))
    }

    /// Where the entries of the browsers lie.
    fn home(&self) -> io::Result<PathBuf> {
        let paths = self.app.path();
        let home = match cfg!(windows) {
            true => paths.app_data_dir(),
            false => paths.home_dir(),
        };
        home.map_err(io::Error::other)
    }

    /// Beside the app, or among the files of its bundle.
    fn native_host(&self) -> io::Result<PathBuf> {
        let name = format!("bittery-native-host{}", std::env::consts::EXE_SUFFIX);
        let beside = std::env::current_exe()?.with_file_name(&name);
        beside.canonicalize().or_else(|_| {
            let resources = self.app.path().resource_dir();
            resources
                .map_err(io::Error::other)?
                .join(&name)
                .canonicalize()
        })
    }

    fn listen(self: &Arc<Self>) {
        let mut listening = self.listening.lock().expect("listener poisoned");
        if listening.is_some() {
            return;
        }
        self.state.send_modify(|state| state.is_goodbye = false);
        let browsers = self.clone();
        *listening = Some(tauri::async_runtime::spawn(async move {
            if let Err(error) = browsers.serve().await {
                // Without it everything but the extension works.
                eprintln!("[browsers] there is no connection: {error}");
            }
        }));
    }

    async fn serve(self: Arc<Self>) -> io::Result<()> {
        let native_host = self.native_host()?;
        if !place::is_lasting(&native_host, place::is_app_image()) {
            entries::remove_stale(&self.home()?);
            return Err(io::Error::other("the app is not installed for good"));
        }
        let mut listener = endpoint::Listener::open(&native_host)?;
        entries::write(&self.home()?, &native_host)?;
        // They end together with this task.
        let mut connections = JoinSet::new();
        let mut goodbye = self.state.subscribe();
        loop {
            let stream = tokio::select! {
                stream = listener.accept() => stream,
                _ = goodbye.wait_for(|state| state.is_goodbye) => break,
            };
            while connections.try_join_next().is_some() {}
            match stream {
                Ok(stream) if connections.len() < MOST_CONNECTIONS => {
                    let browsers = self.clone();
                    connections.spawn(async move {
                        let state = browsers.state.subscribe();
                        let ask = |with_biometrics| browsers.ask_to_unlock(with_biometrics);
                        let accounts =
                            |browser, request| browsers.ask_for_accounts(browser, request);
                        let _ = link::serve(stream, &browsers.core, state, ask, accounts).await;
                    });
                }
                _ => tokio::time::sleep(PAUSE).await,
            }
        }
        drop(listener);
        while connections.join_next().await.is_some() {}
        Ok(())
    }

    async fn follow_core(self: Arc<Self>) {
        let sensor = || async { self.biometrics().await.map(|(hardware, _)| hardware) };
        let accounts = || self.core.accounts_for_extension();
        follow(&self.state, &self.locked.changed, accounts, sensor).await;
    }

    /// The sensor and the locked Accounts that it opens now, if there are any.
    async fn biometrics(&self) -> Option<(BiometricHardware, Vec<AccountId>)> {
        let locked = self.locked.accounts.lock();
        let account_ids = locked.expect("locked Accounts poisoned").clone();
        let request = RuntimeRequest::BiometricAvailability { account_ids };
        let answer = self.core.request(request, RequestCancellation::new()).await;
        let Ok(RuntimeResponse::BiometricAvailability {
            hardware, accounts, ..
        }) = answer
        else {
            return None;
        };
        let accounts = accounts.into_iter().filter(|it| it.failure.is_none());
        let accounts: Vec<_> = accounts.map(|account| account.account_id).collect();
        (!accounts.is_empty()).then_some((hardware, accounts))
    }

    /// The window comes to the front, and the person decides there. A locked app shows its lock first.
    async fn ask_for_accounts(
        &self,
        browser: Option<&'static str>,
        request: AccountsRequest,
    ) -> Option<HandedAccounts> {
        let accounts = self.core.accounts_for_extension()?;
        if accounts.is_empty() {
            return None;
        }
        let changed = || {
            let _ = self.app.emit(ASKS, ());
            if self.questions.shown().is_some() {
                crate::show_window(&self.app);
            }
        };
        self.questions
            .ask(browser, request, changed, question::OPEN_FOR)
            .await
    }

    pub(crate) fn question(&self) -> Option<BrowserQuestion> {
        self.questions.shown().map(|shown| {
            let (browser, two_asked) = match shown.what {
                What::Asks(browser) => (browser, false),
                What::TwoAsked => (None, true),
            };
            BrowserQuestion {
                id: shown.id,
                browser: browser.map(Into::into),
                two_asked,
            }
        })
    }

    /// The page only says yes or no, and whose password it is. It gets neither the Sessions nor what is
    /// sealed.
    pub(crate) async fn answer(&self, answer: AnswerBrowserArgs) -> Result<(), BrowserRefusal> {
        let AnswerBrowserArgs {
            id,
            account_ids,
            master_password,
            prompt_message,
        } = answer;
        let proof = match (master_password, prompt_message) {
            (Some(password), None) => PersonProof::MasterPassword(password.into()),
            (None, Some(prompt_message)) => PersonProof::Biometrics { prompt_message },
            _ => {
                self.questions.refuse(&id);
                return Ok(());
            }
        };
        let account_ids: Vec<_> = account_ids.into_iter().map(AccountId::from).collect();
        let handing = self.questions.agree(&id, |request| async move {
            let asker = extension::EXTENSION;
            let core = &self.core;
            core.hand_over_accounts(asker, &request, &account_ids, proof)
                .await
        });
        match handing.await {
            Ok(None) => Ok(()),
            Ok(Some(nobody_waits)) => {
                self.core.take_back_accounts(nobody_waits).await;
                Err(BrowserRefusal::Over)
            }
            Err(Refused::Over) => Err(BrowserRefusal::Over),
            Err(Refused::TooEarly) => Err(BrowserRefusal::Cancelled),
            Err(Refused::Core(error)) => Err(match error.code {
                RuntimeErrorCode::CredentialsRejected => BrowserRefusal::WrongPassword,
                RuntimeErrorCode::RateLimited => BrowserRefusal::TooManyTries,
                RuntimeErrorCode::Cancelled => BrowserRefusal::Cancelled,
                RuntimeErrorCode::AccessDenied => BrowserRefusal::NoFinger,
                _ => BrowserRefusal::Failed,
            }),
        }
    }

    fn ask_to_unlock(self: &Arc<Self>, with_biometrics: bool) {
        let browsers = self.clone();
        tauri::async_runtime::spawn(async move {
            let Ok(_only_one) = browsers.asking.try_lock() else {
                return;
            };
            if !with_biometrics || !browsers.prompt().await {
                crate::show_window(&browsers.app);
            }
        });
    }

    /// Answers whether that was enough. Somebody who takes their finger away does not want the window.
    async fn prompt(&self) -> bool {
        let prompt_message = self.prompt_message.lock().expect("prompt poisoned").clone();
        let (Some(prompt_message), Some((_, account_ids))) =
            (prompt_message, self.biometrics().await)
        else {
            return false;
        };
        let request = RuntimeRequest::BiometricUnlockAccounts {
            account_ids,
            prompt_message,
        };
        let answer = self.core.request(request, RequestCancellation::new()).await;
        let Ok(RuntimeResponse::BiometricUnlock { accounts }) = answer else {
            return false;
        };
        let is_done = |failure| matches!(failure, None | Some(BiometricFailure::Cancelled));
        accounts.iter().any(|account| is_done(account.failure))
    }
}

/// Every browser hears of a change as soon as Core has it. The sensor may take its time, so what it can do
/// comes after that. Ends with the Runtime.
async fn follow<Sensor: Future<Output = Option<BiometricHardware>>>(
    state: &watch::Sender<State>,
    changed: &tokio::sync::Notify,
    accounts: impl Fn() -> Option<Vec<DesktopAppAccount>>,
    sensor: impl Fn() -> Sensor,
) {
    let mut heard = None;
    while let Some(accounts) = accounts() {
        // Core says something new for every changed Item as well.
        let is_new = heard.as_ref() != Some(&accounts);
        let is_locked = accounts.iter().any(|account| !account.is_open);
        if is_new {
            heard = Some(accounts.clone());
            state.send_modify(|state| {
                state.accounts = accounts;
                state.biometrics = None;
            });
        }
        let look = async {
            if is_locked && state.borrow().biometrics.is_none() {
                let biometrics = sensor().await;
                if biometrics.is_some() {
                    state.send_modify(|state| state.biometrics = biometrics);
                }
            }
            std::future::pending::<()>().await;
        };
        tokio::select! {
            () = changed.notified() => {}
            () = look => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_lock_is_told_at_once_and_what_the_sensor_says_after_it() {
        let account = |is_open| DesktopAppAccount {
            server_url: "https://vault.example.test".into(),
            user_id: "user-1".into(),
            is_open,
        };
        let (state, mut told) = watch::channel(State::default());
        let changed = tokio::sync::Notify::new();
        let is_open = std::sync::atomic::AtomicBool::new(true);
        let accounts = || {
            Some(vec![account(
                is_open.load(std::sync::atomic::Ordering::SeqCst),
            )])
        };
        let finger = tokio::sync::Semaphore::new(0);
        let sensor = || async {
            finger.acquire().await.unwrap().forget();
            Some(BiometricHardware {
                has_hardware: true,
                is_enrolled: true,
                kind: None,
            })
        };
        let person = async {
            told.changed().await.unwrap();
            assert!(told.borrow_and_update().accounts[0].is_open);
            is_open.store(false, std::sync::atomic::Ordering::SeqCst);
            changed.notify_one();
            // Nobody has answered for the sensor yet.
            told.changed().await.unwrap();
            assert!(!told.borrow().accounts[0].is_open);
            assert!(told.borrow_and_update().biometrics.is_none());
            // A change meanwhile does not wait for it either.
            is_open.store(true, std::sync::atomic::Ordering::SeqCst);
            changed.notify_one();
            told.changed().await.unwrap();
            assert!(told.borrow_and_update().accounts[0].is_open);
            is_open.store(false, std::sync::atomic::Ordering::SeqCst);
            changed.notify_one();
            told.changed().await.unwrap();
            told.borrow_and_update();
            finger.add_permits(1);
            told.changed().await.unwrap();
            assert!(told.borrow().biometrics.is_some());
        };
        let within = tokio::time::timeout(Duration::from_secs(5), async {
            tokio::select! {
                () = follow(&state, &changed, accounts, sensor) => panic!("it goes on"),
                () = person => {}
            }
        });
        within.await.unwrap();
    }
}
