//! Signup and recovery through `Runtime::request`, against a fake Server that stores what it is sent and
//! checks real SRP proofs.
use super::operation_fixtures::{MemoryPlatform, PlainReplica};
use super::test_runtime::TabStorage;
use super::*;
use crate::{
    auth_http::ClientPlatform,
    replica::{InMemoryReplica, OperationKind},
    RuntimeStatusProjection,
};
#[path = "account_deletion_tests.rs"]
mod account_deletion;
#[path = "credential_change_tests.rs"]
mod credential_change;
use async_trait::async_trait;
use bittery_crypto_core::{
    current_kdf_profile, decrypt, decrypt_master_key, decrypt_vault_key_with_muk,
    derive_keys_from_master_key, derive_master_key, encrypt_vault_key_for_member,
    encrypt_vault_key_with_muk, encrypt_with_aad, generate_encryption_key, AadContext,
    EncryptedData, SrpServer, VaultKeyWrapContext, WrappedVaultKeyData,
};
use serde_json::{json, Value};

const EMAIL: &str = "alice@example.com";
const WHOLE_ADDRESS: &str = "https://vault.example.com/open#k7qm-x2pd-9rtw-h4vz-c3nb";
const PASSWORD: &str = "first master password";
const NEW_PASSWORD: &str = "second master password";
const SRP_SALT: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
const CODE: &str = "123456";
/// Its key was replaced three times.
const ROTATED_VAULT: &str = "rotated-vault";
/// Somebody else owns it, so its key is sealed for the User's public key.
const SHARED_VAULT: &str = "shared-vault";

#[derive(Clone)]
struct StoredUser {
    id: String,
    name: String,
    public_key: String,
    encrypted_private_key: String,
    encrypted_master_key: String,
    recovery_key_proof: String,
    srp_salt: String,
    srp_verifier: String,
    secret_key_hint: String,
    vault_keys: Vec<(String, String, u64)>,
}

impl StoredUser {
    /// Accepts exactly the current keys that depend on the master unlock key.
    fn replace_vault_keys(&mut self, body: &Value) -> bool {
        let sent: HashMap<_, _> = body["encryptedVaultKeys"]
            .as_array()
            .unwrap()
            .iter()
            .map(|key| (key["vaultId"].as_str().unwrap(), key))
            .collect();
        let is_owned = |id: &str| id != SHARED_VAULT;
        if !self.vault_keys.iter().all(|(id, _, version)| {
            let sent = sent.get(&**id);
            sent.is_some() == is_owned(id)
                && sent.is_none_or(|sent| sent["vaultKeyVersion"] == *version)
        }) {
            return false;
        }
        for (id, key, _) in &mut self.vault_keys {
            if let Some(new) = sent.get(&**id) {
                *key = new["encryptedVaultKey"].as_str().unwrap().to_owned();
            }
        }
        true
    }
}

/// What happens to the next signup, password reset, credential change or deletion.
#[derive(Clone, Copy, PartialEq)]
enum Fate {
    Answered,
    AppliedReplyLost,
    /// The network delivers it twice, and the answer belongs to the second delivery.
    DeliveredTwice,
    NeverArrived,
    NeverArrivedThenOffline,
    AppliedThenOffline,
    AnsweredThenOffline,
}

