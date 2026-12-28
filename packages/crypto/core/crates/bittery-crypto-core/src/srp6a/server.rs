//! SRP-6a Server Implementation
//!
//! Server-side operations for Secure Remote Password authentication.

use super::bigint::SrpInt;
use super::params::{Protocol, RANDOM_BYTES};
use super::{Ephemeral, Session};
use crate::error::CryptoError;

/// SRP Server for authentication
#[derive(Default)]
pub struct SrpServer {
    protocol: Protocol,
}

impl SrpServer {
    /// Generate server ephemeral key pair
    ///
    /// # Arguments
    /// * `verifier` - User's verifier (v)
    ///
    /// # Returns
    /// Server ephemeral (B, b)
    pub fn generate_ephemeral(&self, verifier: &str) -> Result<Ephemeral, CryptoError> {
        let v = SrpInt::from_hex(verifier)?;
        let b = SrpInt::random(RANDOM_BYTES);
        Ok(Ephemeral {
            secret: b.to_hex(),
            public: self.public_ephemeral(&b, &v).to_hex(),
        })
    }

    /// The same from a secret b that the caller has derived, so that nobody has to store one
    ///
    /// # Arguments
    /// * `secret` - Server's secret ephemeral (b), as random as one of `generate_ephemeral`
    /// * `verifier` - User's verifier (v)
    pub fn ephemeral_from(
        &self,
        secret: &[u8; RANDOM_BYTES],
        verifier: &str,
    ) -> Result<Ephemeral, CryptoError> {
        let v = SrpInt::from_hex(verifier)?;
        let b = SrpInt::from_hex(&hex::encode(secret))?;
        Ok(Ephemeral {
            secret: b.to_hex(),
            public: self.public_ephemeral(&b, &v).to_hex(),
        })
    }

    /// B = kv + g^b mod N
    fn public_ephemeral(&self, b: &SrpInt, v: &SrpInt) -> SrpInt {
        let Protocol { n, g, .. } = &self.protocol;
        let kv = self.protocol.multiplier().multiply(v).modulo(n);
        kv.add(&g.mod_pow(b, n)).modulo(n)
    }

