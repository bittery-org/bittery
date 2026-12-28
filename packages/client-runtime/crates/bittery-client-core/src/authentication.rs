use crate::{
    auth_http::AuthHttpClient,
    server_address::DoorSecret,
    server_contract::{
        AuthVaultKeyResponse, FinishLoginRequest, LoginUserResponse, PasswordProofRequest,
        StartLoginRequest, TravelModeResponse,
    },
    RequestCancellation, RuntimeError, RuntimeErrorCode,
};
use bittery_crypto_core::{
    derive_keys, normalize_email,
    srp6a::{Ephemeral, Session},
    validate_kdf_profile, validate_secret_key, KdfProfile, SrpClient,
};
use zeroize::Zeroizing;

pub(crate) fn srp_client() -> SrpClient {
    SrpClient::default()
}

/// Credentials and local downgrade evidence for one complete authentication ceremony.
pub(crate) struct AuthenticationInput<'input> {
    pub(crate) email: &'input str,
    pub(crate) master_password: &'input str,
    pub(crate) secret_key: &'input str,
    pub(crate) pinned_kdf_profile: Option<&'input KdfProfile>,
    /// The Session that this Device has already. The Server does not count what strangers do against it.
    pub(crate) session: Option<&'input str>,
}

/// A result is constructible only after every remote proof and authenticated follow-up succeeds.
/// It deliberately has no `Debug` implementation because it owns live key and Session material.
pub(crate) struct VerifiedAuthentication {
    pub(crate) normalized_server_url: String,
    pub(crate) door: Option<DoorSecret>,
    pub(crate) kdf_profile: KdfProfile,
    pub(crate) auth_key: Zeroizing<[u8; 32]>,
    pub(crate) master_unlock_key: Zeroizing<[u8; 32]>,
    pub(crate) token: Zeroizing<String>,
    pub(crate) session_id: String,
    pub(crate) expires_at: String,
    pub(crate) user: LoginUserResponse,
    pub(crate) vault_keys: Vec<AuthVaultKeyResponse>,
    pub(crate) travel_mode: TravelModeResponse,
}

/// One transient pre-finish SRP exchange, without a Server Session or installation authority.
pub(crate) struct PreparedPasswordProof {
    pub(crate) attempt_id: String,
    pub(crate) client_public_key: String,
    client_session: Session,
    kdf_profile: KdfProfile,
    auth_key: Zeroizing<[u8; 32]>,
    master_unlock_key: Zeroizing<[u8; 32]>,
    srp: SrpClient,
}

impl PreparedPasswordProof {
    pub(crate) fn client_proof(&self) -> &str {
        &self.client_session.proof
    }
}

/// As `SECURITY.md` says.
const MIN_SALT_BYTES: usize = 16;

/// What the Server answers to the beginning of a sign-in, with what the proof needs of this side.
struct Challenge {
    srp: SrpClient,
    server_name: String,
    client_ephemeral: Ephemeral,
    attempt_id: String,
    salt: String,
    server_public_key: String,
    kdf_profile: KdfProfile,
}

impl Challenge {
    async fn ask_for(
        http: &AuthHttpClient<'_>,
        email: &str,
        session: Option<&str>,
        cancellation: RequestCancellation,
    ) -> Result<Self, RuntimeError> {
        let srp = srp_client();
        // The proof is for this Server alone, so one that only passes it on gets nowhere with it.
        let server_name = http.server_name();
        let client_ephemeral = srp.generate_ephemeral();
        let attempt = http
            .start_login(
                &StartLoginRequest {
                    email: email.to_owned(),
                    client_public_key: client_ephemeral.public.clone(),
                    server_name: server_name.clone(),
                },
                session,
                cancellation.clone(),
            )
            .await?;
        ensure_not_cancelled(&cancellation)?;

        // Checked conversion is part of treating the Server profile as untrusted wire input.
        let number = |value: i32| {
            u32::try_from(value)
                .map_err(|_| authentication_failure("Server KDF profile is invalid"))
        };
        Ok(Self {
            srp,
            server_name,
            client_ephemeral,
            attempt_id: attempt.attempt_id,
            salt: attempt.salt,
            server_public_key: attempt.server_public_key,
            kdf_profile: KdfProfile {
                schema_version: number(attempt.kdf_params.schema_version)?,
                algorithm: attempt.kdf_params.algorithm,
                memory_kib: number(attempt.kdf_params.memory_kib)?,
                iterations: number(attempt.kdf_params.iterations)?,
                parallelism: number(attempt.kdf_params.parallelism)?,
            },
        })
    }

