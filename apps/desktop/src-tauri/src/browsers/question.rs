//! The first start of the extension: a browser asks for the Accounts of the app, and the person answers in
//! its window (ADR 0004). Only their "yes", with a finger or the master password, hands something over.
//!
//! Nothing proves that the extension asks and not another program of this person. So there is one
//! question at a time, it is there for a minute, and after a "no" this browser does not ask again until
//! somebody looks into the settings.

use bittery_client_core::{AccountsRequest, HandedAccounts, RuntimeError};
use std::{
    collections::HashSet,
    future::Future,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};
use tokio::sync::oneshot;

pub(super) const OPEN_FOR: Duration = Duration::from_secs(60);
/// What comes earlier was meant for something else.
pub(super) const READABLE_AFTER: Duration = Duration::from_millis(500);

/// What the window shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Shown {
    pub(crate) id: String,
    /// `None` for one that nobody knows.
    pub(crate) browser: Option<&'static str>,
}

struct Open {
    shown: Shown,
    request: AccountsRequest,
    since: Instant,
    answer: oneshot::Sender<HandedAccounts>,
}

#[derive(Default)]
struct State {
    open: Option<Open>,
    refused: HashSet<Option<&'static str>>,
}

#[derive(Clone, Default)]
pub(super) struct Questions(Arc<Mutex<State>>);

/// Whoever stops to wait takes the question back.
struct Waiting<'a, Changed: Fn()> {
    questions: &'a Questions,
    id: String,
    changed: &'a Changed,
}

impl<Changed: Fn()> Drop for Waiting<'_, Changed> {
    fn drop(&mut self) {
        let mut state = self.questions.state();
        let open = &mut state.open;
        if open.take_if(|open| open.shown.id == self.id).is_some() {
            drop(state);
            (self.changed)();
        }
    }
}

impl Questions {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().expect("question poisoned")
    }

    pub(super) fn shown(&self) -> Option<Shown> {
        self.state().open.as_ref().map(|open| open.shown.clone())
    }

    /// Waits for the person. `changed` tells the window to look again. `None` is a "no", and so is no
    /// answer at all, so that nobody can wear a person down.
    pub(super) async fn ask(
        &self,
        browser: Option<&'static str>,
        request: AccountsRequest,
        changed: impl Fn(),
        open_for: Duration,
    ) -> Option<HandedAccounts> {
        let (answer, answered) = oneshot::channel();
        let id = request.request_id.clone();
        {
            let mut state = self.state();
            if state.open.is_some() || state.refused.contains(&browser) {
                return None;
            }
            let shown = Shown {
                id: id.clone(),
                browser,
            };
            state.open = Some(Open {
                shown,
                request,
                since: Instant::now(),
                answer,
            });
        }
        let _waiting = Waiting {
            questions: self,
            id,
            changed: &changed,
        };
        changed();
        let answer = tokio::time::timeout(open_for, answered).await;
        let answer = answer.ok().and_then(Result::ok);
        if answer.is_none() {
            self.state().refused.insert(browser);
        }
        answer
    }

    pub(super) fn refuse(&self, id: &str) {
        let mut state = self.state();
        // Without its sender whoever waits hears a "no".
        state.open.take_if(|open| open.shown.id == id);
    }

    /// Somebody looks into the settings, so they know about the connection.
    pub(super) fn allow_again(&self) {
        self.state().refused.clear();
    }

    /// `hand_over` asks for the finger or checks the password, and can fail. Then the question stays.
    /// Answers what nobody waits for any more, so that it can be taken back.
    pub(super) async fn agree<Handing>(
        &self,
        id: &str,
        hand_over: impl FnOnce(AccountsRequest) -> Handing,
    ) -> Result<Option<HandedAccounts>, Refused>
    where
        Handing: Future<Output = Result<HandedAccounts, RuntimeError>>,
    {
        let request = {
            let state = self.state();
            let open = state.open.as_ref().filter(|open| open.shown.id == id);
            let open = open.ok_or(Refused::Over)?;
            if open.since.elapsed() < READABLE_AFTER {
                return Err(Refused::TooEarly);
            }
            open.request.clone()
        };
        let handed = hand_over(request).await.map_err(Refused::Core)?;
        let open = self.state().open.take_if(|open| open.shown.id == id);
        Ok(match open {
            Some(open) => open.answer.send(handed).err(),
            None => Some(handed),
        })
    }
}

