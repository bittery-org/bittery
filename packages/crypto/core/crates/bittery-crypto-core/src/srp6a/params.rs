//! What the client and the server calculate with: the group, the hash, and the values that both form.

use sha2::{Digest, Sha256};

use super::bigint::SrpInt;
use crate::error::CryptoError;
use crate::identity::normalize_srp_username;

/// The length of a salt and of a secret ephemeral number: as many bytes as the hash has.
pub(super) const RANDOM_BYTES: usize = 32;

pub(super) struct Protocol {
    /// Large safe prime N
    pub(super) n: SrpInt,
    /// Generator g, as long as N
    pub(super) g: SrpInt,
    hash: fn(&[u8]) -> Vec<u8>,
}

/// The 4096-bit group of RFC 5054 Appendix A with SHA-256.
impl Default for Protocol {
    fn default() -> Self {
        Self::new(PRIME_4096, 5, |data| Sha256::digest(data).to_vec())
    }
}

impl Protocol {
    /// The 1024-bit group with SHA-1, for which RFC 5054 publishes its test vectors.
    #[cfg(test)]
    pub(super) fn of_the_vectors() -> Self {
        Self::new(PRIME_1024, 2, |data| sha1::Sha1::digest(data).to_vec())
    }

    fn new(prime: &str, generator: u32, hash: fn(&[u8]) -> Vec<u8>) -> Self {
        let n = SrpInt::from_hex(prime).expect("the prime is written in hex");
        let g = SrpInt::with_length(generator.into(), n.to_hex().len());
        Self { n, g, hash }
    }

    /// k = H(N, PAD(g))
    pub(super) fn multiplier(&self) -> SrpInt {
        self.hash_values(&[&self.n, &self.g])
    }

    /// u = H(PAD(A), PAD(B))
    pub(super) fn scrambler(&self, big_a: &SrpInt, big_b: &SrpInt) -> Result<SrpInt, CryptoError> {
        let hex_length = self.n.to_hex().len();
        Ok(self.hash_values(&[&big_a.pad(hex_length)?, &big_b.pad(hex_length)?]))
    }

    /// M = H(H(N) xor H(g), H(I), s, A, B, K)
    pub(super) fn client_proof(
        &self,
        username: &str,
        salt: &SrpInt,
        big_a: &SrpInt,
        big_b: &SrpInt,
        big_k: &SrpInt,
    ) -> SrpInt {
        let group = self
            .hash_values(&[&self.n])
            .xor(&self.hash_values(&[&self.g]));
        let identity = self.hash_string(&normalize_srp_username(username));
        self.hash_values(&[&group, &identity, salt, big_a, big_b, big_k])
    }

    /// P = H(A, M, K)
    pub(super) fn server_proof(&self, big_a: &SrpInt, big_m: &SrpInt, big_k: &SrpInt) -> SrpInt {
        self.hash_values(&[big_a, big_m, big_k])
    }

    /// Hashes the numbers one after the other, each with all of its leading zeros.
    pub(super) fn hash_values(&self, values: &[&SrpInt]) -> SrpInt {
        let combined: String = values.iter().map(|value| value.to_hex()).collect();
        self.hash_bytes(&hex::decode(combined).expect("SrpInt::to_hex must produce valid hex"))
    }

    pub(super) fn hash_string(&self, input: &str) -> SrpInt {
        self.hash_bytes(input.as_bytes())
    }

    fn hash_bytes(&self, data: &[u8]) -> SrpInt {
        let hash = (self.hash)(data);
        SrpInt::with_length(num_bigint::BigUint::from_bytes_be(&hash), hash.len() * 2)
    }
}

// RFC 5054 Appendix A

#[cfg(test)]
const PRIME_1024: &str = "
EEAF0AB9 ADB38DD6 9C33F80A FA8FC5E8 60726187 75FF3C0B 9EA2314C
9C256576 D674DF74 96EA81D3 383B4813 D692C6E0 E0D5D8E2 50B98BE4
8E495C1D 6089DAD1 5DC7D7B4 6154D6B6 CE8EF4AD 69B15D49 82559B29
7BCF1885 C529F566 660E57EC 68EDBC3C 05726CC0 2FD4CBF4 976EAA9A
FD5138FE 8376435B 9FC61D2F C0EB06E3";

