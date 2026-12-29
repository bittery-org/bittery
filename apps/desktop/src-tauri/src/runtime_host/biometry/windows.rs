//! Windows Hello. `hardware` and the way to its dialog are from `tauri-plugin-biometry` 0.2.8 by Vladimir
//! Pankratov, under the MIT license beside it.
//!
//! The key of an Account is made by Hello, which signs with it only after a face, a finger or the PIN. The
//! module `hello` makes a key pair out of the signature. Hello says when somebody has removed its key, for
//! example by setting it up anew. It says nothing about one more finger.

use super::{hello, PromptCancellation};
use bittery_client_core::{BiometricHardware, BiometricKind, BiometricPromptResult};
use bittery_crypto_core::generate_encryption_key;
use windows::{
    core::{Array, Result, RuntimeType, HSTRING, PCWSTR},
    Security::{
        Credentials::{
            KeyCredential, KeyCredentialCreationOption, KeyCredentialManager, KeyCredentialStatus,
            UI::{UserConsentVerifier, UserConsentVerifierAvailability},
        },
        Cryptography::{Core::CryptographicPublicKeyBlobType, CryptographicBuffer},
    },
    Storage::Streams::IBuffer,
    Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, FindWindowW, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE,
    },
};
use windows_future::{AsyncOperationCompletedHandler, AsyncStatus, IAsyncOperation};
use zeroize::Zeroizing;

#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Key {
    salt: [u8; 32],
    public: Vec<u8>,
}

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
    let is_set_up = matches!(availability, Ok(UserConsentVerifierAvailability::Available));
    let has_keys = KeyCredentialManager::IsSupportedAsync().and_then(|it| it.get());
    let is_enrolled = is_set_up && has_keys.unwrap_or(false);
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

/// Asks twice: Hello wants the person for the new key, and then for its first signature.
pub(super) fn make(account_id: &str, cancellation: &PromptCancellation) -> Option<Key> {
    let made = make_key(account_id, cancellation);
    let key = made.ok().and_then(std::result::Result::ok).flatten();
    if key.is_none() {
        forget(account_id);
    }
    key
}

/// `None` if Hello signs in a way that no key can be made of.
fn make_key(account_id: &str, cancellation: &PromptCancellation) -> Result<Answer<Option<Key>>> {
    let replace = KeyCredentialCreationOption::ReplaceExisting;
    let made = KeyCredentialManager::RequestCreateAsync(&name_of(account_id), replace)?;
    let Some(made) = finish(&made, cancellation)? else {
        return Ok(Err(BiometricPromptResult::Cancelled));
    };
    if let Some(refused) = refusal(made.Status()?) {
        return Ok(Err(refused));
    }
    let credential = made.Credential()?;
    let salt = generate_encryption_key();
    let challenge = hello::challenge(account_id, &salt);
    let signature = match sign(&credential, &challenge, cancellation)? {
        Ok(signature) => signature,
        Err(refused) => return Ok(Err(refused)),
    };
    let rsa = CryptographicPublicKeyBlobType::Pkcs1RsaPublicKey;
    let public = bytes_of(&credential.RetrievePublicKeyWithBlobType(rsa)?)?;
    let is_usable = hello::is_the_only_signature(&public, &challenge, &signature);
    Ok(Ok(is_usable.then(|| Key {
        salt,
        public: hello::KeyPair::from_signature(&signature).public,
    })))
}

/// Asks nobody.
pub(super) fn seal(key: &Key, account_id: &str, secret: &[u8]) -> Option<Vec<u8>> {
    hello::seal(&key.public, account_id, secret)
}

/// Hello shows a text of its own, so there is no place for the reason.
pub(super) fn open(
    key: &Key,
    account_id: &str,
    sealed: &[u8],
    _reason: &str,
    cancellation: &PromptCancellation,
) -> Answer<Zeroizing<Vec<u8>>> {
    let signature = ask(key, account_id, cancellation);
    let signature = signature.unwrap_or(Err(BiometricPromptResult::Failed))?;
    let pair = hello::KeyPair::from_signature(&signature);
    if pair.public != key.public {
        // Under the same name Hello has another key now.
        return Err(BiometricPromptResult::Invalidated);
    }
    let opened = pair.open(account_id, sealed);
    opened.ok_or(BiometricPromptResult::Failed)
}

