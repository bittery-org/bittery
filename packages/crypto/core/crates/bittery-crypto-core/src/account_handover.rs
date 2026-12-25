//! Hands a whole Account to another program on the same Device, which has nothing of it yet: from the
//! desktop app to the browser extension at its first start (ADR 0004).
//!
//! The two have no common secret. So this keeps out whoever only listens in between, and nothing here
//! proves who has asked. That is why the app asks the person every time.

use crate::encryption::{decrypt, encrypt, EncryptedData};
use crate::error::CryptoError;
use crate::unlock_handover::HandoverKey;
use zeroize::Zeroizing;

const LABEL: &[u8] = b"bittery-account-handover-v1";

/// For whoever has the other half of `asked_with`. `asker` is the program that asks, as the one that
/// answers has verified it. Answers with the public key of this side and what is sealed.
pub fn seal_account(
    account: &str,
    asked_with: &str,
    asker: &str,
    request_id: &str,
) -> Result<(String, EncryptedData), CryptoError> {
    let own = HandoverKey::generate();
    let answered_with = own.public_key();
    let ends = [asked_with, &answered_with];
    let key = own.shared_key(LABEL, asked_with, ends, &[], &[asker, request_id])?;
    Ok((answered_with, encrypt(account, &*key)?))
}

/// Uses up the key of the request, so there is only one try.
pub fn open_account(
    own: HandoverKey,
    answered_with: &str,
    sealed: &EncryptedData,
    asker: &str,
    request_id: &str,
) -> Result<Zeroizing<String>, CryptoError> {
    let asked_with = own.public_key();
    let ends = [&*asked_with, answered_with];
    let key = own.shared_key(LABEL, answered_with, ends, &[], &[asker, request_id])?;
    Ok(Zeroizing::new(decrypt(sealed, &*key)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACCOUNT: &str = "everything about an account";

    #[test]
    fn whoever_asked_opens_the_answer() {
        let own = HandoverKey::generate();
        let asked_with = own.public_key();
        let (answered_with, sealed) = seal_account(ACCOUNT, &asked_with, "ext", "1").unwrap();
        let opened = open_account(own, &answered_with, &sealed, "ext", "1").unwrap();
        assert_eq!(*opened, ACCOUNT);
    }

    #[test]
    fn an_answer_for_anything_else_stays_closed() {
        for (asker, request_id, is_same_key, is_same_answer) in [
            ("other", "1", true, true),
            ("ext", "2", true, true),
            // The same letters, with another border between the two.
            ("ext1", "", true, true),
            ("ext", "1", false, true),
            ("ext", "1", true, false),
        ] {
            let own = HandoverKey::generate();
            let asked_with = own.public_key();
            let (answered_with, sealed) = seal_account(ACCOUNT, &asked_with, "ext", "1").unwrap();
            let own = match is_same_key {
                true => own,
                false => HandoverKey::generate(),
            };
            let answered_with = match is_same_answer {
                true => answered_with,
                false => HandoverKey::generate().public_key(),
            };
            open_account(own, &answered_with, &sealed, asker, request_id).unwrap_err();
        }
    }

    #[test]
    fn what_is_no_public_key_is_refused() {
        for wrong in ["", "AA==", "no base64"] {
            seal_account(ACCOUNT, wrong, "ext", "1").unwrap_err();
        }
    }
}
