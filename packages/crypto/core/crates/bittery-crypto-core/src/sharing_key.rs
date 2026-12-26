//! The key pair of a person, and what others wrap for it.
//!
//! HPKE (RFC 9180) with X25519 and ML-KEM-768 together, so that what is wrapped stays secret as long as one
//! of the two holds. ADR 0019 has the choice, the formats and what they protect against.

use std::fmt::Write;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use hpke::{
    aead::AesGcm256,
    kdf::HkdfSha256,
    kem::{Kem as KemTrait, XWingRejectNonContrib},
    Deserializable, OpModeR, OpModeS, Serializable,
};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::encryption::generate_encryption_key;
use crate::error::CryptoError;
use crate::system_rng;

type Kem = XWingRejectNonContrib;
type Kdf = HkdfSha256;
type Aead = AesGcm256;

/// ML-KEM-768 before X25519, in public keys and in encapsulated ones.
const X25519_BYTES: usize = 32;
const ENCAPSULATED_BYTES: usize = 1120;
const VAULT_KEY_BYTES: usize = 32;
const TAG_BYTES: usize = 16;

const PUBLIC_KEY: Format = Format::new("BPK1-", 1216);
/// The seed that both private keys are made from.
const PRIVATE_KEY: Format = Format::new("BSK1-", 32);
const WRAPPED_KEY: Format = Format::new("BWK1-", ENCAPSULATED_BYTES + VAULT_KEY_BYTES + TAG_BYTES);

/// A name with a version, and the Base64 of a fixed number of bytes. There is one spelling for each value.
struct Format {
    name: &'static str,
    bytes: usize,
}

impl Format {
    const fn new(name: &'static str, bytes: usize) -> Self {
        Self { name, bytes }
    }

    const fn characters(&self) -> usize {
        self.name.len() + self.bytes.div_ceil(3) * 4
    }

    fn write(&self, bytes: &[u8]) -> String {
        // In one piece, because a text that grows leaves copies of a private key behind.
        let mut text = vec![0; self.characters()];
        let (name, encoded) = text.split_at_mut(self.name.len());
        name.copy_from_slice(self.name.as_bytes());
        let written = BASE64.encode_slice(bytes, encoded);
        assert_eq!(written, Ok(encoded.len()), "the bytes have another length");
        String::from_utf8(text).expect("Base64 is text")
    }

    fn read(&self, text: &str) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
        let encoded = text.strip_prefix(self.name);
        let encoded = encoded.filter(|_| text.len() == self.characters());
        // The error of the decoder would name a character of the key.
        let bytes = encoded.and_then(|encoded| BASE64.decode(encoded).ok());
        let bytes = bytes.map(Zeroizing::new);
        let bytes = bytes.filter(|bytes| bytes.len() == self.bytes);
        bytes.ok_or_else(|| invalid(self.name))
    }
}

fn invalid(what: &str) -> CryptoError {
    CryptoError::InvalidInput(format!("this is no valid {what} key"))
}

#[derive(Clone)]
pub struct SharingKeyPair {
    pub public_key: String,
    pub private_key: Zeroizing<String>,
}

// `Zeroizing` would show the private key.
impl std::fmt::Debug for SharingKeyPair {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SharingKeyPair")
            .field("public_key", &self.public_key)
            .field("private_key", &"[redacted]")
            .finish()
    }
}

pub fn generate_sharing_key_pair() -> Result<SharingKeyPair, CryptoError> {
    let seed = Zeroizing::new(generate_encryption_key());
    let private_key = Zeroizing::new(PRIVATE_KEY.write(&*seed));
    Ok(SharingKeyPair {
        public_key: public_key_from_private(&private_key)?,
        private_key,
    })
}

/// The own public key does not come from the Server but from here.
pub fn public_key_from_private(private_key: &str) -> Result<String, CryptoError> {
    let public_key = Kem::sk_to_pk(&read_private_key(private_key)?);
    Ok(PUBLIC_KEY.write(&public_key.to_bytes()))
}

