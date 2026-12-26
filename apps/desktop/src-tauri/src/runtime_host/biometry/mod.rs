//! The sensor of the computer, and its question. Core decides who may use it, how long that counts, and what
//! it opens.

mod cancellation;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod system;
#[cfg(target_os = "windows")]
#[path = "windows.rs"]
mod system;

use async_trait::async_trait;
use bittery_client_core::{
    BiometricHardware, BiometricPort, BiometricPromptResult, RequestCancellation, RuntimeError,
};
use cancellation::PromptCancellation;
use std::sync::Arc;
use tokio::sync::Semaphore;

/// No such sensor here.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod system {
    use super::*;

    pub(super) fn hardware() -> BiometricHardware {
        unavailable_hardware()
    }

    pub(super) fn authenticate(_: &str, _: &PromptCancellation) -> BiometricPromptResult {
        BiometricPromptResult::Unavailable
    }
}

/// One question at a time. The system gets the wish to stop, and the next question waits until it has
/// answered this one, also when Core does not wait any more.
pub(super) struct NativeBiometricPort {
    prompt: Arc<Semaphore>,
}

impl NativeBiometricPort {
    pub(super) fn new() -> Self {
        Self {
            prompt: Arc::new(Semaphore::new(1)),
        }
    }
}

#[async_trait]
impl BiometricPort for NativeBiometricPort {
    async fn hardware(&self) -> Result<BiometricHardware, RuntimeError> {
        let looked = tokio::task::spawn_blocking(system::hardware).await;
        Ok(looked.unwrap_or_else(|_| unavailable_hardware()))
    }

    async fn authenticate(
        &self,
        reason: &str,
        cancellation: RequestCancellation,
    ) -> BiometricPromptResult {
        let reason = reason.to_owned();
        run_prompt(self.prompt.clone(), cancellation, move |signal| {
            system::authenticate(&reason, &signal)
        })
        .await
    }
}

struct CancelOnDrop(PromptCancellation);
impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

async fn run_prompt(
    prompt: Arc<Semaphore>,
    cancellation: RequestCancellation,
    invoke: impl FnOnce(PromptCancellation) -> BiometricPromptResult + Send + 'static,
) -> BiometricPromptResult {
    let permit = tokio::select! {
        biased;
        _ = cancellation.cancelled() => return BiometricPromptResult::Cancelled,
        permit = prompt.acquire_owned() => match permit {
            Ok(permit) => permit,
            Err(_) => return BiometricPromptResult::Unavailable,
        },
    };
    let signal = PromptCancellation::default();
    let _cancel_on_drop = CancelOnDrop(signal.clone());
    let native_signal = signal.clone();
    let pending = cancellation.clone();
    let mut operation = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        if pending.is_cancelled() || native_signal.is_cancelled() {
            return BiometricPromptResult::Cancelled;
        }
        let result = invoke(native_signal.clone());
        if pending.is_cancelled() || native_signal.is_cancelled() {
            BiometricPromptResult::Cancelled
        } else {
            result
        }
    });
    tokio::select! {
        biased;
        _ = cancellation.cancelled() => {
            signal.cancel();
            // Cancellation requests native termination; it does not itself prove termination.
            let _ = operation.await;
            BiometricPromptResult::Cancelled
        },
        result = &mut operation => result.unwrap_or(BiometricPromptResult::Failed),
    }
}

fn unavailable_hardware() -> BiometricHardware {
    BiometricHardware {
        has_hardware: false,
        is_enrolled: false,
        kind: None,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn dropped_awaiter_cancels_native_prompt_and_keeps_permit_until_it_finishes() {
        let prompt = Arc::new(Semaphore::new(1));
        let (started_tx, started_rx) = tokio::sync::oneshot::channel();
        let (cancelled_tx, cancelled_rx) = tokio::sync::oneshot::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let active = tokio::spawn(run_prompt(
            prompt.clone(),
            RequestCancellation::new(),
            move |signal| {
                started_tx.send(()).unwrap();
                while !signal.is_cancelled() {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                cancelled_tx.send(()).unwrap();
                release_rx.recv().unwrap();
                BiometricPromptResult::Authenticated
            },
        ));
        tokio::time::timeout(std::time::Duration::from_secs(2), started_rx)
            .await
            .unwrap()
            .unwrap();
        active.abort();
        let _ = active.await;
        let cancelled = tokio::time::timeout(std::time::Duration::from_secs(2), cancelled_rx).await;
        let held = prompt.available_permits() == 0;
        release_tx.send(()).unwrap();
        cancelled.unwrap().unwrap();
        assert!(held);
        let permit = tokio::time::timeout(std::time::Duration::from_secs(2), prompt.acquire())
            .await
            .unwrap()
            .unwrap();
        drop(permit);
    }
    #[tokio::test]
    async fn explicit_cancellation_drains_callback_and_rejects_late_success() {
        let prompt = Arc::new(Semaphore::new(1));
        let cancellation = RequestCancellation::new();
        let (started_tx, started_rx) = tokio::sync::oneshot::channel();
        let (cancelled_tx, cancelled_rx) = tokio::sync::oneshot::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let task = tokio::spawn(run_prompt(
            prompt.clone(),
            cancellation.clone(),
            move |signal| {
                started_tx.send(()).unwrap();
                while !signal.is_cancelled() {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                cancelled_tx.send(()).unwrap();
                release_rx.recv().unwrap();
                BiometricPromptResult::Authenticated
            },
        ));
        started_rx.await.unwrap();
        cancellation.cancel();
        let cancelled = tokio::time::timeout(std::time::Duration::from_secs(2), cancelled_rx).await;
        let waiting = !task.is_finished() && prompt.available_permits() == 0;
        release_tx.send(()).unwrap();
        cancelled.unwrap().unwrap();
        assert!(waiting);
        assert_eq!(task.await.unwrap(), BiometricPromptResult::Cancelled);
        let already_cancelled = RequestCancellation::new();
        already_cancelled.cancel();
        assert_eq!(
            run_prompt(prompt, already_cancelled, |_| panic!(
                "cancelled request opened native prompt"
            ))
            .await,
            BiometricPromptResult::Cancelled
        );
    }
}