#[derive(Debug)]
pub(super) enum Refused {
    /// The question is not there any more.
    Over,
    TooEarly,
    Core(RuntimeError),
}

#[cfg(test)]
mod tests {
    use super::*;
    use bittery_client_core::{AccountId, PersonProof, Runtime};
    use std::sync::atomic::{AtomicUsize, Ordering};

    const CHROME: Option<&str> = Some("Google Chrome");

    fn request(id: &str) -> AccountsRequest {
        AccountsRequest {
            request_id: id.into(),
            public_key: "key".into(),
            client_id: "client".into(),
            user_agent: "Chrome".into(),
        }
    }

    /// What Core says to somebody who does not prove who they are.
    async fn refused(request: AccountsRequest) -> Result<HandedAccounts, RuntimeError> {
        let proof = PersonProof::MasterPassword("wrong".to_owned().into());
        let core = Runtime::new();
        let nobody = [AccountId::from("nobody")];
        core.hand_over_accounts("extension", &request, &nobody, proof)
            .await
    }

    #[tokio::test]
    async fn there_is_one_question_and_after_a_no_the_browser_waits_for_the_settings() {
        let questions = Questions::default();
        let changes = AtomicUsize::new(0);
        let changed = || {
            changes.fetch_add(1, Ordering::SeqCst);
        };
        let ask = |id: &str, browser| questions.ask(browser, request(id), changed, OPEN_FOR);
        let person = async {
            let shown = questions.shown().unwrap();
            assert_eq!((shown.id.as_str(), shown.browser), ("1", CHROME));
            assert!(ask("2", Some("Brave")).await.is_none());
            assert_eq!(questions.shown().unwrap().id, "1");
            questions.refuse("2");
            assert!(questions.shown().is_some());
            questions.refuse("1");
        };
        let (answer, ()) = tokio::join!(ask("1", CHROME), person);
        assert!(answer.is_none());
        assert_eq!(changes.load(Ordering::SeqCst), 1);
        assert!(ask("3", CHROME).await.is_none());
        assert_eq!(changes.load(Ordering::SeqCst), 1, "nobody sees that one");
        questions.allow_again();
        let person = async {
            assert_eq!(questions.shown().unwrap().id, "4");
            questions.refuse("4");
        };
        tokio::join!(ask("4", CHROME), person);
    }

    #[tokio::test]
    async fn no_answer_is_a_no_and_the_end_of_the_connection_takes_the_question_away() {
        let questions = Questions::default();
        let changes = AtomicUsize::new(0);
        let changed = || {
            changes.fetch_add(1, Ordering::SeqCst);
        };
        let short = Duration::from_millis(5);
        let gone = questions.ask(CHROME, request("1"), changed, OPEN_FOR);
        assert!(tokio::time::timeout(short, gone).await.is_err());
        assert!(questions.shown().is_none());
        assert_eq!(changes.load(Ordering::SeqCst), 2);
        let late = questions.ask(CHROME, request("2"), changed, short).await;
        assert!(late.is_none() && questions.shown().is_none());
        assert_eq!(changes.load(Ordering::SeqCst), 4);
        let again = questions.ask(CHROME, request("3"), changed, short).await;
        assert!(again.is_none());
        assert_eq!(changes.load(Ordering::SeqCst), 4);
    }

    #[tokio::test]
    async fn a_yes_that_comes_too_early_or_without_the_person_hands_nothing_over() {
        let questions = Questions::default();
        let never = |_: AccountsRequest| async { panic!("nothing may be handed over") };
        let person = async {
            let early = questions.agree("1", never).await;
            assert!(matches!(early, Err(Refused::TooEarly)));
            tokio::time::sleep(READABLE_AFTER).await;
            let other = questions.agree("2", never).await;
            assert!(matches!(other, Err(Refused::Over)));
            let wrong = questions.agree("1", refused);
            assert!(matches!(wrong.await, Err(Refused::Core(_))));
            assert!(questions.shown().is_some(), "they can try again");
            questions.refuse("1");
        };
        let asking = questions.ask(CHROME, request("1"), || {}, OPEN_FOR);
        tokio::join!(asking, person);
    }
}