/// Stands for a public key where people or Devices compare it.
pub fn public_key_fingerprint(public_key: &str) -> Result<String, CryptoError> {
    let public_key = read_public_key(public_key)?;
    let mut digest = Sha256::new();
    digest.update(b"bittery-recipient-key-v2\0");
    digest.update(public_key.to_bytes());
    let mut fingerprint = String::from("BVK2-");
    for byte in digest.finalize() {
        write!(fingerprint, "{byte:02X}").expect("String formatting is infallible");
    }
    Ok(fingerprint)
}

/// Whether something can be wrapped for this key.
pub fn is_public_key(text: &str) -> bool {
    read_public_key(text).is_ok()
}

/// Whether this has the form of a wrapped key. Only its recipient learns whether it opens.
pub fn is_wrapped_key(text: &str) -> bool {
    WRAPPED_KEY.read(text).is_ok()
}

/// It opens only with the private key and with the same `info`.
pub(crate) fn wrap_key(key: &[u8], public_key: &str, info: &[u8]) -> Result<String, CryptoError> {
    if key.len() != VAULT_KEY_BYTES {
        return Err(CryptoError::InvalidKeyLength {
            expected: VAULT_KEY_BYTES,
            actual: key.len(),
        });
    }
    let (encapsulated, sealed) = hpke::single_shot_seal_with_rng::<Aead, Kdf, Kem>(
        &OpModeS::Base,
        &read_public_key(public_key)?,
        info,
        key,
        &[],
        &mut system_rng(),
    )
    .map_err(|error| CryptoError::Encryption(error.to_string()))?;
    Ok(WRAPPED_KEY.write(&[&encapsulated.to_bytes()[..], &sealed].concat()))
}

pub(crate) fn unwrap_key(
    wrapped: &str,
    private_key: &str,
    info: &[u8],
) -> Result<Zeroizing<[u8; VAULT_KEY_BYTES]>, CryptoError> {
    let wrapped = WRAPPED_KEY.read(wrapped)?;
    let (encapsulated, sealed) = wrapped.split_at(ENCAPSULATED_BYTES);
    let failed = |error: hpke::HpkeError| CryptoError::Decryption(error.to_string());
    let opened = hpke::single_shot_open::<Aead, Kdf, Kem>(
        &OpModeR::Base,
        &read_private_key(private_key)?,
        &<Kem as KemTrait>::EncappedKey::from_bytes(encapsulated).map_err(failed)?,
        info,
        sealed,
        &[],
    );
    let opened = Zeroizing::new(opened.map_err(failed)?);
    let mut key = Zeroizing::new([0; VAULT_KEY_BYTES]);
    // The length of what was wrapped follows from that of the whole.
    key.copy_from_slice(&opened);
    Ok(key)
}

fn read_private_key(text: &str) -> Result<<Kem as KemTrait>::PrivateKey, CryptoError> {
    let seed = PRIVATE_KEY.read(text)?;
    <Kem as KemTrait>::PrivateKey::from_bytes(&seed).map_err(|_| invalid(PRIVATE_KEY.name))
}

fn read_public_key(text: &str) -> Result<<Kem as KemTrait>::PublicKey, CryptoError> {
    let bytes = PUBLIC_KEY.read(text)?;
    let x25519 = bytes.last_chunk::<X25519_BYTES>();
    // The library checks the part of ML-KEM.
    x25519
        .filter(|key| is_x25519_key(key))
        .and_then(|_| <Kem as KemTrait>::PublicKey::from_bytes(&bytes).ok())
        .ok_or_else(|| invalid(PUBLIC_KEY.name))
}

/// A number below 2^255 - 19 that does not lead to the same secret, zero, for everybody. ML-KEM alone would
/// accept a key of nothing but zeros, and anybody could open what is wrapped for that one.
fn is_x25519_key(key: &[u8; X25519_BYTES]) -> bool {
    let [lowest, middle @ .., highest] = key;
    let is_reduced = *highest < 0x7f
        || (*highest == 0x7f && (*lowest < 0xed || middle.iter().any(|byte| *byte != 0xff)));
    // Every private key gives zero with such a point, so any will do.
    is_reduced && x25519_dalek::x25519([0; X25519_BYTES], *key) != [0; X25519_BYTES]
}

