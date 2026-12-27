//! One authenticated native connection. A new connection or a change in Account access always
//! creates a fresh epoch. No request or choice can move to another epoch.
use super::{extension, frames, program, question::What};
use bittery_client_core::{
    AccountAccessState, AccountId, AppColors, BrowserAccess, BrowserAction, BrowserAnswer,
    BrowserGrant, BrowserPasskey, FromDesktopApp as Out, ItemEditGuard, RequestCancellation,
    Runtime, ToDesktopApp as In,
};
use bittery_crypto_core::generate_uuid;
use std::{collections::HashMap, future::Future, io, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    sync::{mpsc, watch},
    task::JoinSet,
};
use zeroize::Zeroizing;

const GREETING: Duration = Duration::from_secs(5);
const WAITING: usize = 8;

#[derive(Clone, Default)]
pub(super) struct State {
    pub accounts: Vec<(AccountId, AccountAccessState, u64)>,
    pub offline: Vec<(AccountId, bittery_client_core::OfflineStatus)>,
    pub locks: u64,
    pub colors: AppColors,
    pub is_goodbye: bool,
}

async fn send(output: &mut (impl AsyncWrite + Unpin), message: Out) -> io::Result<()> {
    let bytes = Zeroizing::new(serde_json::to_vec(&message)?);
    if bytes.len() > frames::MOST_FROM_APP {
        return Err(io::ErrorKind::InvalidData.into());
    }
    frames::write(output, &bytes).await
}

#[derive(Default)]
struct Pending {
    requests: HashMap<String, RequestCancellation>,
    actions: JoinSet<Completed>,
}
impl Drop for Pending {
    fn drop(&mut self) {
        for request in self.requests.values() {
            request.cancel();
        }
        // Once Core has dispatched a durable write it must see the commit through.
        // Detached tasks have no way to send their result to this or another connection.
        self.actions.detach_all();
    }
}

type Completed = (
    String,
    String,
    AccountId,
    Option<ItemEditGuard>,
    BrowserAnswer,
);
enum Event {
    Changed,
    Unlocked,
    Approval(Option<BrowserGrant>),
    Message(In),
    Completed(Box<Result<Completed, tokio::task::JoinError>>),
}

async fn waited<F: Future>(waiting: std::pin::Pin<&mut Option<F>>) -> F::Output {
    match waiting.as_pin_mut() {
        Some(waiting) => waiting.await,
        None => std::future::pending().await,
    }
}

pub(super) async fn serve<
    Asking: Future<Output = Option<BrowserGrant>> + Send + 'static,
    Unlock: Future<Output = ()>,
