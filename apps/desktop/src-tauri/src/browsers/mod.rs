//! The connection to the browser extension (ADR 0004). The browser starts the native host, which meets
//! the app at a private endpoint. Desktop alone owns the Accounts and answers approved actions.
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

#[cfg(windows)]
pub(crate) use entries::plain;

use crate::tauri_api::{AnswerBrowserArgs, BrowserLink, BrowserQuestion, BrowserRefusal};
use bittery_client_core::{
    AccountAccessState, AccountId, AppColors, BiometricFailure, BiometricHardware, BrowserGrant,
    ObservationHandle, ObservationRequest, ObservationSink, PersonProof, RequestCancellation,
    Runtime, RuntimeErrorCode, RuntimeProjection, RuntimeRequest, RuntimeResponse,
};
use link::State;
use question::{Questions, Refused, What};
use std::{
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
    /// What the prompt of the system says, in the language of the page.
    prompt_message: Mutex<Option<String>>,
    /// The person sees one question at a time.
    asking: tokio::sync::Mutex<()>,
    /// One browser approval or WebAuthn verification at a time.
    questions: Questions,
    listening: Mutex<Option<JoinHandle<()>>>,
    _observation: Arc<ObservationHandle>,
}

/// Called synchronously under Core's lock. A rapid lock and unlock must still cancel older actions.
struct AccessChanges(watch::Sender<State>);
impl ObservationSink for AccessChanges {
    fn publish(&self, projection: RuntimeProjection) {
        let RuntimeProjection::RuntimeStatus(status) = projection else {
            return;
        };
        let offline: Vec<_> = status
            .accounts
            .iter()
            .filter_map(|account| Some((account.account_id.clone(), account.offline.clone()?)))
            .collect();
        let accounts: Vec<_> = status
            .accounts
            .into_iter()
            .map(|account| (account.account_id, account.access, account.unlock_epoch))
            .collect();
        self.0.send_if_modified(|state| {
            if state.accounts == accounts && state.offline == offline {
                return false;
            }
            state.offline = offline;
            if state.accounts.iter().any(|(id, access, epoch)| {
                *access == AccountAccessState::Unlocked
                    && !accounts.contains(&(id.clone(), *access, *epoch))
            }) {
                state.locks += 1;
            }
            state.accounts = accounts;
            true
        });
    }
    fn retract(&self) {}
}