pub(super) fn forget(account_id: &str) {
    let deleted = KeyCredentialManager::DeleteAsync(&name_of(account_id));
    // Without its sealed secret the key opens nothing, so a failure leaves nothing behind.
    let _ = deleted.and_then(|it| it.get());
}

/// What the person has answered, inside of what the system has.
type Answer<T> = std::result::Result<T, BiometricPromptResult>;
type Signature = Zeroizing<Vec<u8>>;

fn name_of(account_id: &str) -> HSTRING {
    HSTRING::from(format!("Bittery {account_id}"))
}

fn ask(
    key: &Key,
    account_id: &str,
    cancellation: &PromptCancellation,
) -> Result<Answer<Signature>> {
    let found = KeyCredentialManager::OpenAsync(&name_of(account_id))?.get()?;
    if let Some(refused) = refusal(found.Status()?) {
        return Ok(Err(refused));
    }
    let challenge = hello::challenge(account_id, &key.salt);
    sign(&found.Credential()?, &challenge, cancellation)
}

fn sign(
    credential: &KeyCredential,
    challenge: &[u8],
    cancellation: &PromptCancellation,
) -> Result<Answer<Signature>> {
    let challenge = CryptographicBuffer::CreateFromByteArray(challenge)?;
    let signed = credential.RequestSignAsync(&challenge)?;
    let Some(signed) = finish(&signed, cancellation)? else {
        return Ok(Err(BiometricPromptResult::Cancelled));
    };
    match refusal(signed.Status()?) {
        Some(refused) => Ok(Err(refused)),
        None => Ok(Ok(bytes_of(&signed.Result()?)?)),
    }
}

fn bytes_of(buffer: &IBuffer) -> Result<Zeroizing<Vec<u8>>> {
    let mut bytes = Array::new();
    CryptographicBuffer::CopyToByteArray(buffer, &mut bytes)?;
    Ok(Zeroizing::new(bytes.to_vec()))
}

fn refusal(status: KeyCredentialStatus) -> Option<BiometricPromptResult> {
    match status {
        KeyCredentialStatus::Success => None,
        KeyCredentialStatus::UserCanceled | KeyCredentialStatus::UserPrefersPassword => {
            Some(BiometricPromptResult::Cancelled)
        }
        KeyCredentialStatus::NotFound => Some(BiometricPromptResult::Invalidated),
        KeyCredentialStatus::SecurityDeviceLocked => Some(BiometricPromptResult::LockedOut),
        _ => Some(BiometricPromptResult::Failed),
    }
}

/// Waits for the dialog of Hello. `None` when nobody waits for it any more.
fn finish<T: RuntimeType + 'static>(
    operation: &IAsyncOperation<T>,
    cancellation: &PromptCancellation,
) -> Result<Option<T>> {
    let (tx, rx) = std::sync::mpsc::channel();
    let callback = AsyncOperationCompletedHandler::new(move |_, _| {
        let _ = tx.send(());
        Ok(())
    });
    if let Err(error) = operation.SetCompleted(&callback) {
        let _ = operation.Cancel();
        // get() installs another callback and could fail the same way. Observe terminal
        // status directly before releasing ownership when callback registration failed.
        while operation.Status()? == AsyncStatus::Started {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        return Err(error);
    }
    nudge_hello_dialog_focus_async(5, 250);
    match cancellation.wait(&rx, || {
        let _ = operation.Cancel();
    }) {
        Ok(Some(())) => operation.GetResults().map(Some),
        Ok(None) => Ok(None),
        // The callback is gone without a word, so the operation says itself what went wrong.
        Err(_) => operation.GetResults().map(Some),
    }
}
