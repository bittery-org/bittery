//! A key pair out of a signature of Windows Hello. Hello only signs, and only for the person. The same
//! signature gives the same key pair, so its private half is nowhere until they have answered, and its public
//! half seals without asking them.

use aws_lc_rs::signature::{UnparsedPublicKey, RSA_PKCS1_2048_8192_SHA256};
use hpke::{
    aead::AesGcm256,
    kdf::HkdfSha256,
    kem::{Kem as KemTrait, X25519HkdfSha256},
    Deserializable, OpModeR, OpModeS, Serializable,
};
use zeroize::Zeroizing;

type Kem = X25519HkdfSha256;
type PrivateKey = <Kem as KemTrait>::PrivateKey;
type PublicKey = <Kem as KemTrait>::PublicKey;
type EncappedKey = <Kem as KemTrait>::EncappedKey;

const LABEL: &[u8] = b"bittery-biometric-unlock-v1";
const ENCAPPED_BYTES: usize = 32;

/// What Hello signs for one key of one Account.
pub(super) fn challenge(account_id: &str, salt: &[u8; 32]) -> Vec<u8> {
    [LABEL, &[0], account_id.as_bytes(), &[0], salt].concat()
}

/// Whether Hello will sign the same way next time. A message has exactly one signature after PKCS#1 v1.5, so a
/// valid one is the one. `public_key` is an `RSAPublicKey` in DER.
pub(super) fn is_the_only_signature(public_key: &[u8], challenge: &[u8], signature: &[u8]) -> bool {
    let public_key = UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, public_key);
    public_key.verify(challenge, signature).is_ok()
}

pub(super) struct KeyPair {
    private: PrivateKey,
    pub(super) public: Vec<u8>,
}

impl KeyPair {
    pub(super) fn from_signature(signature: &[u8]) -> Self {
        let (private, public) = Kem::derive_keypair(signature);
        Self {
            private,
            public: public.to_bytes().to_vec(),
        }
    }

    pub(super) fn open(&self, account_id: &str, sealed: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
        let (encapped, sealed) = sealed.split_at_checked(ENCAPPED_BYTES)?;
        let opened = hpke::single_shot_open::<AesGcm256, HkdfSha256, Kem>(
            &OpModeR::Base,
            &self.private,
            &EncappedKey::from_bytes(encapped).ok()?,
            LABEL,
            sealed,
            account_id.as_bytes(),
        );
        opened.ok().map(Zeroizing::new)
    }
}

pub(super) fn seal(public: &[u8], account_id: &str, secret: &[u8]) -> Option<Vec<u8>> {
    let (encapped, sealed) = hpke::single_shot_seal::<AesGcm256, HkdfSha256, Kem>(
        &OpModeS::Base,
        &PublicKey::from_bytes(public).ok()?,
        LABEL,
        secret,
        account_id.as_bytes(),
    )
    .ok()?;
    Some([&encapped.to_bytes()[..], &sealed].concat())
}

#[cfg(test)]
mod tests {
    use super::*;
    use aws_lc_rs::{
        encoding::AsDer,
        rand::SystemRandom,
        rsa::{KeyPair as Hello, KeySize},
        signature::{KeyPair as _, RSA_PKCS1_SHA256, RSA_PSS_SHA256},
    };

    /// Signs like Windows Hello, without asking anybody.
    fn sign(hello: &Hello, message: &[u8]) -> Vec<u8> {
        let mut signature = vec![0; hello.public_modulus_len()];
        let random = SystemRandom::new();
        hello
            .sign(&RSA_PKCS1_SHA256, &random, message, &mut signature)
            .unwrap();
        signature
    }

    #[test]
    fn only_the_same_signature_opens_what_was_sealed_without_asking() {
        let hello = Hello::generate(KeySize::Rsa2048).unwrap();
        let message = challenge("lena", &[1; 32]);
        let pair = KeyPair::from_signature(&sign(&hello, &message));
        let sealed = seal(&pair.public, "lena", b"secret").unwrap();

        // Another start, and the same answer.
        let again = KeyPair::from_signature(&sign(&hello, &message));
        assert_eq!(**again.open("lena", &sealed).unwrap(), *b"secret");
        assert!(again.open("tom", &sealed).is_none());
        for place in [0, ENCAPPED_BYTES, sealed.len() - 1] {
            let mut changed = sealed.clone();
            changed[place] ^= 1;
            assert!(again.open("lena", &changed).is_none(), "{place}");
        }
        assert!(again.open("lena", &sealed[..ENCAPPED_BYTES - 1]).is_none());

        // Somebody has set up Windows Hello anew, or it signed something else.
        let anew = Hello::generate(KeySize::Rsa2048).unwrap();
        for signature in [
            sign(&anew, &message),
            sign(&hello, &challenge("lena", &[2; 32])),
            sign(&hello, &challenge("tom", &[1; 32])),
        ] {
            let other = KeyPair::from_signature(&signature);
            assert_ne!(other.public, pair.public);
            assert!(other.open("lena", &sealed).is_none());
        }
    }

    #[test]
    fn a_signature_that_changes_every_time_makes_no_key() {
        let hello = Hello::generate(KeySize::Rsa2048).unwrap();
        let public = hello.public_key().as_der().unwrap();
        let message = challenge("lena", &[1; 32]);
        let signature = sign(&hello, &message);
        assert!(is_the_only_signature(public.as_ref(), &message, &signature));
        assert!(!is_the_only_signature(
            public.as_ref(),
            b"another",
            &signature
        ));

        // Valid as well, and different every time.
        let mut salted = vec![0; hello.public_modulus_len()];
        let random = SystemRandom::new();
        hello
            .sign(&RSA_PSS_SHA256, &random, &message, &mut salted)
            .unwrap();
        assert!(!is_the_only_signature(public.as_ref(), &message, &salted));
    }
}
