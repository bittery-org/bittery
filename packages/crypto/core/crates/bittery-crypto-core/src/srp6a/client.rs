//! SRP-6a Client Implementation
//!
//! Client-side operations for Secure Remote Password authentication.

use hkdf::Hkdf;
use sha2::Sha256;
use zeroize::Zeroizing;

use super::bigint::SrpInt;
use super::params::{Protocol, RANDOM_BYTES};
use super::{Ephemeral, Session};
use crate::error::CryptoError;

const PRIVATE_KEY_INFO: &[u8] = b"bittery-srp-private-key-v1";

/// SRP Client for authentication
#[derive(Default)]
pub struct SrpClient {
    protocol: Protocol,
}

impl SrpClient {
    /// Generate a random salt for user registration
    pub fn generate_salt(&self) -> String {
        SrpInt::random(RANDOM_BYTES).to_hex()
    }

    /// Derive private key using standard SRP formula: x = H(s, H(I | ':' | p))
    ///
    /// The test vectors are made with it. A product takes `private_key_of`.
    #[cfg(test)]
    pub(super) fn derive_private_key(
        &self,
        salt: &str,
        username: &str,
        password: &str,
    ) -> Result<String, CryptoError> {
        let username = crate::identity::normalize_srp_username(username);
        let identity = self.protocol.hash_string(&format!("{username}:{password}"));
        let x = self
            .protocol
            .hash_values(&[&SrpInt::from_hex(salt)?, &identity]);
        Ok(x.to_hex())
    }

    /// The private key x, out of the auth key and the salt.
    ///
    /// Argon2id has done the slow work for the auth key already, and it has 256 random looking bits. So one
    /// step of HKDF is enough here.
    pub fn private_key_of(
        &self,
        salt: &str,
        auth_key: &[u8; 32],
    ) -> Result<Zeroizing<String>, CryptoError> {
        let mut private_key = Zeroizing::new([0u8; 32]);
        Hkdf::<Sha256>::new(Some(&hex::decode(salt)?), auth_key)
            .expand(PRIVATE_KEY_INFO, private_key.as_mut())
            .map_err(|error| CryptoError::KeyDerivation(error.to_string()))?;
        Ok(Zeroizing::new(hex::encode(private_key.as_ref())))
    }

    /// Derive verifier from private key: v = g^x mod N
    pub fn derive_verifier(&self, private_key: &str) -> Result<String, CryptoError> {
        let Protocol { n, g, .. } = &self.protocol;
        Ok(g.mod_pow(&SrpInt::from_hex(private_key)?, n).to_hex())
    }

    /// Generate client ephemeral key pair
    ///
    /// Returns (A, a) where A = g^a mod N
    pub fn generate_ephemeral(&self) -> Ephemeral {
        let Protocol { n, g, .. } = &self.protocol;
        let a = SrpInt::random(RANDOM_BYTES);
        Ephemeral {
            secret: a.to_hex(),
            public: g.mod_pow(&a, n).to_hex(),
        }
    }

    /// Derive session key and proof
    ///
    /// # Arguments
    /// * `client_secret_ephemeral` - Client's secret ephemeral (a)
    /// * `server_public_ephemeral` - Server's public ephemeral (B)
    /// * `salt` - User's salt
    /// * `server` - Which Server this proof is for. It takes the place of the username in RFC 5054, because
    ///   the attempt names the User already. Another Server cannot pass the proof on as its own.
    /// * `private_key` - User's private key (x)
    ///
    /// # Returns
    /// Session containing shared key (K) and client proof (M1)
    pub fn derive_session(
        &self,
        client_secret_ephemeral: &str,
        server_public_ephemeral: &str,
        salt: &str,
        server: &str,
        private_key: &str,
    ) -> Result<Session, CryptoError> {
        let Protocol { n, g, .. } = &self.protocol;
        let a = SrpInt::from_hex(client_secret_ephemeral)?;
        let big_b = SrpInt::from_hex(server_public_ephemeral)?;
        let s = SrpInt::from_hex(salt)?;
        let x = SrpInt::from_hex(private_key)?;

        // A = g^a mod N
        let big_a = g.mod_pow(&a, n);

        // B % N > 0
        if big_b.modulo(n).is_zero() {
            return Err(CryptoError::InvalidPublicEphemeral);
        }

        let u = self.protocol.scrambler(&big_a, &big_b)?;

        // S = (B - k * g^x)^(a + u*x) mod N
        let k_g_x = self
            .protocol
            .multiplier()
            .multiply(&g.mod_pow(&x, n))
            .modulo(n);
        let big_s = big_b
            .subtract_mod(&k_g_x, n)
            .mod_pow(&a.add(&u.multiply(&x)), n);

        // K = H(S)
        let big_k = self.protocol.hash_values(&[&big_s]);
        let big_m = self
            .protocol
            .client_proof(server, &s, &big_a, &big_b, &big_k);

        Ok(Session {
            key: big_k.to_hex(),
            proof: big_m.to_hex(),
        })
    }