#[cfg(test)]
mod tests {
    use super::*;
    use hpke::aead::ChaCha20Poly1305;
    use hpke::rand_core::{TryCryptoRng, TryRng};
    use std::convert::Infallible;

    const INFO: &[u8] = b"what both sides know";

    fn pair() -> SharingKeyPair {
        generate_sharing_key_pair().unwrap()
    }

    /// The value of a name in the vector that Go made, see `format_vectors`.
    fn bytes_of(text: &str) -> Vec<u8> {
        BASE64.decode(&text[5..]).unwrap()
    }

    #[test]
    fn a_wrapped_key_opens_with_its_private_key_and_the_same_info() {
        let (own, other) = (pair(), pair());
        let wrapped = wrap_key(&[7; 32], &own.public_key, INFO).unwrap();
        assert_eq!(
            *unwrap_key(&wrapped, &own.private_key, INFO).unwrap(),
            [7; 32]
        );
        assert!(unwrap_key(&wrapped, &other.private_key, INFO).is_err());
        assert!(unwrap_key(&wrapped, &own.private_key, b"something else").is_err());
        assert_ne!(wrapped, wrap_key(&[7; 32], &own.public_key, INFO).unwrap());
    }

    #[test]
    fn only_a_key_of_32_bytes_is_wrapped() {
        for length in [0, 31, 33] {
            assert!(wrap_key(&vec![1; length], &pair().public_key, INFO).is_err());
        }
    }

    #[test]
    fn every_changed_byte_keeps_a_wrapped_key_closed() {
        let own = pair();
        let wrapped = bytes_of(&wrap_key(&[7; 32], &own.public_key, INFO).unwrap());
        // In both halves of the encapsulated key, in the sealed one and in the tag.
        for place in [0, 1087, 1088, 1119, 1120, 1151, 1152, 1167] {
            let mut changed = wrapped.clone();
            changed[place] ^= 1;
            let changed = WRAPPED_KEY.write(&changed);
            assert!(
                unwrap_key(&changed, &own.private_key, INFO).is_err(),
                "{place}"
            );
        }
    }

    #[test]
    fn each_format_has_one_length_and_one_spelling() {
        let own = pair();
        let wrapped = wrap_key(&[7; 32], &own.public_key, INFO).unwrap();
        type Check = fn(&str) -> bool;
        let is_private: Check = |text| public_key_from_private(text).is_ok();
        for (text, characters, is_valid) in [
            (&own.public_key, 1629, is_public_key as Check),
            (&*own.private_key, 49, is_private),
            (&wrapped, 1565, is_wrapped_key),
        ] {
            assert_eq!(text.len(), characters);
            assert!(is_valid(text));
            let (name, encoded) = text.split_at(5);
            let bytes = bytes_of(text);
            let unpadded = encoded.trim_end_matches('=');
            // The last character before the padding has bits that belong to no byte.
            let (rest, last) = unpadded.split_at(unpadded.len() - 1);
            let next = char::from(last.as_bytes()[0] + 1);
            let mut foreign = vec![
                String::new(),
                encoded.to_owned(),
                name.to_owned(),
                format!("{name}{unpadded}"),
                format!(
                    "{name}{rest}{next}{}",
                    "=".repeat(encoded.len() - unpadded.len())
                ),
                format!("{text}\n"),
                format!(" {text}"),
                format!("{text}="),
                text.replacen('1', "2", 1),
                text.to_lowercase(),
                format!("{name}{}", BASE64.encode(&bytes[1..])),
                format!("{name}{}", BASE64.encode([&bytes[..], &[0]].concat())),
            ];
            let mut broken = encoded.to_owned();
            broken.replace_range(8..9, "\n");
            foreign.push(format!("{name}{broken}"));
            for foreign in foreign {
                assert!(!is_valid(&foreign), "{foreign:?}");
            }
        }
        // None of them passes for another.
        assert!(!is_public_key(&wrapped) && !is_wrapped_key(&own.public_key));
        assert!(public_key_from_private(&own.public_key).is_err());
    }