#[derive(Default)]
struct SetupState {
    primary_gone: bool,
    users: HashMap<String, StoredUser>,
    attempts: HashMap<String, (String, String, bittery_crypto_core::srp6a::Ephemeral)>,
    recovery_token: Option<String>,
    /// Another device replaces this key right before the next password reset arrives.
    next_key: Option<(String, String, u64)>,
    requests: Vec<(String, Value)>,
    /// What each request says about the language of its app.
    languages: Vec<Option<String>>,
    offline: bool,
    /// Nobody has named its secret part, so it looks at nothing.
    is_closed: bool,
    /// Says where it is and not what opens it.
    hides_its_secret: bool,
    /// So a recovery needs the Recovery Key and no code.
    sends_no_mail: bool,
    /// The next request with this end is answered only once somebody lets it go.
    held: Option<(&'static str, Arc<tokio::sync::Notify>)>,
    /// The next request with this end comes too soon.
    too_often: Option<&'static str>,
    /// Requests with this end get lost.
    silent: Option<&'static str>,
    /// The Session that came along with each finished sign-in.
    signed_in_with: Vec<Option<String>>,
    /// Sign-ins are answered, and what follows them is not.
    no_refresh: bool,
    /// The Vaults come with a key that the Server made, and as if they belonged to somebody else.
    names_its_own_key: bool,
    /// The tokens that still open a Session.
    sessions: Vec<String>,
    items: Vec<Value>,
    /// Another Device creates one of these right before each credential change arrives.
    vaults_created_meanwhile: Vec<(String, String, u64)>,
    /// The code in the mailbox of each address. `None` is a Server that sends no mail.
    mail: Option<HashMap<String, String>>,
    /// The Session and the request of each decided deletion, and the answer.
    deletions: Vec<((String, String), (u16, Value))>,
}

struct SetupServer {
    state: Mutex<SetupState>,
    fate: Mutex<Fate>,
}

impl SetupServer {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::default(),
            fate: Mutex::new(Fate::Answered),
        })
    }

    fn next_submission(&self, fate: Fate) {
        *self.fate.lock().unwrap() = fate;
    }

    fn set_offline(&self, offline: bool) {
        self.state.lock().unwrap().offline = offline;
    }

    fn user(&self) -> StoredUser {
        let state = self.state.lock().unwrap();
        state.users.values().next().unwrap().clone()
    }

    fn sent(&self, path: &str) -> Vec<Value> {
        let state = self.state.lock().unwrap();
        state
            .requests
            .iter()
            .filter(|(sent, _)| sent == path)
            .map(|(_, body)| body.clone())
            .collect()
    }

    fn all_sent(&self) -> String {
        format!("{:?}", self.state.lock().unwrap().requests)
    }

    /// `None` leaves the request to `answer`.
    fn answer_with_session(
        state: &mut SetupState,
        path: &str,
        body: &Value,
        token: Option<&str>,
    ) -> Option<(u16, Value)> {
        let needs_session = ["users/me", "sync/", "sessions/", "travel-mode"]
            .iter()
            .any(|route| path.starts_with(route));
        if !needs_session {
            return None;
        }
        let Some(token) = token.filter(|token| state.sessions.iter().any(|it| it == token)) else {
            return Some((401, problem(401, "Session expired")));
        };
        let email = state.users.keys().next().unwrap().clone();
        if state.no_refresh && path.starts_with("sync/") {
            return Some((503, json!({})));
        }
        if let Some(query) = path.strip_prefix("sync/bootstrap?") {
            let vaults: Vec<_> = state.users[&email]
                .vault_keys
                .iter()
                .filter(|(id, ..)| id != SHARED_VAULT)
                .map(|(id, key, version)| {
                    let mut vault = json!({
                        "id": id, "name": "Personal", "vaultType": "personal", "icon": null,
                        "imageUrl": null, "role": "owner", "encryptedVaultKey": key,
                        "keyVersion": version,
                        "keyRotationDue": false, "members": [], "formerMembers": []
                    });
                    if state.names_its_own_key {
                        vault["encryptedVaultKey"] =
                            json!(key_of_the_server(&state.users[&email], id, *version));
                        vault["vaultType"] = json!("team");
                        vault["role"] = json!("admin");
                        vault["members"] = json!([{
                            "userId": "invented", "name": "Invented", "role": "owner",
                            "email": "invented@example.com"
                        }]);
                    }
                    vault
                })
                .collect();
            let (phase, rows) = if query.contains("phase=vaults") {
                ("vaults", vaults)
            } else {
                ("items", state.items.clone())
            };
            return Some((
                200,
                json!({
                    "phase": phase, phase: rows, "hasMore": false, "nextCursor": null,
                    "syncCursor": { "id": "history_0" }
                }),
            ));
        }
        if path.starts_with("sync/changes") {
            return Some((
                200,
                json!({
                    "events": [], "cursor": { "id": "history_0" },
                    "hasMore": false, "requiresFullRefresh": false, "wasRestored": false
                }),
            ));
        }
        if path == "users/me" {
            let user = &state.users[&email];
            return Some((
                200,
                json!({
                    "createdAt": "2026-08-23T00:00:00Z", "email": email, "id": user.id,
                    "encryptedPrivateKey": user.encrypted_private_key, "hasRecoveryKey": true, "passwordChangedAt": "2026-01-01T00:00:00Z",
                    "name": user.name, "publicKey": user.public_key, "role": "owner",
                    "secretKeyHint": user.secret_key_hint, "teamAvatarUrl": null, "teamId": null,
                    "teamName": null, "teamType": null
                }),
            ));
        }
        let change = path.strip_prefix("users/me/")?;
        if !Self::takes_proof(state, &email, &body["proof"]) {
            return Some((401, problem(401, "Invalid credentials")));
        }
        let text = |name: &str| body[name].as_str().unwrap().to_owned();
        if change == "email-change-codes" {
            let code_required = state.mail.is_some();
            if let Some(mail) = &mut state.mail {
                mail.insert(text("newEmail"), CODE.into());
            }
            return Some((200, json!({ "codeRequired": code_required })));
        }
        if change == "email-changes" {
            let expected = state.mail.as_ref().map(|mail| mail.get(&text("newEmail")));
            if expected.is_some_and(|code| code.map(String::as_str) != body["code"].as_str()) {
                return Some((400, problem(400, "Invalid or expired verification code")));
            }
        }
        let mut user = state.users.remove(&email).unwrap();
        if change == "recovery-key" {
            user.encrypted_master_key = text("encryptedMasterKey");
            user.recovery_key_proof = text("recoveryKeyProof");
            state.users.insert(email, user);
            return Some((200, json!({ "success": true })));
        }
        user.vault_keys.extend(state.vaults_created_meanwhile.pop());
        if !user.replace_vault_keys(body) {
            state.users.insert(email, user);
            return Some((409, problem(409, "The Vault keys changed")));
        }
        user.srp_salt = text("srpSalt");
        user.srp_verifier = text("srpVerifier");
        user.encrypted_private_key = text("encryptedPrivateKey");
        user.encrypted_master_key.clear();
        user.recovery_key_proof.clear();
        let email = match change {
            "email-changes" => text("newEmail"),
            "secret-key-rotations" => {
                user.secret_key_hint = text("secretKeyHint");
                email
            }
            "password-changes" => email,
            _ => return Some((503, json!({}))),
        };
        if change == "secret-key-rotations" {
            state.sessions = vec![token.to_owned()];
        } else {
            state.sessions.clear();
        }
        state.users.insert(email, user);
        Some((200, json!({ "success": true })))
    }

    /// Each proof counts once, whatever becomes of its request.
    fn takes_proof(state: &mut SetupState, email: &str, proof: &Value) -> bool {
        let text = |name: &str| proof[name].as_str().unwrap_or_default();
        let Some((attempt_for, server_name, ephemeral)) = state.attempts.remove(text("attemptId"))
        else {
            return false;
        };
        let user = &state.users[email];
        let checked = SrpServer::default().derive_session(
            &ephemeral.secret,
            text("clientPublicKey"),
            &user.srp_salt,
            &server_name,
            &user.srp_verifier,
            text("clientProof"),
        );
        attempt_for == email && checked.is_ok()
    }

    fn delete(state: &mut SetupState, token: &str, request_id: &str, body: &Value) -> (u16, Value) {
        let key = (token.to_owned(), request_id.to_owned());
        if let Some((_, answer)) = state.deletions.iter().find(|(decided, _)| *decided == key) {
            return answer.clone();
        }
        if !state.sessions.iter().any(|it| it == token) {
            return (401, problem(401, "Session expired"));
        }
        let email = state.users.keys().next().unwrap().clone();
        if !Self::takes_proof(state, &email, &body["proof"]) {
            return (401, problem(401, "Invalid credentials"));
        }
        let answer = if state
            .users
            .contains_key(body["confirmEmail"].as_str().unwrap())
        {
            state.users.clear();
            state.sessions.clear();
            (
                200,
                json!({ "requestId": request_id, "outcome": "deleted" }),
            )
        } else {
            let mut mismatch = problem(400, "Another email");
            mismatch["code"] = json!("ACCOUNT_DELETION_CONFIRMATION_MISMATCH");
            (400, mismatch)
        };
        state.deletions.push((key, answer.clone()));
        answer
    }

    fn answer(state: &mut SetupState, path: &str, body: &Value) -> (u16, Value) {
        let srp = SrpServer::default();
        let text = |name: &str| body[name].as_str().unwrap().to_owned();
        if let Some(id) = path
            .strip_prefix("auth/login-attempts/")
            .and_then(|rest| rest.strip_suffix("/finish"))
        {
            let (email, server_name, ephemeral) = state.attempts.remove(id).unwrap();
            let Some(user) = state.users.get(&email) else {
                return (401, json!({}));
            };
            let Ok(session) = srp.derive_session(
                &ephemeral.secret,
                &text("clientPublicKey"),
                &user.srp_salt,
                &server_name,
                &user.srp_verifier,
                &text("clientProof"),
            ) else {
                return (401, json!({}));
            };
            let vault_keys: Vec<_> = user
                .vault_keys
                .iter()
                .map(|(id, key, version)| {
                    json!({
                        "vaultId": id, "vaultName": "Personal", "vaultType": "personal",
                        "encryptedVaultKey": key, "role": "owner",
                        "keyVersion": version
                    })
                })
                .collect();
            let token = format!("session-token-secret-{id}");
            state.sessions.push(token.clone());
            return (
                200,
                json!({
                    "expiresAt": "2099-01-01T00:00:00Z",
                    "serverProof": session.proof,
                    "sessionId": "session-1",
                    "token": token,
                    "user": {
                        "id": user.id, "email": email, "name": user.name,
                        "publicKey": user.public_key,
                        "encryptedPrivateKey": user.encrypted_private_key,
                        "secretKeyHint": user.secret_key_hint
                    },
                    "vaultKeys": { "hasMore": false, "items": vault_keys, "nextCursor": null }
                }),
            );
        }
        match path {
            "auth/signups" if body["invitationToken"] == "expired" => {
                (400, problem(400, "Invitation has expired"))
            }
            "auth/signups" => {
                let email = text("email");
                if state.users.contains_key(&email) {
                    return (400, problem(400, "Unable to create account"));
                }
                state.users.insert(
                    email,
                    StoredUser {
                        id: text("userId"),
                        name: text("name"),
                        public_key: text("publicKey"),
                        encrypted_private_key: text("encryptedPrivateKey"),
                        encrypted_master_key: text("encryptedMasterKey"),
                        recovery_key_proof: text("recoveryKeyProof"),
                        srp_salt: text("srpSalt"),
                        srp_verifier: text("srpVerifier"),
                        secret_key_hint: text("secretKeyHint"),
                        vault_keys: vec![(text("vaultId"), text("encryptedVaultKey"), 1)],
                    },
                );
                (201, json!({}))
            }
            // This Device has no secret of its own, like a browser with its cookie.
            "door" => {
                let address = match state.hides_its_secret {
                    true => "https://vault.example.com",
                    false => WHOLE_ADDRESS,
                };
                let answer = json!({ "address": address, "shareLinksOpen": true });
                (200, answer)
            }
            "auth/login-attempts" => {
                let email = text("email");
                let (salt, verifier) = state
                    .users
                    .get(&email)
                    .map_or((SRP_SALT.to_owned(), "12".to_owned()), |user| {
                        (user.srp_salt.clone(), user.srp_verifier.clone())
                    });
                let ephemeral = srp.generate_ephemeral(&verifier).unwrap();
                let id = format!("attempt-{}", state.requests.len());
                let public = ephemeral.public.clone();
                state
                    .attempts
                    .insert(id.clone(), (email, text("serverName"), ephemeral));
                let kdf = current_kdf_profile();
                (
                    201,
                    json!({
                        "attemptId": id, "salt": salt, "serverPublicKey": public,
                        "kdfParams": {
                            "algorithm": kdf.algorithm, "iterations": kdf.iterations,
                            "memoryKib": kdf.memory_kib, "parallelism": kdf.parallelism,
                            "schemaVersion": kdf.schema_version
                        }
                    }),
                )
            }
            "auth/recovery-verifications" => (
                202,
                json!({ "success": true, "codeRequired": !state.sends_no_mail }),
            ),
            "auth/recovery-verifications/verify" => {
                let right = match state.sends_no_mail {
                    true => state.users[EMAIL].recovery_key_proof.clone(),
                    false => CODE.to_owned(),
                };
                if !state.sends_no_mail && text("code").len() == 64 {
                    return (400, problem(400, "A code is needed"));
                }
                if text("code") != right {
                    return (200, json!({ "success": false }));
                }
                state.recovery_token = Some("recovery-token-secret".into());
                (
                    200,
                    json!({ "success": true, "recoveryToken": "recovery-token-secret" }),
                )
            }
            "auth/recovery-sessions/data" => {
                if state.recovery_token != Some(text("recoveryToken")) {
                    return (401, problem(401, "Invalid recovery session"));
                }
                let user = &state.users[EMAIL];
                let vault_keys: Vec<_> = user
                    .vault_keys
                    .iter()
                    .map(|(id, key, _)| {
                        json!({ "vaultId": id, "encryptedVaultKey": key, "createdById": user.id })
                    })
                    .collect();
                (
                    200,
                    json!({
                        "userId": user.id,
                        "encryptedMasterKey": user.encrypted_master_key,
                        "encryptedPrivateKey": user.encrypted_private_key,
                        "vaultKeys": vault_keys
                    }),
                )
            }
            "auth/recovery-sessions/reset-password" => {
                if state.recovery_token != Some(text("recoveryToken")) {
                    return (401, problem(401, "Invalid recovery session"));
                }
                let user = state.users.get_mut(EMAIL).unwrap();
                if user.recovery_key_proof != text("currentRecoveryKeyProof") {
                    return (401, problem(401, "Invalid Recovery Key"));
                }
                user.vault_keys.extend(state.vaults_created_meanwhile.pop());
                if let Some(next) = state.next_key.take() {
                    let replaced = user.vault_keys.iter_mut().find(|(id, ..)| *id == next.0);
                    *replaced.unwrap() = next;
                }
                if !user.replace_vault_keys(body) {
                    return (409, problem(409, "The Vault keys changed"));
                }
                state.recovery_token = None;
                user.srp_salt = text("srpSalt");
                user.srp_verifier = text("srpVerifier");
                user.encrypted_private_key = text("encryptedPrivateKey");
                user.encrypted_master_key = text("encryptedMasterKey");
                user.recovery_key_proof = text("recoveryKeyProof");
                user.secret_key_hint = text("secretKeyHint");
                (200, json!({}))
            }
            "travel-mode" => (
                200,
                json!({
                    "enabled": false, "stayingVaultIds": []
                }),
            ),
            _ => (503, json!({})),
        }
    }
}

