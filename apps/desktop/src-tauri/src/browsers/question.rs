//! The Desktop window answers one connection request or one Passkey verification (ADR 0004).
//! Two simultaneous questions cancel one another. After declining a connection request, the
//! person must open Desktop settings before a browser may request a new connection.

use bittery_client_core::{elapsed_ms, BrowserGrant, RuntimeError};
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum What {
    /// `None` for a browser that nobody knows.
    Asks(Option<&'static str>),
    Verify {
        account_id: String,
        origin: String,
        creating: bool,
    },
    TwoAsked,
}

struct Now {
    shown: Shown,
    since_ms: u64,
    /// Whoever asks waits for it. Nobody does once two have asked.
    waiting: Option<Waiting>,
}

type Waiting = oneshot::Sender<BrowserGrant>;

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
        what: What,
        changed: impl Fn(),
        open_for: Duration,
    ) -> Option<BrowserGrant> {
        let (answer, mut answered) = oneshot::channel();
        let id = {
            let mut state = self.state();
            if state.is_quiet && matches!(what, What::Asks(_)) {
                return None;
            }
            if let Some(now) = &state.now {
                // A collision blocks new questions until dismissed. It does not change
                // a previous refusal, which only opening Settings can clear.
                if matches!(now.shown.what, What::TwoAsked) {
                    return None;
                }
                state.show(What::TwoAsked, None);
                drop(state);
                changed();
                return None;
            }
            state.show(what, Some(answer))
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
            if matches!(now.shown.what, What::Asks(_)) {
                state.is_quiet = true;
            }
        }
    }

    /// Somebody looks into the settings, so they know about the connection.
    pub(super) fn allow_again(&self) {
        self.state().is_quiet = false;
    }

    /// Only the same live question can receive the proof.
    pub(super) async fn agree<F: Future<Output = Result<BrowserGrant, RuntimeError>>>(
        &self,
        id: &str,
        prove: impl FnOnce() -> F,
    ) -> Result<(), Refused> {
        {
            let state = self.state();
            let now = state.now.as_ref().filter(|now| now.shown.id == id);
            let now = now.ok_or(Refused::Over)?;
            now.waiting.as_ref().ok_or(Refused::Over)?;
            let age = Duration::from_millis(elapsed_ms() - now.since_ms);
            if age >= OPEN_FOR {
                return Err(Refused::Over);
            }
            if age < READABLE_AFTER {
                return Err(Refused::TooEarly);
            }
        }
        let grant = prove().await.map_err(Refused::Core)?;
        let now = self.state().now.take_if(|now| now.shown.id == id);
        let waiting = now
            .filter(|now| Duration::from_millis(elapsed_ms() - now.since_ms) < OPEN_FOR)
            .and_then(|now| now.waiting)
            .ok_or(Refused::Over)?;
        waiting.send(grant).map_err(|_| Refused::Over)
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

    /// What Core says to somebody who does not prove who they are.
    async fn refused() -> Result<BrowserGrant, RuntimeError> {
        let proof = PersonProof::MasterPassword("wrong".to_owned().into());
        let core = Runtime::new();
        let nobody = [AccountId::from("nobody")];
        core.approve_browser(&nobody, proof).await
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
        let ask = |browser| questions.ask(What::Asks(browser), changed, OPEN_FOR);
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
            let ask = |open_for| questions.ask(What::Asks(CHROME), changed, open_for);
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
        let never = || async { panic!("nothing may be handed over") };
        let ask = |browser| questions.ask(What::Asks(browser), || {}, OPEN_FOR);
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

    #[tokio::test]
    async fn passkey_verification_does_not_reset_a_connection_refusal() {
        let questions = Questions::default();
        for what in [
            What::Asks(CHROME),
            What::Verify {
                account_id: "one".into(),
                origin: "https://shop.example".into(),
                creating: false,
            },
        ] {
            let asked = questions.ask(what, || {}, OPEN_FOR);
            let refuse = async {
                let shown = questions.shown().unwrap();
                questions.refuse(&shown.id);
            };
            assert!(tokio::join!(asked, refuse).0.is_none());
        }
        let verify = || {
            questions.ask(
                What::Verify {
                    account_id: "one".into(),
                    origin: "https://shop.example".into(),
                    creating: false,
                },
                || {},
                OPEN_FOR,
            )
        };
        let (one, two) = tokio::join!(verify(), verify());
        assert!(one.is_none() && two.is_none());
        let shown = questions.shown().unwrap();
        assert_eq!(shown.what, What::TwoAsked);
        questions.refuse(&shown.id);
        let changes = AtomicUsize::new(0);
        let asked = questions.ask(
            What::Asks(CHROME),
            counting(&changes),
            Duration::from_millis(5),
        );
        assert!(asked.await.is_none());
        assert_eq!(changes.load(Ordering::SeqCst), 0);
    }

    /// The person may be about to say yes to the first one.
    #[tokio::test]
    async fn a_second_question_ends_a_yes_that_is_on_its_way() {
        let questions = Questions::default();
        let person = async {
            let first = questions.shown().unwrap();
            tokio::time::sleep(READABLE_AFTER).await;
            let slow = || async {
                let second = questions.ask(What::Asks(None), || {}, OPEN_FOR);
                assert!(second.await.is_none());
                refused().await
            };
            let yes = questions.agree(&first.id, slow).await;
            assert!(matches!(yes, Err(Refused::Core(_))));
            assert_eq!(questions.shown().unwrap().what, What::TwoAsked);
        };
        let asking = questions.ask(What::Asks(CHROME), || {}, OPEN_FOR);
        assert!(tokio::join!(asking, person).0.is_none());
    }

    #[tokio::test]
    async fn a_yes_that_comes_too_early_or_without_the_person_hands_nothing_over() {
        let questions = Questions::default();
        let never = || async { panic!("nothing may be handed over") };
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
        let asking = questions.ask(What::Asks(CHROME), || {}, OPEN_FOR);
        tokio::join!(asking, person);
    }
}