const PRIME_4096: &str = "
FFFFFFFF FFFFFFFF C90FDAA2 2168C234 C4C6628B 80DC1CD1 29024E08
8A67CC74 020BBEA6 3B139B22 514A0879 8E3404DD EF9519B3 CD3A431B
302B0A6D F25F1437 4FE1356D 6D51C245 E485B576 625E7EC6 F44C42E9
A637ED6B 0BFF5CB6 F406B7ED EE386BFB 5A899FA5 AE9F2411 7C4B1FE6
49286651 ECE45B3D C2007CB8 A163BF05 98DA4836 1C55D39A 69163FA8
FD24CF5F 83655D23 DCA3AD96 1C62F356 208552BB 9ED52907 7096966D
670C354E 4ABC9804 F1746C08 CA18217C 32905E46 2E36CE3B E39E772C
180E8603 9B2783A2 EC07A28F B5C55DF0 6F4C52C9 DE2BCBF6 95581718
3995497C EA956AE5 15D22618 98FA0510 15728E5A 8AAAC42D AD33170D
04507A33 A85521AB DF1CBA64 ECFB8504 58DBEF0A 8AEA7157 5D060C7D
B3970F85 A6E1E4C7 ABF5AE8C DB0933D7 1E8C94E0 4A25619D CEE3D226
1AD2EE6B F12FFA06 D98A0864 D8760273 3EC86A64 521F2B18 177B200C
BBE11757 7A615D6C 770988C0 BAD946E2 08E24FA0 74E5AB31 43DB5BFC
E0FD108E 4B82D120 A9210801 1A723C12 A787E6D7 88719A10 BDBA5B26
99C32718 6AF4E23C 1A946834 B6150BDA 2583E9CA 2AD44CE8 DBBBC2DB
04DE8EF9 2E8EFC14 1FBECAA6 287C5947 4E6BC05D 99B2964F A090C3A2
233BA186 515BE7ED 1F612970 CEE2D7AF B81BDD76 2170481C D0069127
D5B05AA9 93B4EA98 8D8FDDC1 86FFB7DC 90A6C08F 4DF435C9 34063199
FFFFFFFF FFFFFFFF";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::srp6a::test_vectors as v;

    #[test]
    fn the_primes_have_their_length() {
        assert_eq!(Protocol::default().n.to_hex().len(), 4096 / 4);
        assert_eq!(Protocol::of_the_vectors().n.to_hex().len(), 1024 / 4);
    }

    #[test]
    fn rfc5054_multiplier_k_matches_vector() {
        let protocol = Protocol::of_the_vectors();
        assert_eq!(protocol.multiplier().to_hex(), v::K_MULTIPLIER);

        // g = 2 encodes as a single byte, but k = H(N, PAD(g)) hashes it as
        // a full modulus-width value. Dropping the pad silently changes k
        // (and therefore B, S and every proof), so assert both directions.
        let unpadded_g = SrpInt::from_hex("02").unwrap();
        let without_pad = protocol.hash_values(&[&protocol.n, &unpadded_g]);
        assert_ne!(without_pad.to_hex(), v::K_MULTIPLIER);
    }

    #[test]
    fn rfc5054_scrambling_parameter_u_matches_vector() {
        let big_a = SrpInt::from_hex(v::CLIENT_PUBLIC).unwrap();
        let big_b = SrpInt::from_hex(v::SERVER_PUBLIC).unwrap();
        let u = Protocol::of_the_vectors().scrambler(&big_a, &big_b);
        assert_eq!(u.unwrap().to_hex(), v::U);
    }

    #[test]
    fn rfc5054_session_key_is_hash_of_the_premaster_secret() {
        // Ties the session-key vector back to RFC 5054's published premaster
        // secret, so `SESSION_KEY` is not an unanchored constant: it is
        // exactly H(PAD(S)) for the RFC's S.
        let big_s = SrpInt::from_hex(v::PREMASTER_SECRET).unwrap();
        let big_k = Protocol::of_the_vectors().hash_values(&[&big_s]).to_hex();
        assert_eq!(big_k, v::SESSION_KEY);

        // It starts with a zero digit. `to_hex` must keep it, otherwise the
        // 20-byte K fed into M1/M2 would change and both proofs with it.
        assert!(big_k.starts_with("01"));
        assert_eq!(big_k.len(), 40);
    }
}