fn problem(status: u16, detail: &str) -> Value {
    json!({
        "type": "about:blank", "title": "Refused", "status": status, "detail": detail,
        "instance": "/", "code": match status {
            401 => "UNAUTHORIZED",
            429 => "RATE_LIMITED",
            409 => "VAULT_KEY_SUPERSEDED",
            _ => "BAD_REQUEST",
        },
        "requestId": "request-1", "retryable": false
    })
}

#[async_trait]
impl SerializedHttpExecutor for SetupServer {
    async fn verify_route(
        &self,
        origin: &str,
        pin: crate::TlsPin,
    ) -> Result<Vec<u8>, RuntimeError> {
        assert_eq!(origin, super::test_server::SAVED_ROUTE);
        assert_eq!(pin, [0xab; 32]);
        Ok(
            serde_json::to_vec(&super::find_server_tests::metadata_with(&[
                "desktop-server",
            ]))
            .unwrap(),
        )
    }

    async fn invoke(&self, request_json: Zeroizing<String>) -> Result<String, RuntimeError> {
        let lost = || Ok(json!({ "type": "networkFailure" }).to_string());
        let request: Value = serde_json::from_str(&request_json).unwrap();
        let url = request["url"].as_str().unwrap();
        if url.starts_with("https://vault.example.com/") && self.state.lock().unwrap().primary_gone
        {
            return lost();
        }
        if url.ends_with("/api/meta") {
            if self.state.lock().unwrap().offline {
                return lost();
            }
            assert_eq!(request["tlsPin"], json!([0xab; 32].to_vec()));
            return Ok(super::test_server::completed(
                200,
                &super::find_server_tests::metadata_with(&["desktop-server"]),
            )
            .to_string());
        }
        let path = url.split_once("/api/v1/").unwrap().1.to_owned();
        let deletion = request["method"] == "DELETE" && path == "users/me";
        let bytes: Vec<u8> = serde_json::from_value(request["body"].clone()).unwrap();
        let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        let header = |name: &str| {
            let headers = request["headers"].as_array().unwrap().iter();
            let mut values = headers.filter(|header| header["name"] == name);
            values.next().and_then(|header| header["value"].as_str())
        };
        let token =
            header("Authorization").map(|it| it.strip_prefix("Bearer ").unwrap().to_owned());
        let request_id = header("Idempotency-Key").unwrap_or_default();
        let held = {
            let mut state = self.state.lock().unwrap();
            state.held.take_if(|(end, _)| path.ends_with(*end))
        };
        if let Some((_, let_go)) = held {
            let_go.notified().await;
        }
        let mut state = self.state.lock().unwrap();
        if state.offline {
            return lost();
        }
        let sent = if deletion { "DELETE users/me" } else { &path };
        state.requests.push((sent.to_owned(), body.clone()));
        let language = header("Accept-Language").map(str::to_owned);
        state.languages.push(language);
        if state.silent.is_some_and(|end| path.ends_with(end)) {
            return lost();
        }
        if path.ends_with("/finish") {
            state.signed_in_with.push(token.clone());
        }
        let submission = path == "auth/signups"
            || path.ends_with("/reset-password")
            || path.starts_with("users/me/")
            || deletion;
        let fate = if submission {
            std::mem::replace(&mut *self.fate.lock().unwrap(), Fate::Answered)
        } else {
            Fate::Answered
        };
        if matches!(fate, Fate::NeverArrived | Fate::NeverArrivedThenOffline) {
            state.offline = fate == Fate::NeverArrivedThenOffline;
            return lost();
        }
        let deliver = |state: &mut SetupState| {
            if state.is_closed {
                let mut closed = problem(403, "This Server is closed");
                closed["code"] = json!("SERVER_CLOSED");
                return (403, closed);
            }
            if state.too_often.is_some_and(|end| path.ends_with(end)) {
                state.too_often = None;
                return (429, problem(429, "Too many requests"));
            }
            if deletion {
                return Self::delete(state, token.as_deref().unwrap(), request_id, &body);
            }
            Self::answer_with_session(state, &path, &body, token.as_deref())
                .unwrap_or_else(|| Self::answer(state, &path, &body))
        };
        let (mut status, mut answer) = deliver(&mut state);
        if fate == Fate::DeliveredTwice {
            (status, answer) = deliver(&mut state);
        } else if fate == Fate::AnsweredThenOffline {
            state.offline = true;
        } else if fate != Fate::Answered {
            state.offline = fate == Fate::AppliedThenOffline;
            return lost();
        }
        let kind = if status >= 400 {
            "problem+json"
        } else {
            "json"
        };
        let content_type = format!("application/{kind}");
        Ok(json!({
            "type": "completed", "status": status,
            "headers": [{ "name": "content-type", "value": content_type }],
            "body": serde_json::to_vec(&answer).unwrap(),
        })
        .to_string())
    }

