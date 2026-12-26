//! Touch ID. From `tauri-plugin-biometry` 0.2.8 by Vladimir Pankratov, under the MIT license beside it.

use super::PromptCancellation;
use bittery_client_core::{BiometricHardware, BiometricKind, BiometricPromptResult};
use block2::StackBlock;
use objc2::runtime::Bool;
use objc2_foundation::{NSError, NSString};
use objc2_local_authentication::{LABiometryType, LAContext, LAError, LAPolicy};

/// Never the password of the computer instead.
const FINGER: LAPolicy = LAPolicy::DeviceOwnerAuthenticationWithBiometrics;

pub(super) fn hardware() -> BiometricHardware {
    let context = unsafe { LAContext::new() };
    let answer = unsafe { context.canEvaluatePolicy_error(FINGER) };
    let kind = match unsafe { context.biometryType() } {
        LABiometryType::TouchID => Some(BiometricKind::TouchId),
        LABiometryType::FaceID => Some(BiometricKind::FaceId),
        _ => None,
    };
    let is_enrolled = answer.is_ok();
    BiometricHardware {
        has_hardware: answer.map_or_else(
            |error| LAError(error.code()) == LAError::BiometryNotEnrolled,
            |()| true,
        ),
        is_enrolled,
        kind: kind.filter(|_| is_enrolled),
    }
}

pub(super) fn authenticate(
    reason: &str,
    cancellation: &PromptCancellation,
) -> BiometricPromptResult {
    let context = unsafe { LAContext::new() };
    // The last finger does not count for this question.
    unsafe { context.setTouchIDAuthenticationAllowableReuseDuration(0.0) };
    let (heard, answer) = std::sync::mpsc::channel();
    let reply = StackBlock::new(move |is_theirs: Bool, error: *mut NSError| {
        let result = if is_theirs.as_bool() {
            BiometricPromptResult::Authenticated
        } else {
            // Without an error it is no reason that anybody knows.
            let error = unsafe { error.as_ref() };
            error.map_or(BiometricPromptResult::Failed, |error| {
                result_of(LAError(error.code()))
            })
        };
        let _ = heard.send(result);
    });
    let reason = NSString::from_str(reason);
    unsafe { context.evaluatePolicy_localizedReason_reply(FINGER, &reason, &reply) };
    match cancellation.wait(&answer, || unsafe { context.invalidate() }) {
        Ok(Some(result)) => result,
        Ok(None) => BiometricPromptResult::Cancelled,
        Err(_) => BiometricPromptResult::Failed,
    }
}

fn result_of(error: LAError) -> BiometricPromptResult {
    match error {
        LAError::AppCancel | LAError::SystemCancel | LAError::UserCancel => {
            BiometricPromptResult::Cancelled
        }
        LAError::BiometryLockout => BiometricPromptResult::LockedOut,
        LAError::BiometryNotAvailable => BiometricPromptResult::Unavailable,
        LAError::BiometryNotEnrolled => BiometricPromptResult::NotEnrolled,
        _ => BiometricPromptResult::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_takes_the_finger_away_has_failed_at_nothing() {
        for (error, expected) in [
            (LAError::UserCancel, BiometricPromptResult::Cancelled),
            (LAError::SystemCancel, BiometricPromptResult::Cancelled),
            (LAError::AppCancel, BiometricPromptResult::Cancelled),
            (LAError::BiometryLockout, BiometricPromptResult::LockedOut),
            (
                LAError::BiometryNotAvailable,
                BiometricPromptResult::Unavailable,
            ),
            (
                LAError::BiometryNotEnrolled,
                BiometricPromptResult::NotEnrolled,
            ),
            (LAError::AuthenticationFailed, BiometricPromptResult::Failed),
        ] {
            assert_eq!(result_of(error), expected);
        }
    }
}