    /// Verify server session proof
    ///
    /// # Arguments
    /// * `client_public_ephemeral` - Client's public ephemeral (A)
    /// * `client_session` - Client's session (K, M1)
    /// * `server_session_proof` - Server's proof (M2)
    pub fn verify_session(
        &self,
        client_public_ephemeral: &str,
        client_session: &Session,
        server_session_proof: &str,
    ) -> Result<(), CryptoError> {
        let expected = self.protocol.server_proof(
            &SrpInt::from_hex(client_public_ephemeral)?,
            &SrpInt::from_hex(&client_session.proof)?,
            &SrpInt::from_hex(&client_session.key)?,
        );
        if !SrpInt::from_hex(server_session_proof)?.equals(&expected) {
            return Err(CryptoError::InvalidSessionProof);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_salt() {
        let client = SrpClient::default();
        let salt1 = client.generate_salt();
        let salt2 = client.generate_salt();

        assert_ne!(salt1, salt2);
        assert_eq!(salt1.len(), 64); // 32 bytes = 64 hex chars
    }

    #[test]
    fn test_derive_verifier() {
        let client = SrpClient::default();
        let salt = client.generate_salt();
        let private_key = client.private_key_of(&salt, &[7; 32]).unwrap();
        let verifier = client.derive_verifier(&private_key).unwrap();

        // Verifier should be deterministic
        let verifier2 = client.derive_verifier(&private_key).unwrap();
        assert_eq!(verifier, verifier2);
    }

    #[test]
    fn test_generate_ephemeral() {
        let client = SrpClient::default();
        let ephemeral1 = client.generate_ephemeral();
        let ephemeral2 = client.generate_ephemeral();

        assert_ne!(ephemeral1.public, ephemeral2.public);
        assert_ne!(ephemeral1.secret, ephemeral2.secret);
    }

    #[test]
    fn a_number_that_no_server_sends_is_refused() {
        let client = SrpClient::default();
        let ephemeral = client.generate_ephemeral();
        let (salt, number) = ("ab".repeat(16), "ab".repeat(512));
        let session = |public: &str, salt: &str| {
            client.derive_session(&ephemeral.secret, public, salt, "", &"cd".repeat(32))
        };
        assert!(session(&number, &salt).is_ok());
        for public in [&number[1..], &format!("00{number}"), "", "abc", "zz"] {
            assert!(session(public, &salt).is_err());
        }
        assert!(session(&number, &salt[1..]).is_err());

        let session = session(&number, &salt).unwrap();
        for proof in ["abc", "", "zz"] {
            let verified = client.verify_session(&ephemeral.public, &session, proof);
            assert!(verified.is_err());
        }
    }

    #[test]
    fn a_private_key_needs_a_salt_in_hex() {
        let client = SrpClient::default();
        let result = client.private_key_of("ZZZZ", &[7; 32]);
        assert!(result.is_err());
    }

    /// Known-answer tests against RFC 5054 Appendix B (and, for the session key
    /// and proofs, RFC 2945 section 3). See `srp6a::test_vectors` for the exact
    /// provenance of every constant used here.
    ///
    /// These matter because the roundtrip tests above only prove that the
    /// client and the server agree with each other; they would keep passing if
    /// a bignum or padding regression moved both sides in the same direction.
    mod rfc_vectors {
        use super::*;
        use crate::srp6a::test_vectors as v;

        fn client() -> SrpClient {
            SrpClient {
                protocol: Protocol::of_the_vectors(),
            }
        }

        #[test]
        fn rfc5054_private_key_x_matches_vector() {
            let x = client()
                .derive_private_key(v::SALT, v::USERNAME, v::PASSWORD)
                .unwrap();
            assert_eq!(x, v::X);
        }

        #[test]
        fn rfc5054_verifier_matches_vector() {
            let verifier = client().derive_verifier(v::X).unwrap();
            assert_eq!(verifier, v::VERIFIER);
        }

        #[test]
        fn rfc5054_client_public_ephemeral_matches_vector() {
            let Protocol { n, g, .. } = client().protocol;
            // A = g^a mod N
            let big_a = g.mod_pow(&SrpInt::from_hex(v::CLIENT_SECRET).unwrap(), &n);
            assert_eq!(big_a.to_hex(), v::CLIENT_PUBLIC);
        }

        #[test]
        fn rfc5054_client_session_matches_vectors() {
            // Pins the client-side S = (B - k*g^x)^(a + u*x) mod N, because K is
            // H(PAD(S)) and a test in `params` anchors K to the RFC's premaster
            // secret.
            let session = client()
                .derive_session(
                    v::CLIENT_SECRET,
                    v::SERVER_PUBLIC,
                    v::SALT,
                    v::USERNAME,
                    v::X,
                )
                .unwrap();

            assert_eq!(session.key, v::SESSION_KEY);
            assert_eq!(session.proof, v::CLIENT_PROOF);
        }

        #[test]
        fn rfc5054_verify_session_accepts_vector_server_proof() {
            let session = Session {
                key: v::SESSION_KEY.to_string(),
                proof: v::CLIENT_PROOF.to_string(),
            };
            client()
                .verify_session(v::CLIENT_PUBLIC, &session, v::SERVER_PROOF)
                .expect("RFC vector server proof must verify");
        }

        #[test]
        fn rfc5054_verify_session_rejects_flipped_server_proof() {
            let session = Session {
                key: v::SESSION_KEY.to_string(),
                proof: v::CLIENT_PROOF.to_string(),
            };
            let mut tampered = v::SERVER_PROOF.to_string();
            tampered.replace_range(0..1, "c"); // 'b' -> 'c'
            let result = client().verify_session(v::CLIENT_PUBLIC, &session, &tampered);
            assert!(matches!(result, Err(CryptoError::InvalidSessionProof)));
        }
    }
}