impl<R: tauri::Runtime> Browsers<R> {
    pub(crate) fn start(app: &AppHandle<R>, core: Arc<Runtime>) -> Result<Arc<Self>, String> {
        let state = watch::Sender::default();
        let request = ObservationRequest::RuntimeStatus { account_id: None };
        let observation = core.observe(request, Arc::new(AccessChanges(state.clone())));
        let browsers = Arc::new(Self {
            app: app.clone(),
            core,
            state,
            prompt_message: Mutex::default(),
            asking: tokio::sync::Mutex::default(),
            questions: Questions::default(),
            listening: Mutex::default(),
            _observation: observation.map_err(|error| error.message)?,
        });
        if browsers.is_on() {
            if let Err(error) = browsers.listen() {
                // A missing installation must not prevent use of Desktop.
                eprintln!("[browsers] there is no connection: {error}");
            }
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

    /// Closing a confirmation dialog cannot leave a pending decision for the next window.
    pub(crate) fn window_closed(&self) -> bool {
        if let Some(shown) = self.questions.shown() {
            self.questions.refuse(&shown.id);
        }
        self.is_on()
    }

    fn is_on(&self) -> bool {
        self.off().is_ok_and(|off| !off.exists())
    }

    pub(crate) async fn turn(self: &Arc<Self>, is_on: bool) -> io::Result<()> {
        let off = self.off()?;
        if is_on {
            if off.exists() {
                self.core
                    .forget_browsers()
                    .await
                    .map_err(|_| io::Error::other("could not forget browser approvals"))?;
            }
            match std::fs::remove_file(&off) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => {
                    if let Err(error) = self.listen() {
                        std::fs::write(off, [])?;
                        return Err(error);
                    }
                }
            }
        } else {
            std::fs::write(off, [])?;
            entries::remove(&self.home()?);
            // Stop every connection before deleting the approvals.
            self.state.send_modify(|state| state.is_goodbye = true);
            let listening = self.listening.lock().expect("listener poisoned").take();
            if let Some(mut listening) = listening {
                if tokio::time::timeout(GOODBYE, &mut listening).await.is_err() {
                    listening.abort();
                }
            }
            self.core
                .forget_browsers()
                .await
                .map_err(|_| io::Error::other("could not forget browser approvals"))?;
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
        let folder = self
            .app
            .path()
            .app_local_data_dir()
            .map_err(io::Error::other)?;
        Ok(folder.join(OFF))
    }

    /// Where the entries of the browsers lie.
    fn home(&self) -> io::Result<PathBuf> {
        let paths = self.app.path();
        let home = match cfg!(windows) {
            true => paths.app_local_data_dir(),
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

    // Returning from Settings means Chrome can already find the host. A retry in
    // the popup can arrive before a newly spawned listener task has run once.
    fn listen(self: &Arc<Self>) -> io::Result<()> {
        let mut listening = self.listening.lock().expect("listener poisoned");
        if listening.is_some() {
            return Ok(());
        }
        let native_host = self.native_host()?;
        if !place::is_lasting(&native_host, place::is_app_image()) {
            entries::remove_stale(&self.home()?);
            return Err(io::Error::other("the app is not installed for good"));
        }
        let runtime = tauri::async_runtime::handle();
        let _entered = runtime.inner().enter();
        let listener = endpoint::Listener::open(&native_host)?;
        entries::write(&self.home()?, &native_host)?;
        self.state.send_modify(|state| state.is_goodbye = false);
        *listening = Some(tauri::async_runtime::spawn(self.clone().serve(listener)));
        Ok(())
    }

    async fn serve(self: Arc<Self>, mut listener: endpoint::Listener) {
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
                        let unlock = browsers.clone();
                        let ask = move |accounts| {
                            let unlock = unlock.clone();
                            async move { unlock.ask_to_unlock(accounts).await }
                        };
                        let asking = browsers.clone();
                        let question = move |what| {
                            let asking = asking.clone();
                            async move { asking.ask_person(what).await }
                        };
                        let _ =
                            link::serve(stream, browsers.core.clone(), state, ask, question).await;
                    });
                }
                _ => tokio::time::sleep(PAUSE).await,
            }
        }
        drop(listener);
        while connections.join_next().await.is_some() {}
    }

    /// The sensor and the locked Accounts that it opens now, if there are any.
    async fn biometrics(
        &self,
        account_ids: Vec<AccountId>,
    ) -> Option<(BiometricHardware, Vec<AccountId>)> {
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
    async fn ask_person(&self, what: What) -> Option<BrowserGrant> {
        let changed = || {
            let _ = self.app.emit(ASKS, ());
            if self.questions.shown().is_some() {
                crate::show_window(&self.app);
            }
        };
        self.questions.ask(what, changed, question::OPEN_FOR).await
    }

    pub(crate) fn question(&self) -> Option<BrowserQuestion> {
        self.questions.shown().map(|shown| {
            let (browser, two_asked, passkey) = match shown.what {
                What::Asks(browser) => (browser, false, None),
                What::TwoAsked => (None, true, None),
                What::Verify {
                    account_id,
                    origin,
                    creating,
                } => (
                    None,
                    false,
                    Some(crate::tauri_api::BrowserVerification {
                        account_id,
                        origin,
                        creating,
                    }),
                ),
            };
            BrowserQuestion {
                id: shown.id,
                browser: browser.map(Into::into),
                two_asked,
                passkey,
            }
        })
    }

    /// The renderer answers one outstanding question and never receives the browser credential.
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
        if let Some(shown) = self.questions.shown().filter(|shown| shown.id == id) {
            if let What::Verify { account_id, .. } = shown.what {
                if account_ids != [account_id] || !matches!(proof, PersonProof::MasterPassword(_)) {
                    return Err(BrowserRefusal::Cancelled);
                }
            }
        }
        let account_ids: Vec<_> = account_ids.into_iter().map(AccountId::from).collect();
        let granting = self
            .questions
            .agree(&id, || self.core.approve_browser(&account_ids, proof));
        match granting.await {
            Ok(()) => Ok(()),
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

    async fn ask_to_unlock(&self, accounts: Vec<AccountId>) {
        let Ok(_only_one) = self.asking.try_lock() else {
            return;
        };
        if accounts.is_empty() || !self.prompt(accounts).await {
            crate::show_window(&self.app);
        }
    }

    /// Answers whether that was enough. Somebody who takes their finger away does not want the window.
    async fn prompt(&self, accounts: Vec<AccountId>) -> bool {
        let prompt_message = self.prompt_message.lock().expect("prompt poisoned").clone();
        let (Some(prompt_message), Some((_, account_ids))) =
            (prompt_message, self.biometrics(accounts).await)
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