>(
    stream: impl AsyncRead + AsyncWrite + Send + 'static,
    core: Arc<Runtime>,
    mut state: watch::Receiver<State>,
    ask_to_unlock: impl Fn(Vec<AccountId>) -> Unlock,
    ask: impl Fn(What) -> Asking,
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
    send(&mut output, Out::Ready).await?;
    let (heard, mut messages) = mpsc::channel(WAITING);
    // Never cancel a partially read frame. EOF drops the prompt and all work immediately.
    let reading = async move {
        loop {
            let bytes = Zeroizing::new(frames::read(&mut input, frames::MOST_FROM_BROWSER).await?);
            let message: In = serde_json::from_slice(&bytes)?;
            if heard.send(message).await.is_err() {
                return Ok(());
            }
        }
    };
    let working = async {
        let Ok(Some(In::Hello { mut profile })) =
            tokio::time::timeout(GREETING, messages.recv()).await
        else {
            return Err(io::ErrorKind::InvalidData.into());
        };
        let mut asking = std::pin::pin!(None::<Asking>);
        let mut unlocking = std::pin::pin!(None::<Unlock>);
        let mut locks = 0;
        let mut published = None::<State>;
        let mut pending = Pending::default();
        let mut access = BrowserAccess::default();
        let mut epoch = String::new();
        state.mark_changed();
        loop {
            let event = tokio::select! {
                // A lock or cancellation is processed before a result ready in the same turn.
                biased;
                changed=state.changed()=> {
                    changed.map_err(|_|io::ErrorKind::ConnectionAborted)?;
                    Event::Changed
                },
                ()=waited(unlocking.as_mut())=>Event::Unlocked,
                answer=waited(asking.as_mut())=>Event::Approval(answer),
                Some(message)=messages.recv()=>Event::Message(message),
                Some(result)=pending.actions.join_next(), if !pending.actions.is_empty()=>Event::Completed(Box::new(result)),
            };
            match event {
                Event::Changed => {
                    let current = state.borrow_and_update().clone();
                    if current.is_goodbye {
                        return Ok(());
                    }
                    if current.locks != locks {
                        locks = current.locks;
                        if asking.is_some() {
                            asking.set(None);
                            send(&mut output, Out::Declined).await?;
                        }
                        unlocking.set(None);
                    }
                    // Contact with the Server can change during a prompt. It changes
                    // the offline notice, never the consent or lifetime of an action.
                    let contact_only = published.as_ref().is_some_and(|last| {
                        last.locks == current.locks
                            && last.accounts == current.accounts
                            && last.colors == current.colors
                            && last.offline != current.offline
                    });
                    if !contact_only {
                        pending = Pending::default();
                        epoch = generate_uuid();
                        access = match &profile {
                            Some(token) => core
                                .browser_access(token)
                                .await
                                .map_err(|_| io::ErrorKind::PermissionDenied)?,
                            None => BrowserAccess::default(),
                        };
                    }
                    if state.has_changed().unwrap_or(true) {
                        published = None;
                        continue;
                    }
                    published = Some(current.clone());
                    send(
                        &mut output,
                        Out::State {
                            epoch: epoch.clone(),
                            approved: access.approved(),
                            accounts: core.browser_accounts(&access),
                            colors: current.colors,
                            biometrics: !access.locked_accounts().is_empty(),
                        },
                    )
                    .await?;
                }
                Event::Unlocked => unlocking.set(None),
                Event::Approval(grant) => {
                    asking.set(None);
                    let issued = match grant {
                        Some(grant) => core.approve_profile(grant, profile.as_ref()).await.ok(),
                        None => None,
                    };
                    if let Some(token) = issued {
                        send(
                            &mut output,
                            Out::Approved {
                                profile: token.clone(),
                            },
                        )
                        .await?;
                        profile = Some(token);
                        published = None;
                        state.mark_changed();
                    } else {
                        send(&mut output, Out::Declined).await?;
                    }
                }
                Event::Message(message) => match message {
                    In::Connect => {
                        if asking.is_none() {
                            asking.set(Some(ask(What::Asks(browser))));
                        }
                    }
                    In::Open if access.approved() => {
                        unlocking.set(Some(ask_to_unlock(Vec::new())));
                    }
                    In::AskToUnlock { with_biometrics } if access.approved() => {
                        if unlocking.is_none() {
                            let accounts = if with_biometrics {
                                access.locked_accounts().to_vec()
                            } else {
                                Vec::new()
                            };
                            unlocking.set(Some(ask_to_unlock(accounts)));
                        }
                    }
                    In::Lock if access.approved() => {
                        unlocking.set(None);
                        pending = Pending::default();
                        core.lock_everything()
                            .await
                            .map_err(|_| io::ErrorKind::ConnectionAborted)?;
                        state.mark_changed();
                    }
                    In::Cancel { id } => {
                        if let Some(cancel) = pending.requests.get(&id) {
                            cancel.cancel();
                        }
                    }
                    In::Act {
                        id,
                        epoch: asked,
                        account_id,
                        page,
                        action,
                    } if asked == epoch && core.browser_still_open(&access, &account_id) => {
                        if id.is_empty()
                            || id.len() > 64
                            || pending.requests.contains_key(&id)
                            || pending.requests.len() >= WAITING
                        {
                            return Err(io::ErrorKind::InvalidData.into());
                        }
                        let cancel = RequestCancellation::new();
                        pending.requests.insert(id.clone(), cancel.clone());
                        let core = core.clone();
                        let allowed = access.clone();
                        let action = *action;
                        let selected = action.selected_item().cloned();
                        let verify = match &action {
                            BrowserAction::ChoosePasskey { question, .. }
                                if question.needs_verification() =>
                            {
                                Some(ask(What::Verify {
                                    account_id: account_id.as_str().into(),
                                    origin: page.origin.clone(),
                                    creating: matches!(question, BrowserPasskey::Create { .. }),
                                }))
                            }
                            _ => None,
                        };
                        pending.actions.spawn(async move {
                            let proof = match verify {
                                Some(verify) => tokio::select! {
                                    biased;
                                    ()=cancel.cancelled()=>None,
                                    grant=verify=>grant,
                                },
                                None => None,
                            };
                            let answer = core
                                .browser_action(
                                    &allowed,
                                    account_id.clone(),
                                    page,
                                    action,
                                    proof,
                                    cancel,
                                )
                                .await
                                .unwrap_or(BrowserAnswer::Refused);
                            (id, asked, account_id, selected, answer)
                        });
                    }
                    In::Act { id, epoch, .. } => {
                        send(
                            &mut output,
                            Out::Answer {
                                id,
                                epoch,
                                answer: Box::new(BrowserAnswer::Refused),
                            },
                        )
                        .await?
                    }
                    _ => return Err(io::ErrorKind::PermissionDenied.into()),
                },
                Event::Completed(done) => {
                    let Ok((id, asked, account, selected, answer)) = *done else {
                        if (*done).is_err_and(|e| e.is_cancelled()) {
                            continue;
                        }
                        return Err(io::ErrorKind::ConnectionAborted.into());
                    };
                    if asked != epoch {
                        continue;
                    }
                    let Some(cancel) = pending.requests.remove(&id) else {
                        continue;
                    };
                    if cancel.is_cancelled() {
                        continue;
                    }
                    let guard = selected.as_ref().filter(|_| answer.reads_selected_item());
                    let bytes =
                        core.release_browser_answer(&access, &account, guard, |current| {
                            let answer = if current {
                                answer
                            } else {
                                BrowserAnswer::Refused
                            };
                            serde_json::to_vec(&Out::Answer {
                                id,
                                epoch: asked,
                                answer: Box::new(answer),
                            })
                            .map(Zeroizing::new)
                        })?;
                    if bytes.len() > frames::MOST_FROM_APP {
                        return Err(io::ErrorKind::InvalidData.into());
                    }
                    frames::write(&mut output, &bytes).await?;
                }
            }
        }
    };
    tokio::select! { biased; ended=reading=>ended, ended=working=>ended }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::duplex;

    #[tokio::test]
    async fn only_the_extension_gets_a_greeting_and_a_new_profile_gets_no_accounts() {
        for origin in ["https://example.test/".to_owned(), extension::origin()] {
            let (mut browser, app) = duplex(4096);
            let core = Runtime::new();
            let (_told, state) = watch::channel(State::default());
            let serving = serve(
                app,
                core,
                state,
                |_| async { panic!("no unlock") },
                |_| async { panic!("no prompt") },
            );
            let talking = async {
                frames::write(&mut browser, origin.as_bytes())
                    .await
                    .unwrap();
                if extension::is_origin(&origin) {
                    frames::read(&mut browser, 100).await.unwrap();
                    frames::write(&mut browser, br#"{"type":"hello","profile":null}"#)
                        .await
                        .unwrap();
                    let state: serde_json::Value =
                        serde_json::from_slice(&frames::read(&mut browser, 512).await.unwrap())
                            .unwrap();
                    assert_eq!(state["accounts"], serde_json::json!([]));
                    assert_eq!(state["approved"], false);
                    frames::write(
                        &mut browser,
                        br#"{"type":"askToUnlock","withBiometrics":true}"#,
                    )
                    .await
                    .unwrap();
                }
                frames::read(&mut browser, 512).await.unwrap_err();
            };
            let (result, ()) = tokio::join!(serving, talking);
            result.unwrap_err();
        }
    }
}
