//! The first start of the extension: a browser asks for the Accounts of the app, and the person answers in
//! its window (ADR 0004). Only their "yes", with a finger or the master password, hands something over.
//!
//! Nothing proves that the extension asks and not another program of this person. So there is one question
//! at a time, and it is there for a minute. A second one meanwhile ends both, and the app says so. After
//! any end but a "yes" no browser asks again until the person does something in the app: they look into
//! the settings, or they have read that two have asked.

use bittery_client_core::{elapsed_ms, AccountsRequest, HandedAccounts, RuntimeError};
use std::{
    future::Future,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};
use tokio::sync::oneshot;

pub(super) const OPEN_FOR: Duration = Duration::from_secs(60);
/// What comes earlier was meant for something else.
pub(super) const READABLE_AFTER: Duration = Duration::from_millis(500);
/// No timer counts the time a computer slept, so somebody looks at the clock.
const LOOK: Duration = Duration::from_secs(1);

/// What the window shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Shown {
    /// Bittery counts by itself. Whoever asks cannot choose it.
    pub(crate) id: String,
    pub(crate) what: What,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum What {
    /// `None` for a browser that nobody knows.
    Asks(Option<&'static str>),
    TwoAsked,
}

struct Now {
    shown: Shown,
    since_ms: u64,
    /// Whoever asks waits for it. Nobody does once two have asked.
    waiting: Option<Waiting>,
}

struct Waiting {
    request: AccountsRequest,
    answer: oneshot::Sender<HandedAccounts>,
}

#[derive(Default)]
struct State {
    now: Option<Now>,
    count: u64,
    /// Nobody asks until the person has done something in the app.
    is_quiet: bool,
}

impl State {
    fn show(&mut self, what: What, waiting: Option<Waiting>) -> String {
        self.count += 1;
        let id = self.count.to_string();
        self.now = Some(Now {
            shown: Shown {
                id: id.clone(),
                what,
            },
            since_ms: elapsed_ms(),
            waiting,
        });
        id
    }
}

#[derive(Clone, Default)]
pub(super) struct Questions(Arc<Mutex<State>>);

/// However the question ends, the window looks again. Whoever stops to wait has got no "yes".
struct Asking<'a, Changed: Fn()> {
    questions: &'a Questions,
    id: String,
    changed: &'a Changed,
}

impl<Changed: Fn()> Drop for Asking<'_, Changed> {
    fn drop(&mut self) {
        self.questions.refuse(&self.id);
        (self.changed)();
    }
}