    fn prove(&self, auth_key: &[u8; 32]) -> Result<Session, RuntimeError> {
        // Whitespace is no digit here, so the length says how many bytes there are.
        let is_salt = self.salt.len() >= 2 * MIN_SALT_BYTES
            && self.salt.bytes().all(|digit| digit.is_ascii_hexdigit());
        if !is_salt {
            return Err(authentication_failure("SRP challenge is invalid"));
        }
        let private_key = self
            .srp
            .private_key_of(&self.salt, auth_key)
            .map_err(|_| authentication_failure("SRP challenge is invalid"))?;
        self.srp
            .derive_session(
                &self.client_ephemeral.secret,
                &self.server_public_key,
                &self.salt,
                &self.server_name,
                &private_key,
            )
            .map_err(|_| authentication_failure("SRP challenge is invalid"))
    }
}

pub(crate) async fn prepare_password_proof(
    http: &AuthHttpClient<'_>,
    input: AuthenticationInput<'_>,
    cancellation: RequestCancellation,
) -> Result<PreparedPasswordProof, RuntimeError> {
    // Secret Key validation intentionally precedes both random SRP work and the first request.
    if !validate_secret_key(input.secret_key) {
        return Err(credentials_rejected());
    }
    ensure_not_cancelled(&cancellation)?;

    let challenge =
        Challenge::ask_for(http, input.email, input.session, cancellation.clone()).await?;
    validate_kdf_profile(&challenge.kdf_profile, input.pinned_kdf_profile)
        .map_err(|_| authentication_failure("Server KDF profile is invalid"))?;
    ensure_not_cancelled(&cancellation)?;

    let derived = derive_keys(
        input.master_password,
        input.secret_key,
        input.email,
        &challenge.kdf_profile,
    )
    .map_err(|_| authentication_failure("Account keys could not be derived"))?;
    ensure_not_cancelled(&cancellation)?;

    let client_session = challenge.prove(&derived.auth_key)?;
    ensure_not_cancelled(&cancellation)?;

    Ok(PreparedPasswordProof {
        attempt_id: challenge.attempt_id,
        client_public_key: challenge.client_ephemeral.public.clone(),
        client_session,
        kdf_profile: challenge.kdf_profile,
        auth_key: Zeroizing::new(derived.auth_key),
        master_unlock_key: Zeroizing::new(derived.master_unlock_key),
        srp: challenge.srp,
    })
}

/// Proves the master password for one more request, with the auth key of the sign-in before it. A proof counts once, and
/// deriving the key again would take as long as the first time.
pub(crate) async fn prove_again(
    http: &AuthHttpClient<'_>,
    email: &str,
    session: &str,
    kdf_profile: &KdfProfile,
    auth_key: &[u8; 32],
    cancellation: RequestCancellation,
) -> Result<PasswordProofRequest, RuntimeError> {
    let challenge = Challenge::ask_for(http, email, Some(session), cancellation).await?;
    if challenge.kdf_profile != *kdf_profile {
        return Err(authentication_failure("Server KDF profile is invalid"));
    }
    Ok(PasswordProofRequest {
        client_proof: challenge.prove(auth_key)?.proof.clone(),
        client_public_key: challenge.client_ephemeral.public.clone(),
        attempt_id: challenge.attempt_id,
    })
}

/// Performs the existing full SRP/KDF ceremony without installing or publishing an Account.
pub(crate) async fn authenticate(
    http: &AuthHttpClient<'_>,
    input: AuthenticationInput<'_>,
    cancellation: RequestCancellation,
) -> Result<VerifiedAuthentication, RuntimeError> {
    try_authenticate(http, input, cancellation)
        .await?
        .ok_or_else(credentials_rejected)
}