    /// Derive session key and verify client proof
    ///
    /// # Arguments
    /// * `server_secret_ephemeral` - Server's secret ephemeral (b)
    /// * `client_public_ephemeral` - Client's public ephemeral (A)
    /// * `salt` - User's salt
    /// * `server` - Which Server this is, as the client names it in its proof
    /// * `verifier` - User's verifier (v)
    /// * `client_session_proof` - Client's proof (M1)
    ///
    /// # Returns
    /// Session containing shared key (K) and server proof (M2)
    pub fn derive_session(
        &self,
        server_secret_ephemeral: &str,
        client_public_ephemeral: &str,
        salt: &str,
        server: &str,
        verifier: &str,
        client_session_proof: &str,
    ) -> Result<Session, CryptoError> {
        let n = &self.protocol.n;
        let b = SrpInt::from_hex(server_secret_ephemeral)?;
        let big_a = SrpInt::from_hex(client_public_ephemeral)?;
        let s = SrpInt::from_hex(salt)?;
        let v = SrpInt::from_hex(verifier)?;
        let big_b = self.public_ephemeral(&b, &v);

        // A % N > 0
        if big_a.modulo(n).is_zero() {
            return Err(CryptoError::InvalidPublicEphemeral);
        }

        // S = (A * v^u)^b mod N
        let u = self.protocol.scrambler(&big_a, &big_b)?;
        let a_v_u = big_a.multiply(&v.mod_pow(&u, n)).modulo(n);
        let big_s = a_v_u.mod_pow(&b, n);

        // K = H(S)
        let big_k = self.protocol.hash_values(&[&big_s]);
        let expected_m = self
            .protocol
            .client_proof(server, &s, &big_a, &big_b, &big_k);
        if !SrpInt::from_hex(client_session_proof)?.equals(&expected_m) {
            return Err(CryptoError::InvalidSessionProof);
        }

        Ok(Session {
            key: big_k.to_hex(),
            proof: self
                .protocol
                .server_proof(&big_a, &expected_m, &big_k)
                .to_hex(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::client::SrpClient;
    use super::*;

    #[test]
    fn a_number_that_no_client_sends_is_refused() {
        let server = SrpServer::default();
        let verifier = "ab".repeat(512);
        let ephemeral = server.generate_ephemeral(&verifier).unwrap();
        for public in ["abc".to_string(), "ab".repeat(513), String::new()] {
            let salt = "ab".repeat(16);
            let session = server.derive_session(
                &ephemeral.secret,
                &public,
                &salt,
                "",
                &verifier,
                &"ab".repeat(32),
            );
            assert!(!matches!(
                session,
                Ok(_) | Err(CryptoError::InvalidSessionProof)
            ));
        }
    }

    #[test]
    fn test_full_srp_flow() {
        let client = SrpClient::default();
        let server = SrpServer::default();

        let name = "origin:https://bittery.example.com";
        // Registration: Client generates salt and verifier
        let salt = client.generate_salt();
        let private_key = client.private_key_of(&salt, &[7; 32]).unwrap();
        let verifier = client.derive_verifier(&private_key).unwrap();

        // Login Step 1: Client generates ephemeral
        let client_ephemeral = client.generate_ephemeral();

        // Login Step 2: Server generates ephemeral
        let server_ephemeral = server.generate_ephemeral(&verifier).unwrap();

        // Login Step 3: Client derives session
        let client_session = client
            .derive_session(
                &client_ephemeral.secret,
                &server_ephemeral.public,
                &salt,
                name,
                &private_key,
            )
            .expect("Client session derivation failed");

        // Login Step 4: Server verifies client proof and derives session
        let server_session = server
            .derive_session(
                &server_ephemeral.secret,
                &client_ephemeral.public,
                &salt,
                name,
                &verifier,
                &client_session.proof,
            )
            .expect("Server session derivation failed");

        // Both should have the same session key
        assert_eq!(client_session.key, server_session.key);

        // Login Step 5: Client verifies server proof
        client
            .verify_session(
                &client_ephemeral.public,
                &client_session,
                &server_session.proof,
            )
            .expect("Server proof verification failed");
    }

    #[test]
    fn test_full_srp_flow_nfkc_normalizes_username() {
        let client = SrpClient::default();
        let server = SrpServer::default();
        let nfc_username = "müller@example.com";
        let nfd_username = "mu\u{0308}ller@example.com";
        let password = "secretpassword123";

        let salt = client.generate_salt();
        let registration_private_key = client
            .derive_private_key(&salt, nfd_username, password)
            .unwrap();
        let verifier = client.derive_verifier(&registration_private_key).unwrap();

        let login_private_key = client
            .derive_private_key(&salt, nfc_username, password)
            .unwrap();
        let client_ephemeral = client.generate_ephemeral();
        let server_ephemeral = server.generate_ephemeral(&verifier).unwrap();
        let client_session = client
            .derive_session(
                &client_ephemeral.secret,
                &server_ephemeral.public,
                &salt,
                nfc_username,
                &login_private_key,
            )
            .unwrap();
        let server_session = server
            .derive_session(
                &server_ephemeral.secret,
                &client_ephemeral.public,
                &salt,
                nfd_username,
                &verifier,
                &client_session.proof,
            )
            .unwrap();

        assert_eq!(client_session.key, server_session.key);
        client
            .verify_session(
                &client_ephemeral.public,
                &client_session,
                &server_session.proof,
            )
            .unwrap();
    }

    #[test]
    fn test_wrong_password_fails() {
        let client = SrpClient::default();
        let server = SrpServer::default();

        let name = "origin:https://bittery.example.com";

        // Register with correct password
        let salt = client.generate_salt();
        let correct_private_key = client.private_key_of(&salt, &[7; 32]).unwrap();
        let verifier = client.derive_verifier(&correct_private_key).unwrap();

        // Try to login with wrong password
        let wrong_private_key = client.private_key_of(&salt, &[8; 32]).unwrap();
        let client_ephemeral = client.generate_ephemeral();
        let server_ephemeral = server.generate_ephemeral(&verifier).unwrap();

        let client_session = client
            .derive_session(
                &client_ephemeral.secret,
                &server_ephemeral.public,
                &salt,
                name,
                &wrong_private_key,
            )
            .expect("Client session derivation should succeed");

        // Server should reject the proof
        let result = server.derive_session(
            &server_ephemeral.secret,
            &client_ephemeral.public,
            &salt,
            name,
            &verifier,
            &client_session.proof,
        );

        assert!(matches!(result, Err(CryptoError::InvalidSessionProof)));
    }

    /// Somebody signs in at a Server that passes everything on to the one where the Account is.
    #[test]
    fn a_proof_for_one_server_does_not_open_another() {
        let (client, server) = (SrpClient::default(), SrpServer::default());
        let salt = client.generate_salt();
        let private_key = client.private_key_of(&salt, &[7; 32]).unwrap();
        let verifier = client.derive_verifier(&private_key).unwrap();
        let ours = client.generate_ephemeral();
        let theirs = server.generate_ephemeral(&verifier).unwrap();
        let passed_on = |typed: &str| {
            let session =
                client.derive_session(&ours.secret, &theirs.public, &salt, typed, &private_key);
            server.derive_session(
                &theirs.secret,
                &ours.public,
                &salt,
                "origin:https://bittery.example.com",
                &verifier,
                &session.unwrap().proof,
            )
        };
        assert!(passed_on("origin:https://bittery.example.com").is_ok());
        for other in ["origin:https://bittery.example.org", ""] {
            let refused = passed_on(other);
            assert!(matches!(refused, Err(CryptoError::InvalidSessionProof)));
        }
    }

    #[test]
    fn test_generate_ephemeral_invalid_verifier_returns_error() {
        let server = SrpServer::default();
        let result = server.generate_ephemeral("ZZZZ");
        assert!(result.is_err());
    }

    /// Server-side known-answer tests against RFC 5054 Appendix B (and RFC 2945
    /// section 3 for K/M1/M2). See `srp6a::test_vectors` for provenance.
    mod rfc_vectors {
        use super::*;
        use crate::srp6a::test_vectors as v;

        fn server() -> SrpServer {
            SrpServer {
                protocol: Protocol::of_the_vectors(),
            }
        }

        #[test]
        fn rfc5054_server_public_ephemeral_matches_vector() {
            let big_b = server().public_ephemeral(
                &SrpInt::from_hex(v::SERVER_SECRET).unwrap(),
                &SrpInt::from_hex(v::VERIFIER).unwrap(),
            );
            assert_eq!(big_b.to_hex(), v::SERVER_PUBLIC);
        }

        #[test]
        fn an_ephemeral_from_given_bytes_matches_the_vector() {
            let secret = hex::decode(v::SERVER_SECRET).unwrap().try_into().unwrap();
            let ephemeral = server().ephemeral_from(&secret, v::VERIFIER).unwrap();
            assert_eq!(ephemeral.public, v::SERVER_PUBLIC);
            assert_eq!(ephemeral.secret, v::SERVER_SECRET);
        }

        #[test]
        fn rfc5054_server_session_matches_vectors() {
            // The server recomputes B internally from (b, v). The client proof
            // fed in here was computed over the RFC's B, so acceptance also
            // proves the recomputed B and the server-side
            // S = (A * v^u)^b mod N match the RFC values.
            let session = server()
                .derive_session(
                    v::SERVER_SECRET,
                    v::CLIENT_PUBLIC,
                    v::SALT,
                    v::USERNAME,
                    v::VERIFIER,
                    v::CLIENT_PROOF,
                )
                .expect("RFC vector client proof must verify");

            assert_eq!(session.key, v::SESSION_KEY);
            assert_eq!(session.proof, v::SERVER_PROOF);
        }

        #[test]
        fn rfc5054_server_rejects_flipped_client_proof() {
            let mut tampered = v::CLIENT_PROOF.to_string();
            tampered.replace_range(0..1, "7"); // '6' -> '7'
            let result = server().derive_session(
                v::SERVER_SECRET,
                v::CLIENT_PUBLIC,
                v::SALT,
                v::USERNAME,
                v::VERIFIER,
                &tampered,
            );
            assert!(matches!(result, Err(CryptoError::InvalidSessionProof)));
        }
    }
}
