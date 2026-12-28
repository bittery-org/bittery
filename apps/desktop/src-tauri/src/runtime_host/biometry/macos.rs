//! Touch ID. `hardware` and the errors are from `tauri-plugin-biometry` 0.2.8 by Vladimir Pankratov, under the
//! MIT license beside it.
//!
//! The key of an Account is made in the Secure Enclave, which uses it only after a finger that was enrolled
//! at that time. It is not in the Keychain, because that wants an app with a certificate of Apple. The Enclave
//! hands it out wrapped instead, and nothing but this Enclave can use it. It seals like the app for iOS.

use super::PromptCancellation;
use bittery_client_core::{BiometricHardware, BiometricKind, BiometricPromptResult};
use objc2::rc::Retained;
use objc2_core_foundation::{
    kCFBooleanFalse, CFData, CFDictionary, CFError, CFNumber, CFRetained, CFString, CFType,
};
use objc2_foundation::NSString;
use objc2_local_authentication::{LABiometryType, LAContext, LAError, LAErrorDomain, LAPolicy};
use objc2_security::{
    kSecAttrAccessControl, kSecAttrAccessibleWhenUnlockedThisDeviceOnly, kSecAttrIsPermanent,
    kSecAttrKeyClass, kSecAttrKeyClassPrivate, kSecAttrKeySizeInBits, kSecAttrKeyType,
    kSecAttrKeyTypeECSECPrimeRandom, kSecAttrTokenID, kSecAttrTokenIDSecureEnclave,
    kSecKeyAlgorithmECIESEncryptionCofactorX963SHA256AESGCM, kSecPrivateKeyAttrs,
    kSecUseAuthenticationContext, SecAccessControl, SecAccessControlCreateFlags, SecKey,
};
use std::{ptr::NonNull, sync::Arc};
use zeroize::Zeroizing;

/// Never the password of the computer instead.
const FINGER: LAPolicy = LAPolicy::DeviceOwnerAuthenticationWithBiometrics;

/// The attribute of a key with what the Enclave has wrapped. No header of Apple names it. A macOS that does
/// not have it makes no key here, and biometric unlock stays off.
const WRAPPED: &str = "toid";

/// `TKErrorCodeCorruptedData`: this Enclave can do nothing with the key or with what it should open, and that
/// does not change.
const UNUSABLE: isize = -3;

#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Key {
    wrapped: Vec<u8>,
    /// Stands for the fingers that could use it when it was made. The Enclave does not say that it
    /// refuses because of another one.
    fingers: Vec<u8>,
}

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

/// `None` as long as nobody has enrolled a finger.
fn fingers() -> Option<Vec<u8>> {
    let context = unsafe { LAContext::new() };
    unsafe { context.canEvaluatePolicy_error(FINGER) }.ok()?;
    let state = unsafe { context.domainState().biometry().stateHash() };
    state.map(|state| state.to_vec())
}

/// Asks nobody. `None` on a Mac without a Secure Enclave, and as long as its screen is locked.
pub(super) fn make(_: &str, _: &PromptCancellation) -> Option<Key> {
    let opens_with = SecAccessControlCreateFlags::PrivateKeyUsage
        | SecAccessControlCreateFlags::BiometryCurrentSet;
    Some(Key {
        // First, so that a finger which comes in between ends the key and does not get it.
        fingers: fingers()?,
        wrapped: new_key(opens_with)?,
    })
}

pub(super) fn seal(key: &Key, account_id: &str, secret: &[u8]) -> Option<Vec<u8>> {
    let public = unsafe { load(&key.wrapped, None).ok()?.public_key() }?;
    let plain = CFData::from_bytes(&named(account_id, secret));
    let algorithm = unsafe { kSecKeyAlgorithmECIESEncryptionCofactorX963SHA256AESGCM };
    let sealed = unsafe { public.encrypted_data(algorithm, &plain, std::ptr::null_mut()) };
    sealed.map(|sealed| sealed.to_vec())
}

pub(super) fn open(
    key: &Key,
    account_id: &str,
    sealed: &[u8],
    reason: &str,
    cancellation: &PromptCancellation,
) -> Result<Zeroizing<Vec<u8>>, BiometricPromptResult> {
    // The Enclave would refuse as well. Only this says that it does so for good.
    if fingers().is_some_and(|now| now != key.fingers) {
        return Err(BiometricPromptResult::Invalidated);
    }
    let context = Arc::new(Context(unsafe { LAContext::new() }));
    unsafe {
        context.0.setLocalizedReason(&NSString::from_str(reason));
        // Without a title there is no second button that asks for the password of the computer.
        context
            .0
            .setLocalizedFallbackTitle(Some(&NSString::from_str("")));
        // The last finger does not count for this question.
        context
            .0
            .setTouchIDAuthenticationAllowableReuseDuration(0.0);
    }
    let (heard, answer) = std::sync::mpsc::channel();
    let asked = context.clone();
    let (wrapped, account_id, sealed) =
        (key.wrapped.clone(), account_id.to_owned(), sealed.to_vec());
    // The Enclave keeps its thread until the person has answered.
    std::thread::spawn(move || {
        let _ = heard.send(decrypt(&wrapped, &account_id, &sealed, &asked));
    });
    match cancellation.wait(&answer, || unsafe { context.0.invalidate() }) {
        Ok(Some(opened)) => opened,
        Ok(None) => Err(BiometricPromptResult::Cancelled),
        Err(_) => Err(BiometricPromptResult::Failed),
    }
}