/// The same ceremony, for a caller that asks whether these credentials exist. `None` is the Server's
/// own answer that they do not; every other failure leaves the question open.
pub(crate) async fn try_authenticate(
    http: &AuthHttpClient<'_>,
    input: AuthenticationInput<'_>,
    cancellation: RequestCancellation,
) -> Result<Option<VerifiedAuthentication>, RuntimeError> {
    let AuthenticationInput { email, session, .. } = input;
    let prepared = prepare_password_proof(http, input, cancellation.clone()).await?;
    let Some(finish) = http
        .finish_login(
            &prepared.attempt_id,
            &FinishLoginRequest {
                client_public_key: prepared.client_public_key.clone(),
                client_proof: prepared.client_proof().to_owned(),
            },
            session,
            cancellation.clone(),
        )
        .await?
    else {
        return Ok(None);
    };
    // Take ownership immediately so every proof, follow-up, and cancellation failure zeroizes it.
    let token = Zeroizing::new(finish.token);
    ensure_not_cancelled(&cancellation)?;

    prepared
        .srp
        .verify_session(
            &prepared.client_public_key,
            &prepared.client_session,
            &finish.server_proof,
        )
        .map_err(|_| authentication_failure("Server SRP proof is invalid"))?;
    // It is stored, and the next sign-in derives the keys with it.
    if normalize_email(&finish.user.email) != normalize_email(email) {
        return Err(authentication_failure("Server names another email address"));
    }
    ensure_not_cancelled(&cancellation)?;

    let vault_keys = http
        .drain_vault_keys(&token, finish.vault_keys, cancellation.clone())
        .await?;
    let travel_mode = http.get_travel_mode(&token, cancellation.clone()).await?;
    ensure_not_cancelled(&cancellation)?;

    Ok(Some(VerifiedAuthentication {
        normalized_server_url: http.normalized_server_url(),
        door: http.door().cloned(),
        kdf_profile: prepared.kdf_profile,
        auth_key: prepared.auth_key,
        master_unlock_key: prepared.master_unlock_key,
        token,
        session_id: finish.session_id,
        expires_at: finish.expires_at,
        user: finish.user,
        vault_keys,
        travel_mode,
    }))
}

fn ensure_not_cancelled(cancellation: &RequestCancellation) -> Result<(), RuntimeError> {
    if cancellation.is_cancelled() {
        Err(RuntimeError::new(
            RuntimeErrorCode::Cancelled,
            "Authentication request was cancelled",
        ))
    } else {
        Ok(())
    }
}

pub(crate) fn credentials_rejected() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::CredentialsRejected,
        "These are not the credentials of an Account",
    )
}