    fn cancel(&self, _dispatch_id: &str) {}
}

struct Device {
    runtime: Arc<Runtime>,
    platform: Arc<MemoryPlatform>,
}

fn new_replica() -> Arc<PlainReplica> {
    PlainReplica::new(InMemoryReplica::default())
}

fn runtime_status(runtime: &Runtime) -> RuntimeStatusProjection {
    let shown = runtime.shown(&ObservationRequest::RuntimeStatus { account_id: None });
    let RuntimeProjection::RuntimeStatus(status) = shown.unwrap() else {
        panic!("Runtime-status observation returned another projection");
    };
    status
}

fn items(runtime: &Runtime, account_id: &AccountId) -> Vec<crate::ItemProjection> {
    let session = runtime.opened(account_id).expect("the Account is unlocked");
    let shown = session.shown();
    shown.items.clone()
}

struct Kit {
    secret_key: String,
    recovery_key: String,
}

impl Device {
    async fn new(server: &Arc<SetupServer>) -> Self {
        Self::tab(server, &new_replica(), &MemoryPlatform::new()).await
    }

    /// A tab of the browser that has this stored data, with a Session of its own.
    async fn tab(
        server: &Arc<SetupServer>,
        replica: &Arc<PlainReplica>,
        browser: &Arc<MemoryPlatform>,
    ) -> Self {
        let platform = MemoryPlatform::new();
        let runtime = Runtime::with_configured_serialized_executors(
            replica.clone(),
            Arc::new(TabStorage {
                steps: Arc::default(),
                browser: browser.clone(),
                tab: platform.clone(),
            }),
            server.clone(),
            AuthClientConfig::new("browser".into(), ClientPlatform::Web, "0.5.2-test".into())
                .unwrap(),
        );
        runtime.open().await.unwrap();
        Self { runtime, platform }
    }

    async fn request(&self, request: RuntimeRequest) -> Result<RuntimeResponse, RuntimeError> {
        self.runtime
            .request(request, RequestCancellation::new())
            .await
    }

    async fn prepare(&self) -> Kit {
        let RuntimeResponse::SignupPrepared {
            secret_key,
            recovery_key,
        } = self.request(RuntimeRequest::PrepareSignup).await.unwrap()
        else {
            panic!("the kit must be answered")
        };
        Kit {
            secret_key: secret_key.to_string(),
            recovery_key: recovery_key.to_string(),
        }
    }

    async fn signed_up(server: &Arc<SetupServer>) -> (Self, Kit, AccountId) {
        let device = Self::new(server).await;
        let kit = device.prepare().await;
        let RuntimeResponse::SignupCompleted {
            account_id: Some(account_id),
        } = device.request(signup()).await.unwrap()
        else {
            panic!("the signup must open the Account")
        };
        (device, kit, account_id)
    }

    async fn begin_recovery(&self, email: &str) -> Result<RuntimeResponse, RuntimeError> {
        self.request(RuntimeRequest::SendRecoveryCode {
            server_url: "https://vault.example.com".into(),
            email: email.into(),
            insecure_transport_confirmed: false,
        })
        .await
    }

    async fn verify(&self, code: &str) -> RuntimeResponse {
        self.request(RuntimeRequest::VerifyRecovery {
            server_url: "https://vault.example.com".into(),
            email: EMAIL.into(),
            code: code.into(),
            insecure_transport_confirmed: false,
        })
        .await
        .unwrap()
    }

    async fn try_recovery_key(&self, key: &str) -> Result<RuntimeResponse, RuntimeError> {
        self.request(RuntimeRequest::PrepareRecovery {
            recovery_key: key.into(),
        })
        .await
    }

    /// Answers the new sheet, which does not count yet.
    async fn prepare_recovery(&self, kit: &Kit) -> Kit {
        match self.try_recovery_key(&kit.recovery_key).await.unwrap() {
            RuntimeResponse::RecoveryPrepared { kit } => {
                assert_eq!((&*kit.server_url, &*kit.email), (WHOLE_ADDRESS, EMAIL));
                Kit {
                    secret_key: kit.secret_key.unwrap().to_string(),
                    recovery_key: kit.recovery_key.unwrap().to_string(),
                }
            }
            _ => panic!("the Recovery Key must open the Account"),
        }
    }

    async fn recover(&self) -> Result<RuntimeResponse, RuntimeError> {
        self.request(RuntimeRequest::RecoverAccount {
            new_master_password: NEW_PASSWORD.into(),
        })
        .await
    }

    async fn change_the_password(&self, kit: &Kit) -> Kit {
        self.verify(CODE).await;
        let new = self.prepare_recovery(kit).await;
        assert!(matches!(
            self.recover().await.unwrap(),
            RuntimeResponse::AccountRecovered {
                account_id: Some(_)
            }
        ));
        new
    }

    async fn sign_in(
        &self,
        password: &str,
        secret_key: &str,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.request(RuntimeRequest::SignIn {
            server_url: "https://vault.example.com".into(),
            email: EMAIL.into(),
            master_password: password.into(),
            secret_key: secret_key.into(),
            insecure_transport_confirmed: false,
        })
        .await
    }

    fn access(&self) -> Vec<AccountAccessState> {
        runtime_status(&self.runtime)
            .accounts
            .iter()
            .map(|account| account.access)
            .collect()
    }
}

fn signup_with(invitation: Option<&str>) -> RuntimeRequest {
    RuntimeRequest::CompleteSignup {
        server_url: "https://vault.example.com".into(),
        email: "  Alice@Example.com ".into(),
        name: "Alice".into(),
        vault_name: "Privat".into(),
        master_password: PASSWORD.into(),
        invitation_token: invitation.map(Into::into),
        insecure_transport_confirmed: false,
    }
}

fn signup() -> RuntimeRequest {
    signup_with(None)
}

/// Opens what the Server stores exactly as `vault-crypto.ts` does, and returns the master unlock key.
fn open_as_the_person(user: &StoredUser, password: &str, kit: &Kit) -> [u8; 32] {
    let envelope = |json: &str| serde_json::from_str::<EncryptedData>(json).unwrap();
    let master_key =
        derive_master_key(password, &kit.secret_key, EMAIL, &current_kdf_profile()).unwrap();
    assert_eq!(
        decrypt_master_key(
            &envelope(&user.encrypted_master_key),
            &kit.recovery_key,
            EMAIL
        )
        .unwrap(),
        master_key
    );
    open_keys(user, EMAIL, password, &kit.secret_key)
}

/// The same without a Recovery Key.
fn open_keys(user: &StoredUser, email: &str, password: &str, secret_key: &str) -> [u8; 32] {
    let envelope = |json: &str| serde_json::from_str::<EncryptedData>(json).unwrap();
    let master_key =
        derive_master_key(password, secret_key, email, &current_kdf_profile()).unwrap();
    let keys = derive_keys_from_master_key(&master_key, email).unwrap();
    let private_key = decrypt(
        &envelope(&user.encrypted_private_key),
        &keys.master_unlock_key,
    )
    .unwrap();
    assert_eq!(
        bittery_crypto_core::public_key_from_private(&private_key).unwrap(),
        user.public_key
    );
    for (vault_id, encrypted, version) in &user.vault_keys {
        if vault_id == SHARED_VAULT {
            continue;
        }
        let wrapped: WrappedVaultKeyData = serde_json::from_str(encrypted).unwrap();
        assert_eq!(
            wrapped.context,
            VaultKeyWrapContext::new(vault_id, &user.id, *version)
        );
        decrypt_vault_key_with_muk(encrypted, &keys.master_unlock_key, &wrapped.context).unwrap();
    }
    assert_eq!(user.secret_key_hint, secret_key[..9]);
    keys.master_unlock_key
}

