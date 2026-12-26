//! Windows Hello. From `tauri-plugin-biometry` 0.2.8 by Vladimir Pankratov, under the MIT license beside it.

use super::PromptCancellation;
use bittery_client_core::{BiometricHardware, BiometricKind, BiometricPromptResult};
use windows::{
    core::{Result, HSTRING, PCWSTR},
    Security::Credentials::UI::{
        UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability,
    },
    Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, FindWindowW, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE,
    },
};

#[inline]
fn to_wide(s: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Try to find and foreground the Windows Hello credential dialog.
fn try_focus_hello_dialog_once() -> bool {
    // Common class name for the PIN/Hello dialog host
    let cls = to_wide("Credential Dialog Xaml Host");
    unsafe {
        let hwnd = FindWindowW(PCWSTR(cls.as_ptr()), PCWSTR::null());
        if let Ok(hwnd) = hwnd {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);
            return true;
        }
    }
    false
}

/// Focus the Hello dialog by retrying a few times in a helper thread.
fn nudge_hello_dialog_focus_async(retries: u32, delay_ms: u64) {
    std::thread::spawn(move || {
        // Small initial delay gives the dialog time to appear
        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        for _ in 0..retries {
            if try_focus_hello_dialog_once() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        }
    });
}

pub(super) fn hardware() -> BiometricHardware {
    let availability = UserConsentVerifier::CheckAvailabilityAsync().and_then(|it| it.get());
    let is_enrolled = matches!(availability, Ok(UserConsentVerifierAvailability::Available));
    BiometricHardware {
        has_hardware: is_enrolled
            || matches!(
                availability,
                Ok(UserConsentVerifierAvailability::NotConfiguredForUser)
            ),
        is_enrolled,
        kind: is_enrolled.then_some(BiometricKind::WindowsHello),
    }
}

pub(super) fn authenticate(
    reason: &str,
    cancellation: &PromptCancellation,
) -> BiometricPromptResult {
    ask(reason, cancellation).unwrap_or(BiometricPromptResult::Failed)
}

fn ask(reason: &str, cancellation: &PromptCancellation) -> Result<BiometricPromptResult> {
    let operation = UserConsentVerifier::RequestVerificationAsync(&HSTRING::from(reason))?;
    let (tx, rx) = std::sync::mpsc::channel();
    let callback = windows_future::AsyncOperationCompletedHandler::new(move |_, _| {
        let _ = tx.send(());
        Ok(())
    });
    if let Err(error) = operation.SetCompleted(&callback) {
        let _ = operation.Cancel();
        // get() installs another callback and could fail the same way. Observe terminal
        // status directly before releasing ownership when callback registration failed.
        while operation.Status()? == windows_future::AsyncStatus::Started {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        return Err(error);
    }
    nudge_hello_dialog_focus_async(5, 250);
    match cancellation.wait(&rx, || {
        let _ = operation.Cancel();
    }) {
        Ok(Some(())) => {}
        Ok(None) => return Ok(BiometricPromptResult::Cancelled),
        Err(_) => return Ok(BiometricPromptResult::Failed),
    }
    Ok(match operation.GetResults()? {
        UserConsentVerificationResult::Verified => BiometricPromptResult::Authenticated,
        UserConsentVerificationResult::Canceled | UserConsentVerificationResult::DeviceBusy => {
            BiometricPromptResult::Cancelled
        }
        UserConsentVerificationResult::DeviceNotPresent
        | UserConsentVerificationResult::DisabledByPolicy => BiometricPromptResult::Unavailable,
        UserConsentVerificationResult::NotConfiguredForUser => BiometricPromptResult::NotEnrolled,
        UserConsentVerificationResult::RetriesExhausted => BiometricPromptResult::LockedOut,
        _ => BiometricPromptResult::Failed,
    })
}