/// Nobody but the Enclave can use the key, and it keeps none itself.
pub(super) fn forget(_: &str) {}

/// One question to the person, which another thread may take back.
struct Context(Retained<LAContext>);

// SAFETY: it is made to be invalidated while another thread waits for its answer, and nothing changes it
// after both have it.
unsafe impl Send for Context {}
unsafe impl Sync for Context {}

/// The Account goes with the secret, so nobody can put that of one Account in the place of another.
fn named(account_id: &str, secret: &[u8]) -> Zeroizing<Vec<u8>> {
    let mut named = Zeroizing::new(Vec::with_capacity(account_id.len() + 1 + secret.len()));
    named.extend_from_slice(account_id.as_bytes());
    named.push(0);
    named.extend_from_slice(secret);
    named
}

fn attributes(entries: &[(&CFString, &CFType)]) -> CFRetained<CFDictionary<CFString, CFType>> {
    let (keys, values): (Vec<_>, Vec<_>) = entries.iter().copied().unzip();
    CFDictionary::from_slices(&keys, &values)
}

fn new_key(opens_with: SecAccessControlCreateFlags) -> Option<Vec<u8>> {
    // SAFETY: every attribute has the type that the system names for it.
    unsafe {
        let access = SecAccessControl::with_flags(
            None,
            kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
            opens_with,
            std::ptr::null_mut(),
        )?;
        let private = attributes(&[
            (kSecAttrIsPermanent, kCFBooleanFalse?),
            (kSecAttrAccessControl, &access),
        ]);
        let key = attributes(&[
            (kSecAttrKeyType, kSecAttrKeyTypeECSECPrimeRandom),
            (kSecAttrKeySizeInBits, &CFNumber::new_i32(256)),
            (kSecAttrTokenID, kSecAttrTokenIDSecureEnclave),
            (kSecPrivateKeyAttrs, &private),
        ]);
        let key = SecKey::new_random_key(key.as_opaque(), std::ptr::null_mut())?;
        let described = key.attributes()?;
        let described = described.cast_unchecked::<CFString, CFType>();
        let wrapped = described.get(&CFString::from_static_str(WRAPPED))?;
        Some(wrapped.downcast_ref::<CFData>()?.to_vec())
    }
}

/// Asks nobody. Only its private half does, when it is used.
fn load(
    wrapped: &[u8],
    context: Option<&Context>,
) -> Result<CFRetained<SecKey>, BiometricPromptResult> {
    let mut error = std::ptr::null_mut();
    // SAFETY: as above, and the context is an object like every other value.
    unsafe {
        let wrapped = CFData::from_bytes(wrapped);
        let name = CFString::from_static_str(WRAPPED);
        let size = CFNumber::new_i32(256);
        let mut entries: Vec<(&CFString, &CFType)> = vec![
            (kSecAttrKeyType, kSecAttrKeyTypeECSECPrimeRandom),
            (kSecAttrKeySizeInBits, &size),
            (kSecAttrKeyClass, kSecAttrKeyClassPrivate),
            (kSecAttrTokenID, kSecAttrTokenIDSecureEnclave),
            (&name, &wrapped),
        ];
        if let Some(context) = context {
            let context: *const LAContext = &*context.0;
            entries.push((kSecUseAuthenticationContext, &*context.cast::<CFType>()));
        }
        let nothing = CFData::from_bytes(&[]);
        let key = SecKey::with_data(&nothing, attributes(&entries).as_opaque(), &mut error);
        key.ok_or_else(|| meaning_of(error))
    }
}

fn decrypt(
    wrapped: &[u8],
    account_id: &str,
    sealed: &[u8],
    context: &Context,
) -> Result<Zeroizing<Vec<u8>>, BiometricPromptResult> {
    let key = load(wrapped, Some(context))?;
    let mut error = std::ptr::null_mut();
    // SAFETY: the system writes one pointer.
    let opened = unsafe {
        let algorithm = kSecKeyAlgorithmECIESEncryptionCofactorX963SHA256AESGCM;
        key.decrypted_data(algorithm, &CFData::from_bytes(sealed), &mut error)
    };
    let opened = opened.ok_or_else(|| meaning_of(error))?;
    let opened = Zeroizing::new(opened.to_vec());
    let secret = opened.strip_prefix(named(account_id, &[]).as_slice());
    let secret = secret.ok_or(BiometricPromptResult::Failed)?;
    Ok(Zeroizing::new(secret.to_vec()))
}

