//! Hands the Master Unlock Key of an Account to another program on the same Device that is signed in to
//! the Account as well: from the desktop app to the browser extension (ADR 0004).
//!
//! What stands in between sees every message and could change it. Both sides have the Secret Key of the
//! Account and never send it, so nobody else can open the answer or make one.

use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use hkdf::Hkdf;
use p256::elliptic_curve::{sec1::ToSec1Point, Generate};
use p256::{ecdh::diffie_hellman, PublicKey, SecretKey};
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::encryption::{decrypt, encrypt, EncryptedData};
use crate::error::CryptoError;
use crate::secret_key::validate_secret_key;
use crate::system_rng;

const LABEL: &[u8] = b"bittery-unlock-handover-v1";

/// What an answer is for. It opens for nothing else.
#[derive(Clone, Copy, Debug)]
pub struct Handover<'a> {
    /// The program that asks, as the one that answers has verified it.
    pub asker: &'a str,
    pub request_id: &'a str,
    pub server_url: &'a str,
    pub user_id: &'a str,
}

/// One side of one request. Whoever asks keeps it until the answer is there.
pub struct HandoverKey(SecretKey);

impl HandoverKey {
    pub fn generate() -> Self {
        Self(SecretKey::generate_from_rng(&mut system_rng()))
    }

    /// Base64 of the uncompressed point.
    pub fn public_key(&self) -> String {
        BASE64.encode(self.0.public_key().to_sec1_point(false))
    }
}

/// The Master Unlock Key for whoever has the other half of `asked_with` and the Secret Key. Answers with
/// the public key of this side and the sealed key.
pub fn seal_unlock_key(
    master_unlock_key: &[u8; 32],
    secret_key: &str,
    asked_with: &str,
    handover: Handover<'_>,
) -> Result<(String, EncryptedData), CryptoError> {
    let own = HandoverKey::generate();
    let answered_with = own.public_key();
    let ends = [asked_with, &answered_with];
    let key = derive(&own, asked_with, ends, secret_key, handover)?;
    let encoded = Zeroizing::new(BASE64.encode(master_unlock_key));
    Ok((answered_with, encrypt(&encoded, &*key)?))
}

/// Uses up the key of the request, so there is only one try.
pub fn open_unlock_key(
    own: HandoverKey,
    secret_key: &str,
    answered_with: &str,
    sealed: &EncryptedData,
    handover: Handover<'_>,
) -> Result<Zeroizing<[u8; 32]>, CryptoError> {
    let asked_with = own.public_key();
    let ends = [&asked_with, answered_with];
    let key = derive(&own, answered_with, ends, secret_key, handover)?;
    let encoded = Zeroizing::new(decrypt(sealed, &*key)?);
    let opened = Zeroizing::new(BASE64.decode(&*encoded)?);
    let opened = <[u8; 32]>::try_from(opened.as_slice());
    let opened = opened.map_err(|_| CryptoError::InvalidInput("no Master Unlock Key".into()))?;
    Ok(Zeroizing::new(opened))
}

fn derive(
    own: &HandoverKey,
    other: &str,
    ends: [&str; 2],
    secret_key: &str,
    handover: Handover<'_>,
) -> Result<Zeroizing<[u8; 32]>, CryptoError> {
    if !validate_secret_key(secret_key) {
        return Err(CryptoError::InvalidSecretKey);
    }
    let bound = [
        handover.asker,
        handover.request_id,
        handover.server_url,
        handover.user_id,
    ];
    own.shared_key(LABEL, other, ends, &[secret_key], &bound)
}

impl HandoverKey {
    /// `ends` are the public keys of the one that asks and the one that answers, in this order. Whoever
    /// does not know `known`, or uses the key for something else than what is `bound`, gets another one.
    pub(crate) fn shared_key(
        &self,
        label: &[u8],
        other: &str,
        ends: [&str; 2],
        known: &[&str],
        bound: &[&str],
    ) -> Result<Zeroizing<[u8; 32]>, CryptoError> {
        // Refuses whatever is no point of the curve.
        let other = PublicKey::from_sec1_bytes(&BASE64.decode(other)?)
            .map_err(|_| CryptoError::InvalidInput("no public key".into()))?;
        let shared = diffie_hellman(self.0.to_nonzero_scalar(), other.as_affine());
        let mut input = vec![shared.raw_secret_bytes().as_slice()];
        input.extend(known.iter().map(|part| part.as_bytes()));
        let input = Zeroizing::new(joined(&input)?);
        let mut info = vec![label, ends[0].as_bytes(), ends[1].as_bytes()];
        info.extend(bound.iter().map(|part| part.as_bytes()));
        let info = joined(&info)?;
        let mut key = Zeroizing::new([0u8; 32]);
        Hkdf::<Sha256>::new(None, &input)
            .expand(&info, &mut *key)
            .map_err(|error| CryptoError::KeyDerivation(error.to_string()))?;
        Ok(key)
    }
}