#[tokio::test]
async fn every_way_to_sign_up_ends_in_an_unlocked_account() {
    // The first person on a Server has no Invitation.
    for invitation in [None, Some("invitation-token-secret")] {
        let server = SetupServer::new();
        let device = Device::new(&server).await;
        let kit = device.prepare().await;
        let response = device.request(signup_with(invitation)).await.unwrap();

        assert!(matches!(
            response,
            RuntimeResponse::SignupCompleted {
                account_id: Some(_)
            }
        ));
        assert_eq!(device.access(), [AccountAccessState::Unlocked]);
        let sent = &server.sent("auth/signups")[0];
        assert_eq!(sent["email"], EMAIL);
        assert_eq!(sent["vaultName"], "Privat");
        assert_eq!(sent["invitationToken"].as_str(), invitation);
        assert_eq!(sent["recoveryKeyHint"], kit.recovery_key[..9]);
        open_as_the_person(&server.user(), PASSWORD, &kit);
    }
}

/// A kit without the secret part of the address opens nothing, and the person would find out too late.
#[tokio::test]
async fn there_is_no_kit_before_the_server_has_said_what_opens_it() {
    let server = SetupServer::new();
    let (device, kit, _) = Device::signed_up(&server).await;
    device.verify(CODE).await;
    server.state.lock().unwrap().hides_its_secret = true;
    let refused = device.try_recovery_key(&kit.recovery_key).await;
    let refused = refused.unwrap_err().code;
    assert_eq!(refused, RuntimeErrorCode::AuthenticationUnavailable);
    let nothing_to_save = device.recover().await.unwrap_err().code;
    assert_eq!(nothing_to_save, RuntimeErrorCode::AuthorityMissing);

    device.verify(CODE).await;
    server.state.lock().unwrap().hides_its_secret = false;
    device.prepare_recovery(&kit).await;
    device.recover().await.unwrap();
}

#[tokio::test]
async fn no_secret_leaves_core_except_the_two_keys_of_the_kit() {
    let server = SetupServer::new();
    let (device, kit, _) = Device::signed_up(&server).await;
    device.verify(CODE).await;
    let new = device.prepare_recovery(&kit).await;
    let recovered = device.recover().await.unwrap();

    let sent = server.all_sent();
    let status = serde_json::to_string(&runtime_status(&device.runtime)).unwrap();
    let debug = format!(
        "{recovered:?} {:?} {:?} {:?} {:?} {:?}",
        signup_with(Some("invitation-token-secret")),
        RuntimeRequest::PrepareRecovery {
            recovery_key: kit.recovery_key.as_str().into(),
        },
        RuntimeRequest::RecoverAccount {
            new_master_password: NEW_PASSWORD.into(),
        },
        RuntimeResponse::SignupPrepared {
            secret_key: kit.secret_key.as_str().into(),
            recovery_key: kit.recovery_key.as_str().into(),
        },
        RuntimeResponse::RecoveryPrepared {
            kit: crate::EmergencyKit {
                server_url: WHOLE_ADDRESS.into(),
                email: EMAIL.into(),
                secret_key: Some(new.secret_key.as_str().into()),
                recovery_key: Some(new.recovery_key.as_str().into()),
            },
        }
    );
    for secret in [
        &*kit.secret_key,
        &*kit.recovery_key,
        &*new.secret_key,
        &*new.recovery_key,
        PASSWORD,
        NEW_PASSWORD,
        "PRIVATE KEY",
    ] {
        assert!(!sent.contains(secret));
        assert!(!status.contains(secret));
        assert!(!debug.contains(secret));
    }
    assert!(!debug.contains("token-secret"));
    let answered = serde_json::to_string(&recovered).unwrap();
    assert!(!answered.contains("token-secret") && !answered.contains(&new.secret_key));
}

#[tokio::test]
async fn a_refused_signup_creates_nothing_and_drops_the_prepared_keys() {
    let server = SetupServer::new();
    Device::signed_up(&server).await;
    let device = Device::new(&server).await;
    device.prepare().await;

    let error = device.request(signup()).await.unwrap_err();
    assert_eq!(error.message, "Unable to create account");
    assert!(device.access().is_empty());
    let again = device.request(signup()).await.unwrap_err();
    assert_eq!(again.code, RuntimeErrorCode::AuthorityMissing);
    assert_eq!(server.sent("auth/signups").len(), 2);

    device.prepare().await;
    let expired = device
        .request(signup_with(Some("expired")))
        .await
        .unwrap_err();
    assert_eq!(expired.message, "Invitation has expired");
}

#[tokio::test]
async fn lock_cancel_and_close_drop_a_prepared_signup() {
    let server = SetupServer::new();
    let device = Device::new(&server).await;
    for drop_it in [
        RuntimeRequest::DiscardAccountSetup,
        RuntimeRequest::Lock {
            account_id: AccountId::from("another-account"),
        },
    ] {
        device.prepare().await;
        device.request(drop_it).await.unwrap();
        let error = device.request(signup()).await.unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::AuthorityMissing);
    }
    device.prepare().await;
    device.runtime.close().await;
    assert!(!device.runtime.holds_account_setup());
    assert!(server.sent("auth/signups").is_empty());
}

#[tokio::test]
async fn a_lost_signup_reply_is_settled_by_signing_in() {
    for (fate, expected) in [
        (Fate::AppliedReplyLost, None),
        (Fate::DeliveredTwice, None),
        (Fate::NeverArrived, Some(RuntimeErrorCode::NotApplied)),
        (
            Fate::AppliedThenOffline,
            Some(RuntimeErrorCode::OutcomeUnknown),
        ),
    ] {
        let server = SetupServer::new();
        let device = Device::new(&server).await;
        device.prepare().await;
        server.next_submission(fate);
        let result = device.request(signup()).await;

        assert_eq!(result.as_ref().err().map(|error| error.code), expected);
        assert_eq!(server.sent("auth/signups").len(), 1);
        assert_eq!(
            device.access(),
            if expected.is_none() {
                vec![AccountAccessState::Unlocked]
            } else {
                vec![]
            }
        );
    }
}

/// The sign-in behind the signup is refused as well. That leaves nothing unknown here.
#[tokio::test]
async fn a_closed_server_has_certainly_not_made_the_account() {
    let server = SetupServer::new();
    let device = Device::new(&server).await;
    device.prepare().await;
    server.state.lock().unwrap().is_closed = true;

    let refused = device.request(signup()).await.unwrap_err();
    assert_eq!(refused.code, RuntimeErrorCode::ServerClosed);
    assert!(device.access().is_empty());
    assert!(server.state.lock().unwrap().users.is_empty());
}

#[tokio::test]
async fn a_recovery_code_is_sent_without_a_word_about_the_account() {
    let server = SetupServer::new();
    let device = Device::new(&server).await;
    let send = || device.begin_recovery(" Alice@Example.com ");
    // Nobody has an Account here.
    assert_eq!(
        send().await.unwrap(),
        RuntimeResponse::RecoveryBegun {
            code_required: true
        }
    );
    assert_eq!(
        server.sent("auth/recovery-verifications"),
        [json!({ "email": EMAIL })]
    );
    server.state.lock().unwrap().too_often = Some("recovery-verifications");
    assert_eq!(
        send().await.unwrap_err().code,
        RuntimeErrorCode::RateLimited
    );
    server.set_offline(true);
    assert_eq!(
        send().await.unwrap_err().code,
        RuntimeErrorCode::ConnectionRequired
    );
}