    #[test]
    fn a_public_key_that_anybody_could_open_is_refused() {
        let valid = bytes_of(&pair().public_key);
        let with_x25519 = |x25519: [u8; 32]| {
            let mut key = valid.clone();
            key[1184..].copy_from_slice(&x25519);
            PUBLIC_KEY.write(&key)
        };
        let number = |lowest: u8, middle: u8, highest: u8| {
            let mut number = [middle; 32];
            (number[0], number[31]) = (lowest, highest);
            number
        };
        assert!(is_public_key(&with_x25519(number(9, 0, 0))));

        // The points of small order, as RFC 7748 and its implementations list them.
        let of_order_8 = [
            "e0eb7a7c3b41b8ae1656e3faf19fc46ada098deb9c32b1fd866205165f49b800",
            "5f9c95bca3508c24b1d0b1559c83ef5b04445cc4581c8e86d8224eddd09f1157",
        ];
        let of_order_8 = of_order_8.map(|point| hex::decode(point).unwrap().try_into().unwrap());
        for small in [number(0, 0, 0), number(1, 0, 0), number(0xec, 0xff, 0x7f)]
            .into_iter()
            .chain(of_order_8)
        {
            assert!(!is_public_key(&with_x25519(small)), "{small:?}");
        }
        // The same numbers and an ordinary one, but not reduced.
        for more in [
            number(0xed, 0xff, 0x7f),
            number(0xf6, 0xff, 0x7f),
            number(9, 0, 0x80),
        ] {
            assert!(!is_public_key(&with_x25519(more)), "{more:?}");
        }

        // `hpke` would wrap for this one, and a Device must not remember it either.
        let zeros = PUBLIC_KEY.write(&[0; 1216]);
        assert!(!is_public_key(&zeros));
        assert!(public_key_fingerprint(&zeros).is_err());
        assert!(wrap_key(&[7; 32], &zeros, INFO).is_err());
        // A coefficient of ML-KEM above its modulus.
        let mut too_large = valid.clone();
        too_large[..3].fill(0xff);
        assert!(!is_public_key(&PUBLIC_KEY.write(&too_large)));
        assert!(wrap_key(&[7; 32], &PUBLIC_KEY.write(&too_large), INFO).is_err());
    }

    #[test]
    fn an_encapsulated_key_that_leads_to_zero_is_refused() {
        let own = pair();
        let mut wrapped = bytes_of(&wrap_key(&[7; 32], &own.public_key, INFO).unwrap());
        wrapped[1088..1120].fill(0);
        let error = unwrap_key(&WRAPPED_KEY.write(&wrapped), &own.private_key, INFO).unwrap_err();
        let refused = CryptoError::Decryption(hpke::HpkeError::DecapError.to_string());
        assert_eq!(error.to_string(), refused.to_string());
    }

    #[test]
    fn a_fingerprint_stands_for_one_public_key() {
        let own = pair();
        let fingerprint = public_key_fingerprint(&own.public_key).unwrap();
        assert_eq!(fingerprint.len(), 69); // The name and all 256 bits.
        let derived = public_key_from_private(&own.private_key).unwrap();
        assert_eq!(fingerprint, public_key_fingerprint(&derived).unwrap());
        let other = public_key_fingerprint(&pair().public_key).unwrap();
        assert_ne!(fingerprint, other);
        assert!(public_key_fingerprint("not a key").is_err());
    }