/// Each part after its length, so that nothing can move from one part to the next.
pub(crate) fn joined(parts: &[&[u8]]) -> Result<Vec<u8>, CryptoError> {
    // In one piece, because a vector that grows leaves copies behind.
    let mut joined = Vec::with_capacity(parts.iter().map(|part| 4 + part.len()).sum());
    for part in parts {
        let length = u32::try_from(part.len());
        let length = length.map_err(|_| CryptoError::InvalidInput("too long".into()))?;
        joined.extend_from_slice(&length.to_be_bytes());
        joined.extend_from_slice(part);
    }
    Ok(joined)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET_KEY: &str = "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2";
    const HANDOVER: Handover<'static> = Handover {
        asker: "extension-1",
        request_id: "request-1",
        server_url: "https://vault.example.test",
        user_id: "user-1",
    };

    fn asked() -> HandoverKey {
        HandoverKey(SecretKey::from_slice(&[0x11; 32]).unwrap())
    }

    #[test]
    fn whoever_asked_opens_the_answer() {
        let own = HandoverKey::generate();
        let asked_with = own.public_key();
        let (answered_with, sealed) =
            seal_unlock_key(&[7; 32], SECRET_KEY, &asked_with, HANDOVER).unwrap();
        let opened = open_unlock_key(own, SECRET_KEY, &answered_with, &sealed, HANDOVER);
        assert_eq!(*opened.unwrap(), [7; 32]);
    }

    /// Made with the crypto module of Node, with the private keys 0x11… and 0x22… and the IV 0x33….
    #[test]
    fn an_answer_that_another_implementation_made_opens() {
        let sealed = EncryptedData {
            ciphertext:
                "GuPXbRbIpPh7P4M/6bS9AkW33lXeLEf4KJ76GDwk9CBItZZPylbvTsPSSt/bvlTC1UvIunmk9UBO8y1/"
                    .into(),
            iv: "MzMzMzMzMzMzMzMz".into(),
            algorithm: "AES-GCM-AAD-V1".into(),
        };
        let answered_with = "BNZak5d8qj0bCBhS/1ennkZfFmBXcwS66tUF3TpIWJzzUBheiVNy32Ih6joTdVfkc/3bZ1XwW9UHw8Uz/OnJEoU=";
        let opened = open_unlock_key(asked(), SECRET_KEY, answered_with, &sealed, HANDOVER);
        assert_eq!(*opened.unwrap(), [0x44; 32]);
    }

    #[test]
    fn an_answer_for_anything_else_stays_closed() {
        let asked_with = asked().public_key();
        let (answered_with, sealed) =
            seal_unlock_key(&[7; 32], SECRET_KEY, &asked_with, HANDOVER).unwrap();
        let open = |secret_key: &str, answered_with: &str, handover| {
            open_unlock_key(asked(), secret_key, answered_with, &sealed, handover)
        };
        assert!(open(SECRET_KEY, &answered_with, HANDOVER).is_ok());

        let other_secret_key = "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ3";
        assert!(open(other_secret_key, &answered_with, HANDOVER).is_err());
        assert!(open("", &answered_with, HANDOVER).is_err());
        let somebody = HandoverKey::generate().public_key();
        assert!(open(SECRET_KEY, &somebody, HANDOVER).is_err());
        for other in [
            Handover {
                asker: "extension-2",
                ..HANDOVER
            },
            Handover {
                request_id: "request-2",
                ..HANDOVER
            },
            Handover {
                server_url: "https://other.example.test",
                ..HANDOVER
            },
            Handover {
                user_id: "user-2",
                ..HANDOVER
            },
            // The same letters, with another border between two parts.
            Handover {
                asker: "extension-1r",
                request_id: "equest-1",
                ..HANDOVER
            },
        ] {
            assert!(
                open(SECRET_KEY, &answered_with, other).is_err(),
                "{other:?}"
            );
        }
    }

    /// Somebody in between puts a public key of their own into the request.
    #[test]
    fn a_public_key_that_was_put_in_place_of_the_right_one_opens_nothing() {
        let somebody = HandoverKey::generate();
        let (answered_with, sealed) =
            seal_unlock_key(&[7; 32], SECRET_KEY, &somebody.public_key(), HANDOVER).unwrap();
        // They have everything but the Secret Key. The one that asked has everything but their key.
        let guessed = "A3-AAAAAA-AAAAAA-AAAAA-AAAAA-AAAAA";
        assert!(open_unlock_key(somebody, guessed, &answered_with, &sealed, HANDOVER).is_err());
        assert!(open_unlock_key(asked(), SECRET_KEY, &answered_with, &sealed, HANDOVER).is_err());
    }

    #[test]
    fn what_is_no_public_key_is_refused() {
        let off_the_curve = [&[4u8][..], &[1; 64]].concat();
        for wrong in [&[][..], &[0], &[4; 65], &off_the_curve] {
            let wrong = BASE64.encode(wrong);
            assert!(seal_unlock_key(&[7; 32], SECRET_KEY, &wrong, HANDOVER).is_err());
        }
    }
}