/// The Server writes its emails in this language.
#[tokio::test]
async fn every_request_names_the_language_of_the_app() {
    let server = SetupServer::new();
    let (device, _, account_id) = Device::signed_up(&server).await;
    let ask = async || {
        server.state.lock().unwrap().languages.clear();
        device.verify(CODE).await;
        let _ = device
            .request(RuntimeRequest::ReadCurrentUser {
                account_id: account_id.clone(),
            })
            .await;
        let languages = server.state.lock().unwrap().languages.clone();
        assert!(languages.len() >= 2);
        languages
    };
    assert!(ask().await.iter().all(Option::is_none));
    // Somebody changes it while the app runs.
    for (language, tag) in [(WordLanguage::De, "de"), (WordLanguage::En, "en")] {
        let noted = device.request(RuntimeRequest::SetLanguage { language });
        assert_eq!(noted.await.unwrap(), RuntimeResponse::LanguageSet);
        assert!(ask().await.iter().all(|it| it.as_deref() == Some(tag)));
    }
}

#[tokio::test]
async fn recovery_replaces_the_password_and_both_keys() {
    let server = SetupServer::new();
    let (_, kit, _) = Device::signed_up(&server).await;
    let master_unlock_key = open_as_the_person(&server.user(), PASSWORD, &kit);
    let shared_key = "sealed-for-the-public-key";
    {
        let mut state = server.state.lock().unwrap();
        let user = state.users.get_mut(EMAIL).unwrap();
        let rotated = encrypt_vault_key_with_muk(
            &generate_encryption_key(),
            &master_unlock_key,
            &VaultKeyWrapContext::new(ROTATED_VAULT, &user.id, 4),
        );
        user.vault_keys
            .push((ROTATED_VAULT.into(), rotated.unwrap(), 4));
        user.vault_keys
            .push((SHARED_VAULT.into(), shared_key.into(), 9));
    }
    let device = Device::new(&server).await;

    assert_eq!(
        device.verify("000000").await,
        RuntimeResponse::RecoveryCodeChecked { accepted: false }
    );
    let too_early = device.try_recovery_key(&kit.recovery_key).await;
    assert_eq!(
        too_early.unwrap_err().code,
        RuntimeErrorCode::AuthorityMissing
    );
    assert_eq!(
        device.verify(CODE).await,
        RuntimeResponse::RecoveryCodeChecked { accepted: true }
    );
    // A malformed key, somebody else's key, and a lost connection leave the recovery in place.
    let another = bittery_crypto_core::generate_recovery_key();
    for wrong in ["R1-ABC", &another] {
        assert_eq!(
            device.try_recovery_key(wrong).await.unwrap(),
            RuntimeResponse::RecoveryKeyRejected
        );
    }
    server.set_offline(true);
    let offline = device.try_recovery_key(&kit.recovery_key).await;
    assert_eq!(
        offline.unwrap_err().code,
        RuntimeErrorCode::ConnectionRequired
    );
    server.set_offline(false);
    let new_kit = device.prepare_recovery(&kit).await;
    assert_ne!(new_kit.secret_key, kit.secret_key);
    assert_ne!(new_kit.recovery_key, kit.recovery_key);
    // Whoever only looks at the new sheet has changed nothing, and a lost connection keeps it.
    server.set_offline(true);
    assert_eq!(
        device.recover().await.unwrap_err().code,
        RuntimeErrorCode::ConnectionRequired
    );
    server.set_offline(false);
    open_as_the_person(&server.user(), PASSWORD, &kit);
    assert!(server
        .sent("auth/recovery-sessions/reset-password")
        .is_empty());
    // The same after too many requests, wherever the Server says so.
    for request in ["recovery-sessions/data", "/reset-password"] {
        server.state.lock().unwrap().too_often = Some(request);
        assert_eq!(
            device.recover().await.unwrap_err().code,
            RuntimeErrorCode::RateLimited
        );
    }

    assert!(matches!(
        device.recover().await.unwrap(),
        RuntimeResponse::AccountRecovered {
            account_id: Some(_)
        }
    ));
    assert_eq!(device.access(), [AccountAccessState::Unlocked]);
    open_as_the_person(&server.user(), NEW_PASSWORD, &new_kit);
    let sent = &server.sent("auth/recovery-sessions/reset-password")[1];
    assert_eq!(sent["encryptedVaultKeys"].as_array().unwrap().len(), 2);
    assert_eq!(server.user().vault_keys[2].1, shared_key);

    let other = Device::new(&server).await;
    assert!(other.sign_in(PASSWORD, &kit.secret_key).await.is_err());
    other
        .sign_in(NEW_PASSWORD, &new_kit.secret_key)
        .await
        .unwrap();

    // The old sheet opens nothing any more, also with a new code. The new one does.
    other.verify(CODE).await;
    assert_eq!(
        other.try_recovery_key(&kit.recovery_key).await.unwrap(),
        RuntimeResponse::RecoveryKeyRejected
    );
    other.prepare_recovery(&new_kit).await;
}

/// The key is right, so nobody may say that it is not. The person has to begin again.
#[tokio::test]
async fn a_recovery_without_a_code_is_over_once_the_server_sends_mail() {
    let server = SetupServer::new();
    let (_, kit, _) = Device::signed_up(&server).await;
    server.state.lock().unwrap().sends_no_mail = true;
    let device = Device::new(&server).await;
    device.begin_recovery(EMAIL).await.unwrap();
    server.state.lock().unwrap().sends_no_mail = false;

    assert!(device.try_recovery_key(&kit.recovery_key).await.is_err());
    assert!(!device.runtime.holds_account_setup());
    assert_eq!(
        device.begin_recovery(EMAIL).await.unwrap(),
        RuntimeResponse::RecoveryBegun {
            code_required: true
        }
    );
    device.verify(CODE).await;
    device.prepare_recovery(&kit).await;
}

/// The page can close before the recovery that it asked for has begun.
#[tokio::test]
async fn a_recovery_that_nobody_waits_for_any_more_does_not_begin() {
    let device = Device::new(&SetupServer::new()).await;
    let asked = device.runtime.until_any_lock().unwrap();
    let discarded = device.request(RuntimeRequest::DiscardAccountSetup).await;
    assert_eq!(discarded.unwrap(), RuntimeResponse::AccountSetupDiscarded);
    assert!(device
        .runtime
        .start_recovery(&asked, WHOLE_ADDRESS)
        .is_err());

    let asked = device.runtime.until_any_lock().unwrap();
    let begun = device
        .runtime
        .start_recovery(&asked, WHOLE_ADDRESS)
        .unwrap();
    assert!(asked.is_over() && !begun.is_over());
}

/// Somebody notices the wrong address while its key is still being checked.
#[tokio::test]
async fn a_recovery_that_began_later_is_the_one_that_counts() {
    let server = SetupServer::new();
    let (_, kit, _) = Device::signed_up(&server).await;
    let let_go = Arc::new(tokio::sync::Notify::new());
    {
        let mut state = server.state.lock().unwrap();
        state.sends_no_mail = true;
        state.held = Some(("recovery-verifications/verify", let_go.clone()));
    }
    let device = Device::new(&server).await;
    device.begin_recovery("bob@example.com").await.unwrap();
    let begin_again = async {
        while server.state.lock().unwrap().held.is_some() {
            tokio::task::yield_now().await;
        }
        device.begin_recovery(EMAIL).await.unwrap();
        let_go.notify_one();
    };
    let another = bittery_crypto_core::generate_recovery_key();
    let both = async { tokio::join!(device.try_recovery_key(&another), begin_again) };
    let limit = std::time::Duration::from_secs(5);
    let (earlier, ()) = tokio::time::timeout(limit, both).await.unwrap();
    assert!(earlier.is_err());
    device.prepare_recovery(&kit).await;
}