fn authentication_failure(message: &'static str) -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::AuthenticationUnavailable, message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        auth_http::{AuthClientConfig, ClientPlatform},
        http_transport::{HttpTransport, SerializedHttpExecutor},
    };
    use async_trait::async_trait;
    use bittery_crypto_core::{current_kdf_profile, SrpServer};
    use serde_json::{json, Value};
    use std::sync::{Arc, Mutex};

    const EMAIL: &str = "alice@example.test";
    const PASSWORD: &str = "correct horse battery staple";
    const SECRET_KEY: &str = "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2";
    const SERVER_NAME: &str = "origin:https://vault.example.test";
    const SALT: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    struct ScriptedExecutor {
        responses: Mutex<Vec<String>>,
        requests: Mutex<Vec<Value>>,
    }

    impl ScriptedExecutor {
        fn new(responses: Vec<String>) -> Self {
            Self {
                responses: Mutex::new(responses.into_iter().rev().collect()),
                requests: Mutex::new(Vec::new()),
            }
        }

        fn requests(&self) -> Vec<Value> {
            self.requests.lock().unwrap().clone()
        }
    }

    #[async_trait]
    impl SerializedHttpExecutor for ScriptedExecutor {
        async fn invoke(
            &self,
            request_json: zeroize::Zeroizing<String>,
        ) -> Result<String, RuntimeError> {
            self.requests
                .lock()
                .unwrap()
                .push(serde_json::from_str(&request_json).unwrap());
            self.responses.lock().unwrap().pop().ok_or_else(|| {
                RuntimeError::new(
                    RuntimeErrorCode::InvariantViolation,
                    "test script exhausted",
                )
            })
        }

        fn cancel(&self, _dispatch_id: &str) {}
    }

    struct RealSrpExecutor {
        state: Mutex<RealSrpState>,
        kdf_profile: KdfProfile,
        bad_server_proof: bool,
    }

    struct RealSrpState {
        requests: Vec<Value>,
        server: SrpServer,
        verifier: String,
        server_ephemeral: bittery_crypto_core::srp6a::Ephemeral,
    }

    impl RealSrpExecutor {
        fn new(kdf_profile: KdfProfile, bad_server_proof: bool) -> Self {
            let srp = SrpClient::default();
            let server = SrpServer::default();
            let derived = derive_keys(PASSWORD, SECRET_KEY, EMAIL, &kdf_profile).unwrap();
            let private_key = srp.private_key_of(SALT, &derived.auth_key).unwrap();
            let verifier = srp.derive_verifier(&private_key).unwrap();
            let server_ephemeral = server.generate_ephemeral(&verifier).unwrap();
            Self {
                state: Mutex::new(RealSrpState {
                    requests: Vec::new(),
                    server,
                    verifier,
                    server_ephemeral,
                }),
                kdf_profile,
                bad_server_proof,
            }
        }

        fn requests(&self) -> Vec<Value> {
            self.state.lock().unwrap().requests.clone()
        }
    }

    #[async_trait]
    impl SerializedHttpExecutor for RealSrpExecutor {
        async fn invoke(
            &self,
            request_json: zeroize::Zeroizing<String>,
        ) -> Result<String, RuntimeError> {
            let request: Value = serde_json::from_str(&request_json).unwrap();
            let url = request["url"].as_str().unwrap().to_owned();
            let mut state = self.state.lock().unwrap();
            state.requests.push(request);

            if url.ends_with("/api/v1/auth/login-attempts") {
                let body = request_body(state.requests.last().unwrap());
                assert_eq!(body["email"], EMAIL);
                return Ok(completed(
                    201,
                    json!({
                        "attemptId": "attempt-1",
                        "kdfParams": {
                            "algorithm": self.kdf_profile.algorithm,
                            "memoryKib": self.kdf_profile.memory_kib,
                            "iterations": self.kdf_profile.iterations,
                            "parallelism": self.kdf_profile.parallelism,
                            "schemaVersion": self.kdf_profile.schema_version
                        },
                        "salt": SALT,
                        "serverPublicKey": state.server_ephemeral.public
                    }),
                ));
            }

            if url.ends_with("/api/v1/auth/login-attempts/attempt-1/finish") {
                let body = request_body(state.requests.last().unwrap());
                let public = body["clientPublicKey"].as_str().unwrap();
                let proof = body["clientProof"].as_str().unwrap();
                let session = state
                    .server
                    .derive_session(
                        &state.server_ephemeral.secret,
                        public,
                        SALT,
                        SERVER_NAME,
                        &state.verifier,
                        proof,
                    )
                    .expect("the real Server must accept the client's unchanged proof");
                let server_proof = if self.bad_server_proof {
                    "00".to_owned()
                } else {
                    session.proof.clone()
                };
                return Ok(completed(200, finish_response(server_proof)));
            }

            if url.ends_with("/api/v1/travel-mode") {
                return Ok(completed(
                    200,
                    json!({
                        "enabled": true,
                        "stayingVaultIds": ["vault-staying"]
                    }),
                ));
            }

            Err(RuntimeError::new(
                RuntimeErrorCode::InvariantViolation,
                "unexpected test request",
            ))
        }

        fn cancel(&self, _dispatch_id: &str) {}
    }

    fn metadata() -> AuthClientConfig {
        AuthClientConfig::new("client-7".into(), ClientPlatform::Web, "0.5.2".into()).unwrap()
    }

    fn client(executor: Arc<dyn SerializedHttpExecutor>) -> (HttpTransport, String) {
        (
            HttpTransport::new(executor),
            "https://vault.example.test".into(),
        )
    }

    fn input<'a>(pinned_kdf_profile: Option<&'a KdfProfile>) -> AuthenticationInput<'a> {
        AuthenticationInput {
            email: EMAIL,
            master_password: PASSWORD,
            secret_key: SECRET_KEY,
            pinned_kdf_profile,
            session: None,
        }
    }

    fn completed(status: u16, body: Value) -> String {
        serde_json::to_string(&json!({
            "type": "completed",
            "status": status,
            "headers": [{ "name": "Content-Type", "value": "application/json" }],
            "body": serde_json::to_vec(&body).unwrap()
        }))
        .unwrap()
    }

    fn start_response(kdf: Value) -> String {
        start_response_with(kdf, SALT, "02")
    }

    fn start_response_with(kdf: Value, salt: &str, server_public_key: &str) -> String {
        completed(
            201,
            json!({
                "attemptId": "attempt-1",
                "kdfParams": kdf,
                "salt": salt,
                "serverPublicKey": server_public_key
            }),
        )
    }

    fn finish_response(server_proof: String) -> Value {
        json!({
            "expiresAt": "2026-08-23T12:00:00Z",
            "serverProof": server_proof,
            "sessionId": "session-1",
            "token": "fresh-token",
            "user": {
                "email": EMAIL,
                "encryptedPrivateKey": "encrypted-private-key",
                "id": "user-1",
                "name": "Alice",
                "publicKey": "public-key",
                "secretKeyHint": "A3-ABCDEF",
                "teamAvatarUrl": null,
                "teamName": "Alice"
            },
            "vaultKeys": {
                "hasMore": false,
                "items": [],
                "nextCursor": null
            }
        })
    }

    fn request_body(request: &Value) -> Value {
        let bytes: Vec<u8> = serde_json::from_value(request["body"].clone()).unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    fn request_body_text(request: &Value) -> String {
        let bytes: Vec<u8> = serde_json::from_value(request["body"].clone()).unwrap();
        String::from_utf8(bytes).unwrap()
    }

    fn expect_error(result: Result<VerifiedAuthentication, RuntimeError>) -> RuntimeError {
        match result {
            Ok(_) => panic!("expected authentication to fail"),
            Err(error) => error,
        }
    }

    #[tokio::test]
    async fn password_proof_is_usable_without_creating_a_session_or_fetching_account_authority() {
        let executor = Arc::new(RealSrpExecutor::new(current_kdf_profile(), false));
        let (transport, server_url) = client(executor.clone());
        let http = AuthHttpClient::new(&transport, &server_url, false, metadata()).unwrap();

        let proof = prepare_password_proof(&http, input(None), RequestCancellation::new())
            .await
            .expect("a fresh password proof must be available without finishing login");

        assert_eq!(proof.attempt_id, "attempt-1");
        assert_eq!(proof.kdf_profile, current_kdf_profile());
        let requests = executor.requests();
        assert_eq!(
            requests.len(),
            1,
            "proof preparation must not create a Session or fetch authority"
        );
        assert_eq!(
            request_body(&requests[0])["clientPublicKey"],
            proof.client_public_key
        );
        let state = executor.state.lock().unwrap();
        state
            .server
            .derive_session(
                &state.server_ephemeral.secret,
                &proof.client_public_key,
                SALT,
                SERVER_NAME,
                &state.verifier,
                &proof.client_session.proof,
            )
            .expect("the unchanged Server verifier must accept the prepared proof");
        fn requires_zeroizing_muk(_: &Zeroizing<[u8; 32]>) {}
        requires_zeroizing_muk(&proof.master_unlock_key);
    }

    /// It takes no password, so nothing is derived a second time.
    #[tokio::test]
    async fn the_auth_key_of_a_sign_in_proves_the_password_once_more() {
        let profile = current_kdf_profile();
        let executor = Arc::new(RealSrpExecutor::new(profile.clone(), false));
        let (transport, server_url) = client(executor.clone());
        let http = AuthHttpClient::new(&transport, &server_url, false, metadata()).unwrap();
        let never = RequestCancellation::new;
        let verified = authenticate(&http, input(None), never()).await.unwrap();

        let again = prove_again(&http, EMAIL, "token", &profile, &verified.auth_key, never()).await;

        let again = again.unwrap();
        let first = request_body(&executor.requests()[0]);
        assert_ne!(first["clientPublicKey"], again.client_public_key);
        let is_right = {
            let state = executor.state.lock().unwrap();
            let checked = state.server.derive_session(
                &state.server_ephemeral.secret,
                &again.client_public_key,
                SALT,
                SERVER_NAME,
                &state.verifier,
                &again.client_proof,
            );
            checked.is_ok()
        };
        assert!(is_right);
        let another = KdfProfile {
            iterations: profile.iterations + 1,
            ..profile
        };
        let other = prove_again(&http, EMAIL, "token", &another, &verified.auth_key, never()).await;
        assert!(other.is_err());
    }

    #[tokio::test]
    async fn unchanged_real_srp_ceremony_verifies_before_returning_zeroizing_muk() {
        let executor = Arc::new(RealSrpExecutor::new(current_kdf_profile(), false));
        let (transport, server_url) = client(executor.clone());
        let http = AuthHttpClient::new(&transport, &server_url, false, metadata()).unwrap();

        let verified = authenticate(&http, input(None), RequestCancellation::new())
            .await
            .unwrap();

        fn requires_zeroizing_muk(_: &Zeroizing<[u8; 32]>) {}
        fn requires_zeroizing_token(_: &Zeroizing<String>) {}
        requires_zeroizing_muk(&verified.master_unlock_key);
        requires_zeroizing_token(&verified.token);
        let independently_derived =
            derive_keys(PASSWORD, SECRET_KEY, EMAIL, &current_kdf_profile()).unwrap();
        assert_eq!(
            &*verified.master_unlock_key,
            &independently_derived.master_unlock_key
        );
        assert_eq!(verified.normalized_server_url, server_url);
        assert_eq!(&*verified.token, "fresh-token");
        assert_eq!(verified.session_id, "session-1");
        assert_eq!(verified.expires_at, "2026-08-23T12:00:00Z");
        assert_eq!(verified.user.id, "user-1");
        assert!(verified.vault_keys.is_empty());
        assert!(verified.travel_mode.enabled);

        let requests = executor.requests();
        assert_eq!(requests.len(), 3);
        let start_body = request_body(&requests[0]);
        let finish_body = request_body(&requests[1]);
        assert_eq!(
            request_body_text(&requests[1]),
            format!(
                r#"{{"clientPublicKey":"{}","clientProof":"{}"}}"#,
                start_body["clientPublicKey"].as_str().unwrap(),
                finish_body["clientProof"].as_str().unwrap()
            )
        );
    }

    #[tokio::test]
    async fn invalid_secret_key_and_pre_cancelled_request_contact_no_server() {
        for (secret_key, cancelled) in [("not-a-secret-key", false), (SECRET_KEY, true)] {
            let executor = Arc::new(ScriptedExecutor::new(vec![]));
            let (transport, server_url) = client(executor.clone());
            let http = AuthHttpClient::new(&transport, &server_url, false, metadata()).unwrap();
            let cancellation = RequestCancellation::new();
            if cancelled {
                cancellation.cancel();
            }
            let error = expect_error(
                authenticate(
                    &http,
                    AuthenticationInput {
                        secret_key,
                        ..input(None)
                    },
                    cancellation,
                )
                .await,
            );
            assert_eq!(
                error.code,
                if cancelled {
                    RuntimeErrorCode::Cancelled
                } else {
                    RuntimeErrorCode::CredentialsRejected
                }
            );
            assert!(executor.requests().is_empty());
        }
    }

    #[tokio::test]
    async fn transport_cancellation_stops_the_ceremony_after_start() {
        let executor = Arc::new(ScriptedExecutor::new(vec![
            r#"{"type":"cancelled"}"#.to_owned()
        ]));
        let (transport, server_url) = client(executor.clone());
        let http = AuthHttpClient::new(&transport, &server_url, false, metadata()).unwrap();

        let error =
            expect_error(authenticate(&http, input(None), RequestCancellation::new()).await);

        assert_eq!(error.code, RuntimeErrorCode::Cancelled);
        assert_eq!(executor.requests().len(), 1);
    }

    #[tokio::test]
    async fn invalid_or_downgraded_kdf_stops_before_finish() {
        let pinned = current_kdf_profile();
        for kdf in [
            json!({
                "algorithm": "argon2id", "memoryKib": 49152, "iterations": -1, "parallelism": 1,
                "schemaVersion": 2
            }),
            json!({
                "algorithm": "argon2id", "memoryKib": 1024, "iterations": 6, "parallelism": 1,
                "schemaVersion": 2
            }),
            json!({
                "algorithm": "argon2id", "memoryKib": 49152, "iterations": 6, "parallelism": 1,
                "schemaVersion": -1
            }),
        ] {
            let executor = Arc::new(ScriptedExecutor::new(vec![start_response(kdf)]));
            let (transport, server_url) = client(executor.clone());
            let http = AuthHttpClient::new(&transport, &server_url, false, metadata()).unwrap();
            let error = expect_error(
                authenticate(&http, input(Some(&pinned)), RequestCancellation::new()).await,
            );
            assert_eq!(error.code, RuntimeErrorCode::AuthenticationUnavailable);
            assert_eq!(executor.requests().len(), 1);
        }

        let stronger_pin = KdfProfile {
            iterations: pinned.iterations + 1,
            ..pinned.clone()
        };
        let executor = Arc::new(ScriptedExecutor::new(vec![start_response(json!({
            "algorithm": pinned.algorithm,
            "memoryKib": pinned.memory_kib,
            "iterations": pinned.iterations,
            "parallelism": pinned.parallelism,
            "schemaVersion": pinned.schema_version
        }))]));
        let (transport, server_url) = client(executor.clone());
        let http = AuthHttpClient::new(&transport, &server_url, false, metadata()).unwrap();
        let error = expect_error(
            authenticate(
                &http,
                input(Some(&stronger_pin)),
                RequestCancellation::new(),
            )
            .await,
        );
        assert_eq!(error.code, RuntimeErrorCode::AuthenticationUnavailable);
        assert_eq!(executor.requests().len(), 1);
    }

    #[tokio::test]
    async fn invalid_server_proof_prevents_authenticated_followups() {
        let executor = Arc::new(RealSrpExecutor::new(current_kdf_profile(), true));
        let (transport, server_url) = client(executor.clone());
        let http = AuthHttpClient::new(&transport, &server_url, false, metadata()).unwrap();

        let error =
            expect_error(authenticate(&http, input(None), RequestCancellation::new()).await);

        assert_eq!(error.code, RuntimeErrorCode::AuthenticationUnavailable);
        assert_eq!(executor.requests().len(), 2);
    }

    #[tokio::test]
    async fn server_profile_stronger_than_valid_pin_is_accepted() {
        let pinned = current_kdf_profile();
        let stronger = KdfProfile {
            iterations: pinned.iterations + 1,
            ..pinned.clone()
        };
        let executor = Arc::new(RealSrpExecutor::new(stronger.clone(), false));
        let (transport, server_url) = client(executor.clone());
        let http = AuthHttpClient::new(&transport, &server_url, false, metadata()).unwrap();

        let verified = authenticate(&http, input(Some(&pinned)), RequestCancellation::new())
            .await
            .unwrap();

        assert_eq!(verified.kdf_profile, stronger);
        assert_eq!(executor.requests().len(), 3);
    }

    /// Whatever a Server sends here is an answer, and never the end of the app.
    #[tokio::test]
    async fn a_challenge_that_no_server_sends_is_refused() {
        let number = "ab".repeat(512);
        let kdf = || {
            let profile = current_kdf_profile();
            json!({
                "algorithm": profile.algorithm,
                "memoryKib": profile.memory_kib,
                "iterations": profile.iterations,
                "parallelism": profile.parallelism,
                "schemaVersion": profile.schema_version
            })
        };
        for (salt, public) in [
            (&SALT[..30], number.as_str()),
            (&SALT[..63], &number),
            ("", &number),
            (&"zz".repeat(16), &number),
            (&format!("{}  ", &SALT[..30]), &number),
            (SALT, "abc"),
            (SALT, ""),
            (SALT, &"ab".repeat(513)),
            (SALT, &"00".repeat(512)),
        ] {
            let answer = start_response_with(kdf(), salt, public);
            let (transport, url) = client(Arc::new(ScriptedExecutor::new(vec![answer])));
            let http = AuthHttpClient::new(&transport, &url, false, metadata()).unwrap();
            let refused = prepare_password_proof(&http, input(None), RequestCancellation::new());
            let error = refused.await.err().expect("it is refused");
            assert_eq!(error.message, "SRP challenge is invalid", "{salt} {public}");
        }
    }
}