/// Takes the error over, if there is one.
fn meaning_of(error: *mut CFError) -> BiometricPromptResult {
    let Some(error) = NonNull::new(error) else {
        return BiometricPromptResult::Failed;
    };
    // SAFETY: whoever gets an error from such a call has to release it.
    let error = unsafe { CFRetained::from_raw(error) };
    let domain = error.domain().map(|domain| domain.to_string());
    match (domain.as_deref(), error.code()) {
        (Some("CryptoTokenKit"), UNUSABLE) => BiometricPromptResult::Invalidated,
        (Some(domain), code) if domain == unsafe { LAErrorDomain }.to_string() => {
            result_of(LAError(code))
        }
        _ => BiometricPromptResult::Failed,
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

/// No test ever asks for a finger. Each question here forbids that the system shows anything.
#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// Without a Secure Enclave there are no keys, as in a virtual Mac, and none while the screen is locked.
    pub(in super::super) fn has_no_enclave() -> bool {
        let has_none = new_key(SecAccessControlCreateFlags::PrivateKeyUsage).is_none();
        if has_none {
            eprintln!("skipped: no Secure Enclave, or the screen is locked");
        }
        has_none
    }

    fn quiet() -> Context {
        let context = unsafe { LAContext::new() };
        unsafe { context.setInteractionNotAllowed(true) };
        Context(context)
    }

    /// The same key without the finger, so that a test can go all the way.
    fn key_for_everybody() -> Key {
        let wrapped = new_key(SecAccessControlCreateFlags::PrivateKeyUsage).unwrap();
        let fingers = Vec::new();
        Key { wrapped, fingers }
    }

    fn open_quietly(
        key: &Key,
        account_id: &str,
        sealed: &[u8],
    ) -> Result<Vec<u8>, BiometricPromptResult> {
        decrypt(&key.wrapped, account_id, sealed, &quiet()).map(|opened| opened.to_vec())
    }

    #[test]
    fn a_secret_opens_only_with_its_key_for_its_account_and_unchanged() {
        if has_no_enclave() {
            return;
        }
        let (key, other) = (key_for_everybody(), key_for_everybody());
        let sealed = seal(&key, "lena", b"secret").unwrap();
        assert_eq!(open_quietly(&key, "lena", &sealed).unwrap(), b"secret");

        let failed = Err(BiometricPromptResult::Failed);
        assert_eq!(open_quietly(&key, "tom", &sealed), failed);
        assert_eq!(open_quietly(&key, "len", &sealed), failed);
        assert_eq!(open_quietly(&other, "lena", &sealed), failed);
        // In the key of the sender, in the secret and in the tag.
        for place in [10, 66, sealed.len() - 1] {
            let mut changed = sealed.clone();
            changed[place] ^= 1;
            assert!(open_quietly(&key, "lena", &changed).is_err(), "{place}");
        }
    }

    /// Another Mac, or this one after it was erased.
    #[test]
    fn a_key_that_the_enclave_does_not_know_is_gone_for_good() {
        if has_no_enclave() {
            return;
        }
        let mut key = key_for_everybody();
        let sealed = seal(&key, "lena", b"secret").unwrap();
        let middle = key.wrapped.len() / 2;
        key.wrapped[middle] ^= 1;
        let gone = Err(BiometricPromptResult::Invalidated);
        assert_eq!(open_quietly(&key, "lena", &sealed), gone);
    }

    #[test]
    fn nothing_opens_without_the_finger_and_sealing_asks_for_none() {
        if has_no_enclave() || !hardware().is_enrolled {
            return;
        }
        let key = make("lena", &PromptCancellation::default()).unwrap();
        let sealed = seal(&key, "lena", b"secret").unwrap();
        let failed = Err(BiometricPromptResult::Failed);
        assert_eq!(open_quietly(&key, "lena", &sealed), failed);
    }

    #[test]
    fn another_finger_ends_the_key_before_anybody_is_asked() {
        if fingers().is_none() {
            return;
        }
        // Nobody could be asked for this one.
        let (wrapped, fingers) = (Vec::new(), vec![0; 32]);
        let key = Key { wrapped, fingers };
        let opened = open(&key, "lena", b"", "", &PromptCancellation::default());
        assert_eq!(opened.unwrap_err(), BiometricPromptResult::Invalidated);
    }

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