/// Whoever runs Bittery on a laptop has no mail server, and only the kit is left.
#[tokio::test]
async fn without_mail_the_recovery_key_alone_brings_the_person_back() {
    let server = SetupServer::new();
    let (_, kit, _) = Device::signed_up(&server).await;
    server.state.lock().unwrap().sends_no_mail = true;
    let device = Device::new(&server).await;

    assert_eq!(
        device.begin_recovery(EMAIL).await.unwrap(),
        RuntimeResponse::RecoveryBegun {
            code_required: false
        }
    );
    // Nothing that fails here ends the recovery, wherever it happens.
    let another = bittery_crypto_core::generate_recovery_key();
    for wrong in ["R1-ABC", &another] {
        assert_eq!(
            device.try_recovery_key(wrong).await.unwrap(),
            RuntimeResponse::RecoveryKeyRejected
        );
    }
    assert!(server.sent("auth/recovery-sessions/data").is_empty());
    for request in ["recovery-verifications/verify", "recovery-sessions/data"] {
        server.state.lock().unwrap().too_often = Some(request);
        let too_often = device.try_recovery_key(&kit.recovery_key).await;
        assert_eq!(too_often.unwrap_err().code, RuntimeErrorCode::RateLimited);
    }
    let new_kit = device.prepare_recovery(&kit).await;
    open_as_the_person(&server.user(), PASSWORD, &kit);

    device.recover().await.unwrap();
    assert_eq!(device.access(), [AccountAccessState::Unlocked]);
    open_as_the_person(&server.user(), NEW_PASSWORD, &new_kit);
    // The key itself never leaves the Device.
    let requests = server.state.lock().unwrap().requests.clone();
    let sent = serde_json::to_string(&requests).unwrap();
    assert!(!sent.contains(&kit.recovery_key) && !sent.contains(&new_kit.recovery_key));

    // The old sheet is worth nothing from now on.
    device.begin_recovery(EMAIL).await.unwrap();
    assert_eq!(
        device.try_recovery_key(&kit.recovery_key).await.unwrap(),
        RuntimeResponse::RecoveryKeyRejected
    );
}

#[tokio::test]
async fn a_recovery_goes_on_when_a_vault_gets_a_new_key_meanwhile() {
    let server = SetupServer::new();
    let (_, kit, _) = Device::signed_up(&server).await;
    let master_unlock_key = open_as_the_person(&server.user(), PASSWORD, &kit);
    let user = server.user();
    let vault_id = user.vault_keys[0].0.clone();
    let new_key = generate_encryption_key();
    let wrapped = encrypt_vault_key_with_muk(
        &new_key,
        &master_unlock_key,
        &VaultKeyWrapContext::new(&vault_id, &user.id, 2),
    );
    server.state.lock().unwrap().next_key = Some((vault_id.clone(), wrapped.unwrap(), 2));
    let device = Device::new(&server).await;

    let kit = device.change_the_password(&kit).await;

    let master_unlock_key = open_as_the_person(&server.user(), NEW_PASSWORD, &kit);
    let context = VaultKeyWrapContext::new(&vault_id, &user.id, 2);
    let stored = &server.user().vault_keys[0].1;
    assert_eq!(
        decrypt_vault_key_with_muk(stored, &master_unlock_key, &context).unwrap(),
        new_key
    );
    let sent = server.sent("auth/recovery-sessions/reset-password");
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0]["recoveryToken"], sent[1]["recoveryToken"]);
    assert_eq!(sent[0]["srpVerifier"], sent[1]["srpVerifier"]);
}

#[tokio::test]
async fn a_lost_reset_reply_is_settled_by_signing_in() {
    let signed_up = SetupServer::new();
    let (_, kit, _) = Device::signed_up(&signed_up).await;
    for (fate, expected) in [
        (Fate::AppliedReplyLost, None),
        (Fate::DeliveredTwice, None),
        (Fate::NeverArrived, Some(RuntimeErrorCode::NotApplied)),
        (
            Fate::AppliedThenOffline,
            Some(RuntimeErrorCode::OutcomeUnknown),
        ),
    ] {
        let server = SetupServer::new();
        let user = signed_up.user();
        let verifier = user.srp_verifier.clone();
        server
            .state
            .lock()
            .unwrap()
            .users
            .insert(EMAIL.into(), user);
        let device = Device::new(&server).await;
        device.verify(CODE).await;
        let new = device.prepare_recovery(&kit).await;
        server.next_submission(fate);
        let result = device.recover().await;

        assert_eq!(result.as_ref().err().map(|error| error.code), expected);
        assert_eq!(
            server.user().srp_verifier != verifier,
            fate != Fate::NeverArrived
        );
        assert_eq!(device.access().len(), usize::from(expected.is_none()));
        // The submission ended this recovery. One of the two sheets always opens the Account.
        assert_eq!(
            device.recover().await.unwrap_err().code,
            RuntimeErrorCode::AuthorityMissing
        );
        server.set_offline(false);
        device.verify(CODE).await;
        let counts = if fate == Fate::NeverArrived {
            &kit
        } else {
            &new
        };
        device.prepare_recovery(counts).await;
    }
}

impl Device {
    /// The creation that waits to be sent. This Server never answers it.
    async fn create_vault(&self, account_id: &AccountId) -> OperationRecord {
        self.request(RuntimeRequest::CreateVault {
            account_id: account_id.clone(),
            name: "Made offline".into(),
            vault_type: crate::CreateVaultType::Personal,
            icon: "lock".into(),
            short_form: None,
            color: None,
        })
        .await
        .unwrap();
        self.waiting_vault(account_id)
    }

    fn waiting_vault(&self, account_id: &AccountId) -> OperationRecord {
        let snapshot = self.runtime.replica.snapshot(account_id).unwrap();
        let mut creations = snapshot
            .operations
            .values()
            .filter(|operation| operation.kind == OperationKind::CreateVault);
        let creation = creations.next().unwrap().as_ref().clone();
        assert!(creations.next().is_none());
        creation
    }
}

fn sent_key(creation: &OperationRecord) -> String {
    let body: Value = serde_json::from_slice(&creation.request.body).unwrap();
    assert_eq!(body["name"], "Made offline");
    body["encryptedVaultKey"].as_str().unwrap().to_owned()
}

/// The person chose the new password here, or on another device and then signed in here.
#[tokio::test]
async fn a_waiting_vault_opens_with_the_new_password() {
    for recovered_here in [true, false] {
        let server = SetupServer::new();
        let (device, kit, account_id) = Device::signed_up(&server).await;
        let old = device.create_vault(&account_id).await;
        let edit = crate::test_fixtures::test_operation("offline-edit", "item-1");
        device.runtime.edit_account(&account_id, |state| {
            state.accept(edit.clone()).unwrap();
        });
        let waiting = device.runtime.require_snapshot(&account_id).unwrap();
        let edit = waiting.operation("offline-edit").unwrap().clone();
        device
            .request(RuntimeRequest::Lock {
                account_id: account_id.clone(),
            })
            .await
            .unwrap();

        let kit = if recovered_here {
            device.change_the_password(&kit).await
        } else {
            let other = Device::new(&server).await;
            let new = other.change_the_password(&kit).await;
            device.sign_in(NEW_PASSWORD, &new.secret_key).await.unwrap();
            new
        };

        assert_eq!(device.access(), [AccountAccessState::Unlocked]);
        let after = device.runtime.replica.snapshot(&account_id).unwrap();
        assert_eq!(after.operations.len(), 2);
        assert!(after
            .operations
            .values()
            .any(|operation| **operation == edit));
        let new = device.waiting_vault(&account_id);
        assert_eq!(new.target, old.target);
        assert_ne!(new.operation_id, old.operation_id);
        assert_eq!(new.accepted_as, Some(old.operation_id));
        let master_unlock_key = open_as_the_person(&server.user(), NEW_PASSWORD, &kit);
        let context = VaultKeyWrapContext::new(new.vault_id(), &server.user().id, 1);
        decrypt_vault_key_with_muk(&sent_key(&new), &master_unlock_key, &context)
            .expect("the waiting Vault opens with the new password");
    }
}