impl Questions {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().expect("question poisoned")
    }

    pub(super) fn shown(&self) -> Option<Shown> {
        self.state().now.as_ref().map(|now| now.shown.clone())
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
        let (answer, mut answered) = oneshot::channel();
        let id = {
            let mut state = self.state();
            if state.is_quiet {
                return None;
            }
            if state.now.is_some() {
                // Nobody can tell which of the two is the browser of the person.
                state.is_quiet = true;
                state.show(What::TwoAsked, None);
                drop(state);
                changed();
                return None;
            }
            state.show(What::Asks(browser), Some(Waiting { request, answer }))
        };
        let _asking = Asking {
            questions: self,
            id,
            changed: &changed,
        };
        changed();
        let since = elapsed_ms();
        loop {
            let waited = Duration::from_millis(elapsed_ms() - since);
            let left = open_for.checked_sub(waited).filter(|it| !it.is_zero())?;
            if let Ok(answer) = tokio::time::timeout(left.min(LOOK), &mut answered).await {
                return answer.ok();
            }
        }
    }

    /// A "no", or somebody has read that two have asked. Then they may try again.
    pub(super) fn refuse(&self, id: &str) {
        let mut state = self.state();
        // Without its sender whoever waits hears a "no".
        if let Some(now) = state.now.take_if(|now| now.shown.id == id) {
            state.is_quiet = now.waiting.is_some();
        }
    }

    /// Somebody looks into the settings, so they know about the connection.
    pub(super) fn allow_again(&self) {
        self.state().is_quiet = false;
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
            let now = state.now.as_ref().filter(|now| now.shown.id == id);
            let now = now.ok_or(Refused::Over)?;
            let waiting = now.waiting.as_ref().ok_or(Refused::Over)?;
            if Duration::from_millis(elapsed_ms() - now.since_ms) < READABLE_AFTER {
                return Err(Refused::TooEarly);
            }
            waiting.request.clone()
        };
        let handed = hand_over(request).await.map_err(Refused::Core)?;
        let now = self.state().now.take_if(|now| now.shown.id == id);
        Ok(match now.and_then(|now| now.waiting) {
            Some(waiting) => waiting.answer.send(handed).err(),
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

    fn counting(changes: &AtomicUsize) -> impl Fn() + Copy + '_ {
        || {
            changes.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[tokio::test]
    async fn after_a_no_nobody_asks_until_somebody_looks_into_the_settings() {
        let questions = Questions::default();
        let changes = AtomicUsize::new(0);
        let changed = counting(&changes);
        let ask = |browser| questions.ask(browser, request("r"), changed, OPEN_FOR);
        let person = async {
            let shown = questions.shown().unwrap();
            assert_eq!(shown.what, What::Asks(CHROME));
            questions.refuse("another one");
            assert!(questions.shown().is_some());
            questions.refuse(&shown.id);
        };
        let (answer, ()) = tokio::join!(ask(CHROME), person);
        assert!(answer.is_none());
        // It has come and gone, and the window knows both.
        assert_eq!(changes.load(Ordering::SeqCst), 2);
        for browser in [CHROME, Some("Brave"), None] {
            assert!(ask(browser).await.is_none());
        }
        assert_eq!(changes.load(Ordering::SeqCst), 2);
        questions.allow_again();
        let person = async { assert!(questions.shown().is_some()) };
        tokio::select! {
            biased;
            _ = ask(CHROME) => panic!("nobody has answered"),
            () = person => {}
        }
    }

    #[tokio::test]
    async fn no_answer_and_the_end_of_the_connection_are_a_no() {
        let short = Duration::from_millis(5);
        let questions = Questions::default();
        let changes = AtomicUsize::new(0);
        let changed = counting(&changes);
        for number in 1..=2 {
            let ask = |open_for| questions.ask(CHROME, request("r"), changed, open_for);
            if number == 1 {
                let gone = tokio::time::timeout(short, ask(OPEN_FOR));
                assert!(gone.await.is_err());
            } else {
                assert!(ask(short).await.is_none());
            }
            assert!(questions.shown().is_none());
            assert_eq!(changes.load(Ordering::SeqCst), number * 2);
            assert!(ask(OPEN_FOR).await.is_none(), "nobody sees that one");
            assert_eq!(changes.load(Ordering::SeqCst), number * 2);
            questions.allow_again();
        }
    }

    #[tokio::test]
    async fn two_at_once_both_hear_a_no_and_somebody_who_has_read_that_can_try_again() {
        let questions = Questions::default();
        let never = |_: AccountsRequest| async { panic!("nothing may be handed over") };
        let ask = |browser| questions.ask(browser, request("the same"), || {}, OPEN_FOR);
        let person = async {
            let first = questions.shown().unwrap();
            assert!(ask(Some("Brave")).await.is_none());
            let both = questions.shown().unwrap();
            assert_eq!(both.what, What::TwoAsked);
            // What was meant for the question before changes nothing.
            questions.refuse(&first.id);
            tokio::time::sleep(READABLE_AFTER).await;
            for id in [&first.id, &both.id] {
                let yes = questions.agree(id, never).await;
                assert!(matches!(yes, Err(Refused::Over)));
            }
            assert!(ask(CHROME).await.is_none());
            assert_eq!(questions.shown().unwrap(), both);
            both
        };
        let (answer, both) = tokio::join!(ask(CHROME), person);
        assert!(answer.is_none());
        assert_eq!(
            questions.shown().unwrap(),
            both,
            "it stays until it is read"
        );
        questions.refuse(&both.id);
        let person = async {
            let shown = questions.shown().unwrap();
            assert_eq!(shown.what, What::Asks(CHROME));
            questions.refuse(&shown.id);
        };
        tokio::join!(ask(CHROME), person);
    }

    /// The person may be about to say yes to the first one.
    #[tokio::test]
    async fn a_second_question_ends_a_yes_that_is_on_its_way() {
        let questions = Questions::default();
        let person = async {
            let first = questions.shown().unwrap();
            tokio::time::sleep(READABLE_AFTER).await;
            let slow = |given: AccountsRequest| async {
                let second = questions.ask(None, given, || {}, OPEN_FOR);
                assert!(second.await.is_none());
                refused(request("r")).await
            };
            let yes = questions.agree(&first.id, slow).await;
            assert!(matches!(yes, Err(Refused::Core(_))));
            assert_eq!(questions.shown().unwrap().what, What::TwoAsked);
        };
        let asking = questions.ask(CHROME, request("r"), || {}, OPEN_FOR);
        assert!(tokio::join!(asking, person).0.is_none());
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