    #[test]
    fn neither_debug_nor_an_error_shows_a_private_key() {
        let own = pair();
        let shown = format!("{own:?}");
        assert!(shown.contains("[redacted]") && shown.contains(&own.public_key));
        assert!(!shown.contains(&own.private_key[5..]));

        let mut broken = own.private_key.to_string();
        broken.replace_range(20..21, "~");
        let error = public_key_from_private(&broken).unwrap_err().to_string();
        assert_eq!(error, "Invalid input: this is no valid BSK1- key");
    }

    /// Gives out what a vector says instead of random bytes.
    struct Fixed(Vec<u8>);

    impl TryRng for Fixed {
        type Error = Infallible;
        fn try_next_u32(&mut self) -> Result<u32, Infallible> {
            unreachable!("only bytes are drawn")
        }
        fn try_next_u64(&mut self) -> Result<u64, Infallible> {
            unreachable!("only bytes are drawn")
        }
        fn try_fill_bytes(&mut self, bytes: &mut [u8]) -> Result<(), Infallible> {
            bytes.copy_from_slice(&self.0);
            Ok(())
        }
    }

    impl TryCryptoRng for Fixed {}

    fn hex_of(vector: &serde_json::Value, name: &str) -> Vec<u8> {
        hex::decode(vector[name].as_str().unwrap()).unwrap()
    }

    /// draft-connolly-cfrg-xwing-kem-11, appendix C.
    #[test]
    fn the_kem_agrees_with_the_vectors_of_its_draft() {
        let vectors: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("vectors/x_wing.json")).unwrap();
        assert_eq!(vectors.len(), 3);
        for vector in &vectors {
            let private_key = PRIVATE_KEY.write(&hex_of(vector, "sk"));
            let public_key = public_key_from_private(&private_key).unwrap();
            assert_eq!(bytes_of(&public_key), hex_of(vector, "pk"));

            let public_key = read_public_key(&public_key).unwrap();
            let mut rng = Fixed(hex_of(vector, "eseed"));
            let (secret, encapsulated) = Kem::encap_with_rng(&public_key, None, &mut rng).unwrap();
            assert_eq!(encapsulated.to_bytes()[..], hex_of(vector, "ct"));
            assert_eq!(secret.0[..], hex_of(vector, "ss"));

            let private_key = read_private_key(&private_key).unwrap();
            let secret = Kem::decap(&private_key, None, &encapsulated).unwrap();
            assert_eq!(secret.0[..], hex_of(vector, "ss"));
        }
    }

    /// draft-ietf-hpke-pq-05, appendix A.5. It has another AEAD than ours, and covers everything before that.
    /// `format_vectors` has one for the whole suite.
    #[test]
    fn the_key_schedule_agrees_with_the_vector_of_its_draft() {
        let vector: serde_json::Value =
            serde_json::from_str(include_str!("vectors/hpke_pq_a5.json")).unwrap();
        // The draft writes this one text in hexadecimal twice.
        let info = hex_of(&vector, "info");
        let message = &vector["encryption"];
        let (aad, sealed) = (hex_of(message, "aad"), hex_of(message, "ct"));

        let public_key = PUBLIC_KEY.write(&hex_of(&vector, "pkRm"));
        let mut rng = Fixed(hex_of(&vector, "ikmE"));
        let (encapsulated, mut sender) = hpke::setup_sender_with_rng::<ChaCha20Poly1305, Kdf, Kem>(
            &OpModeS::Base,
            &read_public_key(&public_key).unwrap(),
            &info,
            &mut rng,
        )
        .unwrap();
        assert_eq!(encapsulated.to_bytes()[..], hex_of(&vector, "enc"));
        let plain = hex_of(message, "pt");
        assert_eq!(sender.seal(&plain, &aad).unwrap(), sealed);

        let private_key = PRIVATE_KEY.write(&hex_of(&vector, "skRm"));
        let opened = hpke::single_shot_open::<ChaCha20Poly1305, Kdf, Kem>(
            &OpModeR::Base,
            &read_private_key(&private_key).unwrap(),
            &encapsulated,
            &info,
            &sealed,
            &aad,
        );
        assert_eq!(opened.unwrap(), plain);
    }
}