/// Only the reply was lost, so whoever changed the password wrapped the key of this Vault too.
#[tokio::test]
async fn a_vault_that_the_server_already_has_is_not_created_again() {
    let server = SetupServer::new();
    let (device, kit, account_id) = Device::signed_up(&server).await;
    let creation = device.create_vault(&account_id).await;
    let arrived = (creation.vault_id().to_owned(), sent_key(&creation), 1);
    {
        let mut state = server.state.lock().unwrap();
        state.users.get_mut(EMAIL).unwrap().vault_keys.push(arrived);
    }

    let other = Device::new(&server).await;
    let new = other.change_the_password(&kit).await;
    device.sign_in(NEW_PASSWORD, &new.secret_key).await.unwrap();

    let waiting = device.waiting_vault(&account_id);
    assert_eq!(waiting.operation_id, creation.operation_id);
    assert_eq!(waiting.request, creation.request);
    open_as_the_person(&server.user(), NEW_PASSWORD, &new);
}

/// Anybody can wrap a key for a public key, also the Server.
fn key_of_the_server(user: &StoredUser, vault_id: &str, version: u64) -> String {
    let key = generate_encryption_key();
    let context = VaultKeyWrapContext::new(vault_id, &user.id, version);
    encrypt_vault_key_for_member(&key, &user.public_key, &context).unwrap()
}

async fn saves(device: &Device, account_id: &AccountId) -> Result<RuntimeResponse, RuntimeError> {
    let snapshot = device.runtime.replica.snapshot(account_id).unwrap();
    let vault_id = snapshot.vaults.keys().next().unwrap().clone();
    device
        .request(RuntimeRequest::CreateItem {
            account_id: account_id.clone(),
            vault_id,
            draft: super::test_runtime::login("Secret"),
        })
        .await
}

#[tokio::test]
async fn the_first_vault_keeps_the_key_that_was_made_at_the_signup() {
    let server = SetupServer::new();
    server.state.lock().unwrap().names_its_own_key = true;
    let (device, _, account_id) = Device::signed_up(&server).await;

    let error = saves(&device, &account_id).await.unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::VaultKeyUnconfirmed);

    let server = SetupServer::new();
    let (device, _, account_id) = Device::signed_up(&server).await;
    saves(&device, &account_id).await.unwrap();
}

#[tokio::test]
async fn a_recovery_keeps_the_keys_that_it_opened() {
    let server = SetupServer::new();
    let (_, kit, _) = Device::signed_up(&server).await;
    server.state.lock().unwrap().names_its_own_key = true;
    let device = Device::new(&server).await;
    device.change_the_password(&kit).await;

    let account_id = runtime_status(&device.runtime).accounts[0]
        .account_id
        .clone();
    let error = saves(&device, &account_id).await.unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::VaultKeyUnconfirmed);
}

/// The code is in a mail and the key on paper or in another app. So whoever fetches them goes on afterwards.
#[cfg(feature = "mobile")]
#[tokio::test]
async fn a_recovery_goes_on_after_a_look_into_another_app() {
    let server = SetupServer::new();
    let (device, kit, account_id) = Device::signed_up(&server).await;
    let on_leaving = RuntimeRequest::SetInactivityTimeout {
        account_id: account_id.clone(),
        timeout_ms: 0,
    };
    device.request(on_leaving).await.unwrap();
    let leave = async || {
        let left = RuntimeRequest::AppLeft {
            awaits_answer: false,
        };
        device.request(left).await.unwrap();
    };
    // The Account is open and locks now. Its password is forgotten, and the code has just come.
    device.verify(CODE).await;
    leave().await;
    assert_eq!(device.access(), [AccountAccessState::Locked]);
    device.prepare_recovery(&kit).await;
    leave().await;
    let recovered = device.recover().await.unwrap();

    assert!(matches!(
        recovered,
        RuntimeResponse::AccountRecovered {
            account_id: Some(_)
        }
    ));
}

#[tokio::test]
async fn a_recovered_account_remembers_the_paired_desktop_after_restart() {
    recover_through_alternate(Fate::Answered).await;
}

#[tokio::test]
async fn a_reset_acknowledged_before_a_disconnect_keeps_the_account_after_restart() {
    recover_through_alternate(Fate::AnsweredThenOffline).await;
}

#[tokio::test]
async fn a_reset_with_a_lost_reply_keeps_the_account_after_restart() {
    recover_through_alternate(Fate::AppliedThenOffline).await;
}

async fn recover_through_alternate(fate: Fate) {
    use super::test_server::SAVED_ROUTE;
    let server = SetupServer::new();
    server.state.lock().unwrap().sends_no_mail = true;
    let replica = new_replica();
    let disk = MemoryPlatform::new();
    let open_phone = async || {
        let runtime = Runtime::with_configured_serialized_executors(
            replica.clone(),
            disk.clone(),
            server.clone(),
            AuthClientConfig::new("phone".into(), ClientPlatform::Mobile, "0.5.2-test".into())
                .unwrap(),
        );
        runtime.open().await.unwrap();
        Device {
            runtime,
            platform: disk.clone(),
        }
    };
    let device = open_phone().await;
    let kit = device.prepare().await;
    let mut create = signup();
    let RuntimeRequest::CompleteSignup { server_url, .. } = &mut create else {
        unreachable!()
    };
    *server_url = format!("{WHOLE_ADDRESS}?pin={}", "ab".repeat(32));
    let link = server_url.replace("https://vault.example.com", SAVED_ROUTE);
    let RuntimeResponse::SignupCompleted {
        account_id: Some(original),
    } = device.request(create).await.unwrap()
    else {
        panic!("signup")
    };
    device
        .request(RuntimeRequest::ChangeServerRoute {
            account_id: original.clone(),
            address: SAVED_ROUTE.into(),
            remove: false,
        })
        .await
        .unwrap();
    let waiting = device.create_vault(&original).await;
    server.state.lock().unwrap().primary_gone = true;
    device
        .request(RuntimeRequest::SendRecoveryCode {
            server_url: link.clone(),
            email: EMAIL.into(),
            insecure_transport_confirmed: false,
        })
        .await
        .unwrap();
    let RuntimeResponse::RecoveryPrepared { kit } =
        device.try_recovery_key(&kit.recovery_key).await.unwrap()
    else {
        panic!("kit")
    };
    assert!(kit.server_url.as_str() == link);
    server.set_offline(true);
    assert_eq!(
        device.recover().await.unwrap_err().code,
        RuntimeErrorCode::ConnectionRequired
    );
    server.set_offline(false);
    server.next_submission(fate);
    let result = device.recover().await;
    match fate {
        Fate::Answered => assert_eq!(
            result.unwrap(),
            RuntimeResponse::AccountRecovered {
                account_id: Some(original.clone())
            }
        ),
        Fate::AnsweredThenOffline => assert!(matches!(
            result,
            Ok(RuntimeResponse::AccountRecovered { account_id: None })
        )),
        Fate::AppliedThenOffline => {
            assert_eq!(result.unwrap_err().code, RuntimeErrorCode::OutcomeUnknown)
        }
        _ => unreachable!(),
    }
    device.runtime.close().await;
    let again = open_phone().await;
    if fate != Fate::Answered {
        server.set_offline(false);
        let answer = again
            .request(RuntimeRequest::SignIn {
                server_url: kit.server_url.to_string(),
                email: EMAIL.into(),
                master_password: NEW_PASSWORD.into(),
                secret_key: kit.secret_key.unwrap().to_string(),
                insecure_transport_confirmed: false,
            })
            .await
            .unwrap();
        assert!(
            matches!(answer, RuntimeResponse::SignedIn { account_id, .. } if account_id == original)
        );
    }
    let pending = again.waiting_vault(&original);
    assert_eq!(pending.target, waiting.target);
    assert_eq!(pending.accepted_as, Some(waiting.operation_id));
    let state = again.runtime.require_snapshot(&original).unwrap();
    let metadata = again
        .runtime
        .platform_storage
        .load_account_metadata(&original, &state.incarnation)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(metadata.routes, [SAVED_ROUTE]);
    assert_eq!(runtime_status(&again.runtime).accounts.len(), 1);
    assert_eq!(
        runtime_status(&again.runtime).accounts[0]
            .display_identity
            .as_ref()
            .unwrap()
            .uses_desktop_server,
        Some(true)
    );
}
