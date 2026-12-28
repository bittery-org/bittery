//! The one fake Server of the Runtime tests.
//!
//! It decides like the real one: access, then key version, then Item version, and it keeps every
//! answer under its Operation ID. Tests make it offline, let it lose replies, replace keys, revoke
//! access and hide Vaults, and then ask what it stored.
use super::*;
use crate::{
    http_transport::SerializedHttpExecutor,
    replica::{
        AuthorityAttachmentRecord, AuthorityItemCategory, AuthorityItemRecord,
        MAX_IMPORT_ITEMS as MAX_IMPORT,
    },
    test_fixtures::{own_key_pair, TEST_VAULT_KEY},
    ItemDraft,
};
use async_trait::async_trait;
use bittery_crypto_core::{
    attachment_blob::{AttachmentBlobEncryptor, AttachmentBlobScope},
    decrypt_with_aad, encrypt_vault_key_for_member, encrypt_vault_key_with_muk, encrypt_with_aad,
    rewrap_attachment_key,
    srp6a::Ephemeral,
    AadContext, EncryptedData, SrpServer, VaultKeyWrapContext,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub(super) const USER: &str = "user-1";
pub(super) const SAVED_ROUTE: &str = "https://vpn.example.test";
pub(super) const DHCP_FIRST: &str = "https://192.168.0.4:48220";
pub(super) const DHCP_NEXT: &str = "https://192.168.0.5:48220";
/// Somebody else, whom a test does not name.
const NEIGHBOUR_USER: &str = "user-2";
pub(super) const CREATED_AT: &str = "2026-08-23T00:00:00Z";

pub(super) const EMAIL: &str = "user-1@example.com";
pub(super) const PASSWORD: &str = "correct horse battery staple";
pub(super) const SECRET_KEY: &str = "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2";

/// How the person signs in, and the private key that this opens.
#[derive(Clone)]
pub(super) struct Credentials {
    srp_salt: String,
    srp_verifier: String,
    pub(super) master_unlock_key: [u8; 32],
    pub(super) encrypted_private_key: String,
}

impl Credentials {
    fn new(password: &str, iterations: Option<u32>) -> Self {
        let mut kdf = bittery_crypto_core::current_kdf_profile();
        kdf.iterations = iterations.unwrap_or(kdf.iterations);
        let created =
            crate::account_keys::AccountCredentials::with_profile(EMAIL, password, SECRET_KEY, kdf);
        let created = created.unwrap();
        let private_key = &own_key_pair().private_key;
        let sealed = bittery_crypto_core::encrypt(private_key, &*created.master_unlock_key);
        Self {
            master_unlock_key: *created.master_unlock_key,
            encrypted_private_key: serde_json::to_string(&sealed.unwrap()).unwrap(),
            srp_salt: created.srp_salt,
            srp_verifier: created.srp_verifier,
        }
    }

    /// Those of every new Server.
    pub(super) fn first() -> &'static Self {
        static FIRST: std::sync::OnceLock<Credentials> = std::sync::OnceLock::new();
        FIRST.get_or_init(|| Self::new(PASSWORD, None))
    }
}

/// How this Account holds the key of a Vault.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Holds {
    AsOwner,
    AsMember,
}

#[derive(Clone)]
pub(super) struct ServerVault {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) icon: Option<String>,
    pub(super) short_form: Value,
    pub(super) color: Value,
    pub(super) shared: bool,
    pub(super) role: &'static str,
    pub(super) holds: Holds,
    pub(super) key: [u8; 32],
    pub(super) key_version: i32,
    pub(super) wrapped_key: String,
    /// Everybody else who is in it, in the order they joined.
    pub(super) others: Vec<ServerMember>,
    /// Who lost access to it.
    pub(super) former: Vec<Value>,
}

#[derive(Clone)]
pub(super) struct ServerMember {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) role: &'static str,
}

impl ServerMember {
    fn json(&self) -> Value {
        let email = format!("{}@example.com", self.id);
        json!({ "userId": self.id, "name": self.name, "email": email, "role": self.role })
    }
}

impl ServerVault {
    fn json(&self, name: &str) -> Value {
        let person = ServerMember {
            id: USER.into(),
            name: name.into(),
            role: self.role,
        };
        let members = [&person].into_iter().chain(&self.others);
        let members: Vec<_> = members.map(ServerMember::json).collect();
        json!({
            "id": self.id, "name": self.name, "icon": self.icon, "imageUrl": null,
            "shortForm": self.short_form, "color": self.color,
            "vaultType": if self.shared { "team" } else { "personal" },
            "role": self.role,
            "encryptedVaultKey": self.wrapped_key,
            "keyVersion": self.key_version, "keyRotationDue": false, "members": members, "formerMembers": self.former,
        })
    }
}

#[derive(Clone, Debug)]
pub(super) struct Received {
    pub(super) method: String,
    pub(super) path: String,
    pub(super) query: String,
    pub(super) body: Vec<u8>,
    pub(super) headers: Vec<(String, String)>,
}

impl Received {
    pub(super) fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }

    pub(super) fn header(&self, name: &str) -> Option<&str> {
        let mut headers = self.headers.iter();
        headers
            .find(|(header, _)| header.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

/// What the Server decided about one Operation, for these request bytes only.
#[derive(Clone)]
struct Decision {
    request: (String, Vec<u8>),
    outcome: Value,
}

/// One tab that is signed in. A renewal replaces the token, and the replaced one counts for one more
/// minute. An ended Session cannot be renewed.
struct Session {
    token: String,
    ends_at_ms: u64,
    replaced: Option<(String, u64)>,
}

pub(super) const NEIGHBOUR: &str = "https://other.example.test";
/// The secret parts of the two addresses. Neither Server answers without its own.
pub(super) const DOOR: &str = "k7qm-x2pd-9rtw-h4vz-c3nb";
pub(super) const NEIGHBOUR_DOOR: &str = "nnnn-eeee-gggg-hhhh-bbbb";
pub(super) const SESSION_MS: u64 = 24 * 3_600_000;

pub(super) struct ServerState {
    pub(super) credentials: Credentials,
    /// The email address in the answer to a sign-in.
    pub(super) names_email: String,
    /// Where the files are, in every address for one.
    pub(super) storage: String,
    /// What this User is called, and when they showed that they have their Emergency Kit.
    pub(super) name: String,
    pub(super) kit_checked_at: Option<&'static str>,
    login_attempts: BTreeMap<String, (Ephemeral, String)>,
    /// The service that knows leaked passwords: whole hashes, and how often each was found.
    pub(super) leaks: Vec<(String, u64)>,
    pub(super) asked_about_leaks: Vec<Received>,
    /// The Digital Asset Links of a website, with their status. Nobody answers for the others.
    pub(super) asset_links: HashMap<String, (u16, String)>,
    pub(super) asked_for_links: Vec<Value>,
    /// Something else that comes back from there. `None` is no answer.
    pub(super) leak_service: Option<Option<Value>>,
    /// Set when the person has no room for one more file.
    pub(super) reached_file_limit: Option<u32>,
    /// Asks for this many instead of what the Account has.
    pub(super) kdf_iterations: Option<u32>,
    /// Tokens of the Sessions that somebody signed out of.
    pub(super) signed_out: Vec<String>,
    /// The code that the token of an ended Session gets, if somebody else ended it.
    ended: BTreeMap<String, &'static str>,
    sessions: Vec<Session>,
    issued_tokens: usize,
    /// How long a Session lasts.
    pub(super) session_ms: u64,
    pub(super) now_ms: u64,
    pub(super) renewals: usize,
    /// Requests whose method and path contain this get this answer, whatever they ask for.
    pub(super) strange: Option<(String, Value)>,
    /// Says that it has taken an edit, counts it, and keeps the content that it had.
    pub(super) keeps_old_content: bool,
    /// Requests that were refused because of their Session.
    pub(super) refused_sessions: usize,
    pub(super) vaults: Vec<ServerVault>,
    pub(super) items: Vec<AuthorityItemRecord>,
    pub(super) team: super::test_team::Team,
    decisions: BTreeMap<String, Decision>,
    /// Every Operation that changed something, in order.
    pub(super) effects: Vec<String>,
    events: Vec<Value>,
    pub(super) received: Vec<Received>,
    pub(super) offline: bool,
    /// The secret part of its address.
    pub(super) door: String,
    pub(super) tls_key: Option<crate::TlsPin>,
    pub(super) desktop: bool,
    pub(super) bare_probes: usize,
    /// The transport is a browser with the cookie, so the secret is in no header.
    pub(super) has_cookie: bool,
    /// Accepted work gets no answer, everything else does.
    pub(super) writes_fail: bool,
    /// Decides, and drops the answer.
    pub(super) lose_replies: usize,
    /// The same for a request about a file.
    pub(super) lose_file_replies: usize,
    pub(super) page_size: usize,
    pub(super) refreshes: usize,
    /// The Vaults that stay, while Travel mode is on.
    pub(super) staying: Option<Vec<String>>,
    pub(super) travel_policy_unreadable: bool,
    /// Requests whose path contains this wait until it is cleared.
    pub(super) stalled: Option<String>,
    /// Answers only that it cannot say what it has.
    pub(super) sync_fails: bool,
    /// Answers to requests whose path contains this are ready, and arrive one by one with `let_arrive`.
    pub(super) on_the_way: Option<String>,
    pub(super) refuses_files: bool,
    pub(super) refuses_new_vaults: bool,
    /// How many events there ever were. No restore changes that, so no two events have the same ID.
    issued_events: usize,
    /// Cursors that this Server does not know any more.
    pub(super) forgotten_cursors: Vec<String>,
    /// Refuses the key of every Vault as replaced.
    pub(super) always_superseded: bool,
    /// Always says that there are more changes.
    pub(super) never_ends: bool,
}

#[derive(Clone)]
pub(super) struct Backup {
    vaults: Vec<ServerVault>,
    items: Vec<AuthorityItemRecord>,
    events: Vec<Value>,
}

/// What a Device waits for: something on this Device, which always comes to an end, or the network.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Step {
    Local,
    Network,
}

/// Stops a Device at one of the places where it waits. A test does something there and then lets it
/// go on. The network never answers after that.
#[derive(Default)]
pub(super) struct Steps {
    state: Mutex<StepState>,
    changed: tokio::sync::Notify,
}

#[derive(Default)]
struct StepState {
    /// How many more go through.
    left: Option<usize>,
    is_reached: bool,
    /// Whatever happens on the Device goes on.
    only_network: bool,
    /// Whoever comes after the first one goes on.
    only_one: bool,
}

impl Steps {
    pub(super) fn stop_at_the_network(&self) {
        *self.state.lock().unwrap() = StepState {
            left: Some(0),
            only_network: true,
            ..StepState::default()
        };
    }

    pub(super) fn stop_after(&self, steps: usize) {
        *self.state.lock().unwrap() = StepState {
            left: Some(steps),
            ..StepState::default()
        };
    }

    /// Stops only the first one that comes there.
    pub(super) fn hold_one_after(&self, steps: usize) {
        *self.state.lock().unwrap() = StepState {
            left: Some(steps),
            only_one: true,
            ..StepState::default()
        };
    }

    pub(super) fn go_on(&self) {
        self.state.lock().unwrap().left = None;
        self.changed.notify_waiters();
    }

    pub(super) async fn reached(&self) {
        self.until(|state| state.is_reached).await;
    }

    pub(super) async fn pass(&self, step: Step) {
        {
            let mut state = self.state.lock().unwrap();
            let is_later = state.only_one && state.is_reached;
            if is_later || (state.only_network && step == Step::Local) {
                return;
            }
            match &mut state.left {
                None => return,
                Some(0) => {}
                Some(left) => {
                    *left -= 1;
                    return;
                }
            }
            state.is_reached = true;
        }
        let only_one = self.state.lock().unwrap().only_one;
        self.changed.notify_waiters();
        if step == Step::Network && !only_one {
            return std::future::pending().await;
        }
        self.until(|state| state.left.is_none()).await;
    }

    async fn until(&self, is_so: impl Fn(&StepState) -> bool) {
        loop {
            let mut changed = std::pin::pin!(self.changed.notified());
            changed.as_mut().enable();
            if is_so(&self.state.lock().unwrap()) {
                return;
            }
            changed.await;
        }
    }
}

pub(super) struct TestServer {
    pub(super) steps: Arc<Steps>,
    state: Mutex<ServerState>,
    /// The Server of another Account, under `NEIGHBOUR`.
    neighbour: Mutex<Option<Arc<TestServer>>>,
    changed: tokio::sync::Notify,
    arrivals: tokio::sync::Semaphore,
    streams: Mutex<HashMap<String, usize>>,
    calls: AtomicU64,
}

/// Whoever wrote the content is part of what it is sealed for.
fn item_scope(item: &AuthorityItemRecord) -> AadContext {
    AadContext {
        user_id: item.encrypted_by_user_id.clone(),
        ..seal_scope(&item.vault_id, &item.id, "item", item.encryption_version)
    }
}

pub(super) fn seal_scope(vault_id: &str, id: &str, entity_type: &str, version: i32) -> AadContext {
    AadContext {
        vault_id: vault_id.into(),
        entity_id: id.into(),
        entity_type: entity_type.into(),
        version: version as u64,
        user_id: USER.into(),
    }
}

pub(super) fn wrapped_vault_key(
    holds: Holds,
    vault_id: &str,
    key: &[u8; 32],
    version: i32,
) -> String {
    match holds {
        Holds::AsOwner => encrypt_vault_key_with_muk(
            key,
            &Credentials::first().master_unlock_key,
            &VaultKeyWrapContext::new(vault_id, USER, version as u64),
        ),
        Holds::AsMember => {
            let context = VaultKeyWrapContext::new(vault_id, USER, version as u64);
            encrypt_vault_key_for_member(key, &own_key_pair().public_key, &context)
        }
    }
    .unwrap()
}

/// The page of a captive portal, which answers everything itself.
pub(super) fn portal(status: u16) -> Value {
    json!({
        "type": "completed", "status": status,
        "headers": [{ "name": "content-type", "value": "text/html" }],
        "body": b"<html>Please sign in to this network</html>".as_slice(),
    })
}

pub(super) fn completed(status: u16, body: &Value) -> Value {
    let content_type = if status < 400 {
        "application/json"
    } else {
        "application/problem+json"
    };
    json!({
        "type": "completed",
        "status": status,
        "headers": [{ "name": "content-type", "value": content_type }],
        "body": serde_json::to_vec(body).unwrap(),
    })
}

pub(super) fn problem(status: u16, code: &str) -> Value {
    completed(
        status,
        &json!({
            "type": "about:blank", "title": code, "status": status, "detail": code, "instance": "/",
            "requestId": "request-1", "code": code, "retryable": false
        }),
    )
}

fn network_failure() -> Value {
    json!({ "type": "networkFailure" })
}

fn rejected(code: &str) -> Value {
    json!({ "status": "rejected", "code": code })
}

fn applied(item: &AuthorityItemRecord) -> Value {
    json!({ "status": "applied", "itemId": item.id, "version": item.version })
}

fn text(body: &Value, name: &str) -> String {
    let value = body[name].as_str();
    value
        .unwrap_or_else(|| panic!("{name} is missing in {body}"))
        .into()
}

fn take_sealed(item: &mut AuthorityItemRecord, body: &Value) {
    item.encrypted_data = text(body, "encryptedData");
    item.encryption_iv = text(body, "encryptionIv");
    item.encryption_version = item.version;
    item.encrypted_by_user_id = USER.into();
}

impl ServerState {
    fn issue_token(&mut self) -> String {
        self.issued_tokens += 1;
        format!("session-token-{}", self.issued_tokens)
    }

    /// Answers the token and when it ends.
    pub(super) fn sign_in(&mut self) -> (String, u64) {
        let token = self.issue_token();
        let ends_at_ms = self.now_ms + self.session_ms;
        self.sessions.push(Session {
            token: token.clone(),
            ends_at_ms,
            replaced: None,
        });
        (token, ends_at_ms)
    }

    /// More than a minute after the renewal.
    pub(super) fn forget_replaced_tokens(&mut self) {
        for session in &mut self.sessions {
            session.replaced = None;
        }
    }

    pub(super) fn last_event(&self) -> String {
        self.cursor()["id"].as_str().unwrap().into()
    }

    pub(super) fn rename_vault(&mut self, vault_id: &str, name: &str) {
        self.vault_mut(vault_id).name = name.into();
        self.event("vault_updated", "vault", vault_id, Some(vault_id));
    }

    /// Somebody stored something that no key opens.
    pub(super) fn spoil_item(&mut self, item_id: &str) {
        let item = self.item_mut(item_id).unwrap();
        item.version += 1;
        item.encryption_version = item.version;
        item.encrypted_data = "AAAA".into();
        let vault_id = item.vault_id.clone();
        self.event("item_updated", "item", item_id, Some(&vault_id));
    }

    pub(super) fn end_sessions(&mut self) {
        self.sessions.clear();
    }

    /// What a backup has of it.
    pub(super) fn backup(&self) -> Backup {
        Backup {
            vaults: self.vaults.clone(),
            items: self.items.clone(),
            events: self.events.clone(),
        }
    }

    pub(super) fn restore(&mut self, backup: &Backup) {
        self.vaults = backup.vaults.clone();
        self.items = backup.items.clone();
        self.events = backup.events.clone();
    }

    pub(super) fn open_sessions(&self) -> usize {
        self.sessions.len()
    }

    /// The person changes the master password on another device.
    pub(super) fn change_password(&mut self, password: &str) {
        let new = Credentials::new(password, self.kdf_iterations);
        let old = std::mem::replace(&mut self.credentials, new);
        let new = self.credentials.master_unlock_key;
        for vault in &mut self.vaults {
            if vault.holds == Holds::AsOwner {
                let scope = VaultKeyWrapContext::new(&vault.id, USER, vault.key_version as u64);
                let (key, _) = crate::account_keys::open_owner_vault_key(
                    &vault.wrapped_key,
                    &vault.id,
                    USER,
                    &old.master_unlock_key,
                )
                .unwrap();
                vault.wrapped_key = encrypt_vault_key_with_muk(&key, &new, &scope).unwrap();
            }
        }
        self.end_sessions();
    }

    /// A Device sends new credentials with everything that is sealed under them.
    fn take_credentials(&mut self, body: &Value) {
        self.credentials.srp_salt = text(body, "srpSalt");
        self.credentials.srp_verifier = text(body, "srpVerifier");
        self.credentials.encrypted_private_key = text(body, "encryptedPrivateKey");
        for key in body["encryptedVaultKeys"].as_array().unwrap() {
            self.vault_mut(&text(key, "vaultId")).wrapped_key = text(key, "encryptedVaultKey");
        }
        self.end_sessions();
    }

    /// Whoever proves the password gets what the Server returns for it.
    fn prove(&mut self, attempt_id: &str, body: &Value) -> Option<String> {
        let (ephemeral, server_name) = self.login_attempts.remove(attempt_id)?;
        let srp = SrpServer::default();
        let session = srp.derive_session(
            &ephemeral.secret,
            body["clientPublicKey"].as_str()?,
            &self.credentials.srp_salt,
            &server_name,
            &self.credentials.srp_verifier,
            body["clientProof"].as_str()?,
        );
        session.ok().map(|session| session.proof.clone())
    }

    /// The requests that need no Session.
    fn login(&mut self, request: &Received) -> Option<Value> {
        let steps = request.path.strip_prefix("/api/v1/auth/login-attempts")?;
        let Some(attempt_id) = steps.strip_prefix('/') else {
            let srp = SrpServer::default();
            let ephemeral = srp.generate_ephemeral(&self.credentials.srp_verifier);
            let ephemeral = ephemeral.unwrap();
            let id = format!("attempt-{}", self.received.len());
            let kdf = bittery_crypto_core::current_kdf_profile();
            let answer = json!({
                "attemptId": id, "salt": self.credentials.srp_salt,
                "serverPublicKey": ephemeral.public,
                "kdfParams": {
                    "algorithm": kdf.algorithm,
                    "memoryKib": kdf.memory_kib,
                    "iterations": self.kdf_iterations.unwrap_or(kdf.iterations),
                    "parallelism": kdf.parallelism,
                    "schemaVersion": kdf.schema_version
                }
            });
            let server_name = text(&request.json(), "serverName");
            self.login_attempts.insert(id, (ephemeral, server_name));
            return Some(completed(201, &answer));
        };
        let attempt_id = attempt_id.trim_end_matches("/finish");
        let Some(proof) = self.prove(attempt_id, &request.json()) else {
            return Some(problem(401, "UNAUTHORIZED"));
        };
        if self.team.locked.iter().any(|user_id| user_id == USER) {
            return Some(problem(403, "ACCOUNT_LOCKED"));
        }
        let (token, ends_at_ms) = self.sign_in();
        let keys = self.vaults.iter().map(|vault| {
            json!({
                "vaultId": vault.id, "vaultName": vault.name,
                "vaultType": if vault.shared { "team" } else { "personal" },
                "encryptedVaultKey": vault.wrapped_key, "role": vault.role,
                "keyVersion": vault.key_version
            })
        });
        let keys: Vec<_> = keys.collect();
        Some(completed(
            200,
            &json!({
                "expiresAt": super::create::rfc3339(ends_at_ms).unwrap(),
                "serverProof": proof, "sessionId": format!("session-of-{token}"), "token": token,
                "user": {
                    "id": USER, "email": self.names_email, "name": self.name,
                    "publicKey": own_key_pair().public_key,
                    "encryptedPrivateKey": self.credentials.encrypted_private_key,
                    "secretKeyHint": &SECRET_KEY[..9]
                },
                "vaultKeys": { "hasMore": false, "items": keys, "nextCursor": null }
            }),
        ))
    }

    fn me(&self) -> Value {
        json!({
            "id": USER, "email": EMAIL, "name": self.name, "role": "owner",
            "publicKey": own_key_pair().public_key,
            "encryptedPrivateKey": self.credentials.encrypted_private_key,
            "secretKeyHint": &SECRET_KEY[..9], "hasRecoveryKey": true,
            "createdAt": CREATED_AT, "passwordChangedAt": CREATED_AT,
            "recoveryKeyCreatedAt": CREATED_AT, "kitCheckedAt": self.kit_checked_at
        })
    }

    fn session(&mut self, request: &Received) -> Option<&mut Session> {
        let token = request.header("authorization")?.strip_prefix("Bearer ")?;
        let now_ms = self.now_ms;
        self.sessions.iter_mut().find(|session| {
            let replaced = session.replaced.as_ref();
            session.ends_at_ms > now_ms
                && (session.token == token
                    || replaced.is_some_and(|(old, until)| old == token && *until > now_ms))
        })
    }

    fn renew(&mut self, request: &Received) -> Value {
        let (token, now_ms) = (self.issue_token(), self.now_ms);
        let ends_at_ms = now_ms + self.session_ms;
        let used = request.header("authorization").unwrap_or_default();
        let used = used.trim_start_matches("Bearer ").to_owned();
        let session = self.session(request).expect("the Session was checked");
        session.replaced = Some((used, now_ms + 60_000));
        session.token = token.clone();
        session.ends_at_ms = ends_at_ms;
        self.renewals += 1;
        let expires_at = super::create::rfc3339(ends_at_ms).unwrap();
        completed(
            200,
            &json!({ "token": token, "sessionId": "session", "expiresAt": expires_at }),
        )
    }

    fn vault(&self, vault_id: &str) -> Option<&ServerVault> {
        self.vaults.iter().find(|vault| vault.id == vault_id)
    }

    pub(super) fn vault_mut(&mut self, vault_id: &str) -> &mut ServerVault {
        let mut vaults = self.vaults.iter_mut();
        vaults
            .find(|vault| vault.id == vault_id)
            .expect("the Vault exists")
    }

    fn item_mut(&mut self, item_id: &str) -> Option<&mut AuthorityItemRecord> {
        self.items.iter_mut().find(|item| item.id == item_id)
    }

    pub(super) fn event(
        &mut self,
        kind: &str,
        entity: &str,
        entity_id: &str,
        vault_id: Option<&str>,
    ) {
        self.issued_events += 1;
        // The place in the log, and a part that is another one after a restore.
        let id = format!("{:08}-{}", self.events.len() + 1, self.issued_events);
        self.events.push(json!({
            "id": id, "type": kind, "entityType": entity, "entityId": entity_id,
            "vaultId": vault_id, "timestamp": self.now_ms.to_string()
        }));
    }

    /// Whether the User has this Vault with them.
    fn stays(&self, vault_id: &str) -> bool {
        let staying = self.staying.as_ref();
        staying.is_none_or(|staying| staying.iter().any(|id| id == vault_id))
    }

    /// Whether the User is in this Vault and is sent anything about it.
    fn shows(&self, vault_id: &str) -> bool {
        self.vault(vault_id).is_some() && self.stays(vault_id)
    }

    /// `VISIBLE` of the Server. Some events are only for the User that they are about.
    fn shows_event(&self, event: &Value) -> bool {
        let is_personal = matches!(
            event["type"].as_str().unwrap(),
            "vault_deleted"
                | "vault_access_revoked"
                | "travel_mode_updated"
                | "operation_resolved"
                | "item_favorite_updated"
        );
        match event["vaultId"].as_str() {
            Some(vault_id) if is_personal => self.stays(vault_id),
            Some(vault_id) => self.shows(vault_id),
            None => is_personal,
        }
    }

    /// Work that a Device has accepted may still name a Vault that stays at home, and nothing else may.
    fn refusal_on_a_journey(&self, request: &Received) -> Option<Value> {
        let vault_of = |item_id: &str| {
            let item = self.items.iter().find(|item| item.id == item_id);
            item.map(|item| item.vault_id.as_str())
        };
        let steps: Vec<&str> = request.path.split('/').skip(3).collect();
        let vault_id = match &steps[..] {
            _ if request.header("idempotency-key").is_some() => None,
            ["vaults", vault_id, ..] => Some(*vault_id),
            ["items", item_id, ..] => vault_of(item_id),
            ["attachments", id, ..] => {
                let mut files = self.items.iter().flat_map(|item| &item.attachments);
                files
                    .find(|file| file.id == *id)
                    .map(|file| file.vault_id.as_str())
            }
            ["operations", id] => self.decisions.get(*id).and_then(|decision| {
                let result = &decision.outcome["result"];
                let vault_id = result["vaultId"].as_str();
                vault_id.or_else(|| vault_of(result["itemId"].as_str()?))
            }),
            _ => None,
        };
        vault_id.filter(|id| !self.stays(id))?;
        Some(match steps[0] {
            "vaults" => problem(403, "FORBIDDEN"),
            _ => problem(404, "NOT_FOUND"),
        })
    }

    fn cursor(&self) -> Value {
        let last = self.events.last();
        self.place(last.map_or("", |event| event["id"].as_str().unwrap()))
    }

    fn place(&self, event_id: &str) -> Value {
        json!({ "id": format!("place_{event_id}") })
    }

    fn refusal(&self, vault_id: &str, key_version: &Value) -> Option<&'static str> {
        match self.vault(vault_id) {
            None => Some("vault_access_denied"),
            Some(_) if self.always_superseded => Some("vault_key_superseded"),
            Some(vault) if json!(vault.key_version) != *key_version => Some("vault_key_superseded"),
            Some(_) => None,
        }
    }

    fn new_item(&mut self, vault_id: &str, item_id: &str, body: &Value) -> Value {
        let category = serde_json::from_value::<crate::server_contract::ItemCategory>(
            body.get("category").cloned().unwrap_or(json!("login")),
        );
        let mut item = AuthorityItemRecord {
            id: item_id.into(),
            vault_id: vault_id.into(),
            category: AuthorityItemCategory::from(category.unwrap()),
            favorite: body["favorite"] == true,
            encrypted_data: String::new(),
            encryption_iv: String::new(),
            encryption_algorithm: text(body, "encryptionAlgorithm"),
            version: 1,
            encryption_version: 1,
            encrypted_by_user_id: USER.into(),
            last_modified_by: USER.into(),
            created_at: CREATED_AT.into(),
            updated_at: super::create::rfc3339(self.now_ms).unwrap(),
            in_vault_since: super::create::rfc3339(self.now_ms).unwrap(),
            deleted_at: None,
            attachments: Vec::new(),
        };
        take_sealed(&mut item, body);
        let answer = applied(&item);
        self.items.push(item);
        answer
    }

    fn create_item(&mut self, vault_id: &str, item_id: &str, body: &Value) -> Value {
        let answer = self.new_item(vault_id, item_id, body);
        self.event("item_created", "item", item_id, Some(vault_id));
        answer
    }

    /// Answers the kind of the Operation and what became of it.
    fn decide(&mut self, request: &Received) -> (&'static str, Value) {
        let body = request.json();
        let steps: Vec<&str> = request.path.split('/').skip(3).collect();
        match (request.method.as_str(), &steps[..]) {
            ("PUT", ["vaults", vault_id]) => ("create_vault", self.create_vault(vault_id, &body)),
            ("PUT", ["vaults", vault_id, "items", item_id]) => {
                let result = match self.refusal(vault_id, &body["vaultKeyVersion"]) {
                    Some(code) => rejected(code),
                    None if self.item_mut(item_id).is_some() => rejected("item_id_conflict"),
                    None => self.create_item(vault_id, item_id, &body),
                };
                ("create_item", result)
            }
            ("POST", ["vaults", vault_id, "item-imports"]) => {
                ("import_items", self.import(vault_id, &body))
            }
            ("POST", ["vaults", vault_id, "metadata-updates"]) => (
                "update_vault",
                self.change_vault(vault_id, |state, index| {
                    let vault = &mut state.vaults[index];
                    if let Some(name) = body["name"].as_str() {
                        vault.name = name.into();
                    }
                    for (field, stored) in [
                        ("shortForm", &mut vault.short_form),
                        ("color", &mut vault.color),
                    ] {
                        if let Some(value) = body.get(field) {
                            *stored = value.clone();
                        }
                    }
                    "vault_updated"
                }),
            ),
            ("POST", ["vaults", vault_id, "deletions"]) => {
                ("delete_vault", self.delete_vault(vault_id, &body))
            }
            ("PATCH", ["items", item_id, "favorite"]) => {
                ("set_item_favorite", self.star(item_id, &body))
            }
            ("POST", ["items", item_id, "share-links"]) => ("create_share", self.share(item_id)),
            (method, ["items", item_id, action @ ..]) => {
                let if_match = request
                    .header("if-match")
                    .expect("an Item write is guarded");
                let version = if_match.trim_matches('"').parse().unwrap();
                self.change_item(method, item_id, action, version, &body)
            }
            _ => panic!("unexpected write {} {}", request.method, request.path),
        }
    }

    fn create_vault(&mut self, vault_id: &str, body: &Value) -> Value {
        if self.refuses_new_vaults || self.vault(vault_id).is_some() {
            return rejected("vault_id_conflict");
        }
        let wrapped_key = text(body, "encryptedVaultKey");
        let key = crate::account_keys::open_owner_vault_key(
            &wrapped_key,
            vault_id,
            USER,
            &self.credentials.master_unlock_key,
        )
        .expect("a new Vault has a key that its owner opens")
        .0;
        self.vaults.push(ServerVault {
            id: vault_id.into(),
            name: text(body, "name"),
            icon: body["icon"].as_str().map(str::to_owned),
            short_form: body["shortForm"].clone(),
            color: body["color"].clone(),
            shared: body["vaultType"] == "team",
            role: "owner",
            holds: Holds::AsOwner,
            key: key.as_slice().try_into().unwrap(),
            key_version: 1,
            wrapped_key,
            others: Vec::new(),
            former: Vec::new(),
        });
        if let Some(staying) = &mut self.staying {
            staying.push(vault_id.into());
            self.event("travel_mode_updated", "user", USER, None);
        }
        self.event("vault_created", "vault", vault_id, Some(vault_id));
        json!({ "status": "applied", "vaultId": vault_id })
    }

    fn change_vault(
        &mut self,
        vault_id: &str,
        change: impl FnOnce(&mut Self, usize) -> &'static str,
    ) -> Value {
        match self.vaults.iter().position(|vault| vault.id == vault_id) {
            None => rejected("vault_access_denied"),
            Some(index) => {
                let event = change(self, index);
                self.event(event, "vault", vault_id, Some(vault_id));
                json!({ "status": "applied", "vaultId": vault_id })
            }
        }
    }

    fn delete_vault(&mut self, vault_id: &str, body: &Value) -> Value {
        let inside = self.items.iter().filter(|item| item.vault_id == vault_id);
        let (trashed, items): (Vec<_>, Vec<_>) = inside.partition(|item| item.deleted_at.is_some());
        let has_more = |now: usize, confirmed: &str| now as u64 > body[confirmed].as_u64().unwrap();
        if has_more(items.len(), "items") || has_more(trashed.len(), "trashed") {
            return rejected("vault_has_changed");
        }
        self.change_vault(vault_id, |state, index| {
            let vault = state.vaults.remove(index);
            state.items.retain(|item| item.vault_id != vault.id);
            "vault_deleted"
        })
    }

    fn import(&mut self, vault_id: &str, body: &Value) -> Value {
        let items = body["items"].as_array().unwrap();
        assert!(items.len() <= MAX_IMPORT);
        if let Some(code) = self.refusal(vault_id, &body["vaultKeyVersion"]) {
            return rejected(code);
        }
        if items
            .iter()
            .any(|item| self.item_mut(&text(item, "itemId")).is_some())
        {
            return rejected("item_id_conflict");
        }
        for item in items {
            self.new_item(vault_id, &text(item, "itemId"), item);
        }
        // No event names the Items.
        if !items.is_empty() {
            self.event("items_imported", "vault", vault_id, Some(vault_id));
        }
        json!({ "status": "applied", "vaultId": vault_id, "importedCount": items.len() })
    }

    /// Nothing about the Item changes for anybody else, so there is no version to compare or to raise.
    fn star(&mut self, item_id: &str, body: &Value) -> Value {
        let Some(item) = self.items.iter().find(|item| item.id == item_id).cloned() else {
            return rejected("item_not_found");
        };
        if self.vault(&item.vault_id).is_none() {
            return rejected("vault_access_denied");
        }
        self.item_mut(item_id).unwrap().favorite = body["favorite"] == true;
        let vault_id = Some(item.vault_id.as_str());
        self.event("item_favorite_updated", "item", item_id, vault_id);
        applied(&item)
    }

    fn change_item(
        &mut self,
        method: &str,
        item_id: &str,
        action: &[&str],
        expected_version: i32,
        body: &Value,
    ) -> (&'static str, Value) {
        let (kind, event) = match (method, action) {
            ("PATCH", []) => ("update_item", "item_updated"),
            ("DELETE", []) => ("trash_item", "item_deleted"),
            ("POST", ["restore"]) => ("restore_item", "item_restored"),
            ("POST", ["moves"]) => ("move_item", "item_moved"),
            ("DELETE", ["permanent"]) => ("permanently_delete_item", "item_permanently_deleted"),
            _ => panic!("unexpected Item write {method} {action:?}"),
        };
        let Some(item) = self.items.iter().find(|item| item.id == item_id).cloned() else {
            return (kind, rejected("item_not_found"));
        };
        let sealed_for = match kind {
            "update_item" => Some((text(body, "vaultId"), &body["vaultKeyVersion"])),
            "move_item" => Some((text(body, "targetVaultId"), &body["targetVaultKeyVersion"])),
            _ => None,
        };
        let refusal = match sealed_for {
            Some((vault_id, version)) => self.refusal(&vault_id, version),
            None if self.vault(&item.vault_id).is_none() => Some("vault_access_denied"),
            None => None,
        };
        if let Some(code) = refusal {
            return (kind, rejected(code));
        }
        if item.version != expected_version {
            return (kind, rejected("item_version_conflict"));
        }
        let vault_id = item.vault_id.clone();
        if kind == "permanently_delete_item" {
            self.items.retain(|item| item.id != item_id);
            self.event(event, "item", item_id, Some(&vault_id));
            let version = item.version + 1;
            return (
                kind,
                json!({ "status": "applied", "itemId": item_id, "version": version }),
            );
        }
        let now = super::create::rfc3339(self.now_ms).unwrap();
        let keeps_old_content = self.keeps_old_content;
        let item = self.item_mut(item_id).unwrap();
        item.version += 1;
        item.updated_at = now.clone();
        match kind {
            "trash_item" => item.deleted_at = Some(CREATED_AT.into()),
            "restore_item" => item.deleted_at = None,
            "move_item" => {
                item.in_vault_since = now;
                take_sealed(item, body);
                move_files(item, body);
            }
            _ if keeps_old_content => {}
            _ => take_sealed(item, body),
        }
        let answer = applied(item);
        let now_in = item.vault_id.clone();
        self.event(event, "item", item_id, Some(&vault_id));
        // Whoever is in only one of the two Vaults hears of it as well.
        if kind == "move_item" {
            self.event(event, "item", item_id, Some(&now_in));
        }
        (kind, answer)
    }

    /// Answers the same Operation the same way for ever, and refuses its ID for other bytes.
    fn operation(&mut self, operation_id: &str, request: &Received) -> Value {
        let bytes = (
            format!("{} {}", request.method, request.path),
            request.body.clone(),
        );
        if let Some(decision) = self.decisions.get(operation_id) {
            if decision.request != bytes {
                return problem(422, "OPERATION_ID_REUSED");
            }
            return completed(200, &decision.outcome);
        }
        let (kind, result) = self.decide(request);
        if result["status"] == "applied" {
            self.effects.push(operation_id.into());
        }
        let outcome = json!({ "operationId": operation_id, "kind": kind, "result": result });
        self.decisions.insert(
            operation_id.into(),
            Decision {
                request: bytes,
                outcome: outcome.clone(),
            },
        );
        self.event("operation_resolved", "operation", operation_id, None);
        completed(200, &outcome)
    }

    fn share(&mut self, item_id: &str) -> Value {
        let Some(item) = self.items.iter().find(|item| item.id == item_id) else {
            return rejected("item_not_found");
        };
        let vault_id = item.vault_id.clone();
        self.event("item_updated", "item", item_id, Some(&vault_id));
        json!({
            "status": "applied", "shareLinkId": "link",
            "baseShareUrl": "https://share.example.test/", "expiresAt": "2099-01-01T00:00:00Z"
        })
    }

    /// The online requests about files.
    fn file_request(&mut self, request: &Received) -> Option<Value> {
        let body = request.json();
        let steps: Vec<&str> = request.path.split('/').skip(3).collect();
        let step = match (request.method.as_str(), &steps[..]) {
            ("GET", ["items", item_id, "attachments"]) => {
                let item = self.items.iter().find(|item| item.id == *item_id)?;
                let page =
                    json!({ "items": item.attachments, "hasMore": false, "nextCursor": null });
                return Some(completed(200, &page));
            }
            ("POST", ["attachments", id, "download-urls"]) => {
                let mut files = self.items.iter().flat_map(|item| &item.attachments);
                let Some(file) = files.find(|file| file.id == *id) else {
                    return Some(problem(404, "NOT_FOUND"));
                };
                return Some(completed(
                    200,
                    &json!({
                        "attachmentId": id, "itemId": file.item_id, "vaultId": file.vault_id,
                        "blobVaultId": file.blob_vault_id, "storageKey": file.storage_key,
                        "envelopeVersion": file.envelope_version, "uploadedBy": file.uploaded_by,
                        "downloadUrl": format!("{}/{id}?signature={}", self.storage, self.received.len()),
                        "encryptedName": file.encrypted_name, "encryptionIv": file.encryption_iv,
                        "encryptedContentType": file.encrypted_content_type,
                        "encryptedContentTypeIv": file.encrypted_content_type_iv,
                        "encryptionAlgorithm": file.encryption_algorithm,
                        "fileSize": file.file_size
                    }),
                ));
            }
            ("DELETE", ["attachments", id]) => {
                let has_it = |item: &&mut AuthorityItemRecord| {
                    item.attachments.iter().any(|file| file.id == *id)
                };
                let Some(item) = self.items.iter_mut().find(has_it) else {
                    return Some(problem(404, "NOT_FOUND"));
                };
                item.attachments.retain(|file| file.id != *id);
                let (item_id, vault_id) = (item.id.clone(), item.vault_id.clone());
                self.event("item_updated", "item", &item_id, Some(&vault_id));
                return Some(completed(200, &json!({ "success": true })));
            }
            ("POST", ["items", _, "attachment-uploads"]) => "grant",
            ("POST", ["items", _, "attachments"]) => "register",
            ("PATCH", ["attachments", _]) => "rename",
            _ => return None,
        };
        let refusal = self.refusal(&text(&body, "vaultId"), &body["vaultKeyVersion"]);
        if self.refuses_files || refusal.is_some() {
            return Some(problem(409, "VAULT_KEY_SUPERSEDED"));
        }
        if let Some(limit) = self.reached_file_limit.filter(|_| step == "grant") {
            return Some(completed(
                409,
                &json!({
                    "type": "about:blank", "title": "", "status": 409, "detail": "", "instance": "/",
                    "requestId": "request-1", "code": "FILE_LIMIT_REACHED", "retryable": false,
                    "limitMegabytes": limit
                }),
            ));
        }
        let answer = match step {
            "grant" => {
                let id = format!("uploaded-{}", self.received.len());
                json!({
                    "attachmentId": id, "key": format!("attachments/{id}"),
                    "uploadUrl": format!("{}/{id}", self.storage)
                })
            }
            "register" => {
                let item = self.item_mut(steps[1]).unwrap();
                item.attachments.push(AuthorityAttachmentRecord {
                    id: text(&body, "attachmentId"),
                    storage_key: text(&body, "storageKey"),
                    encrypted_name: text(&body, "encryptedName"),
                    encryption_iv: text(&body, "encryptionIv"),
                    encrypted_attachment_key: text(&body, "encryptedAttachmentKey"),
                    attachment_key_iv: text(&body, "attachmentKeyIv"),
                    encrypted_content_type: text(&body, "encryptedContentType"),
                    encrypted_content_type_iv: text(&body, "encryptedContentTypeIv"),
                    file_size: i32::try_from(body["fileSize"].as_i64().unwrap()).unwrap(),
                    ..sealed_file(steps[1], &item.vault_id, &TEST_VAULT_KEY)
                });
                let vault_id = item.vault_id.clone();
                self.event("item_updated", "item", steps[1], Some(&vault_id));
                json!({ "attachmentId": body["attachmentId"] })
            }
            _ => {
                let now = super::create::rfc3339(self.now_ms).unwrap();
                let named = self.items.iter_mut().find_map(|item| {
                    let mut files = item.attachments.iter_mut();
                    let file = files.find(|file| file.id == steps[1])?;
                    file.encrypted_name = text(&body, "encryptedName");
                    file.encryption_iv = text(&body, "encryptionIv");
                    // A Move that was prepared before does not fit any more.
                    item.version += 1;
                    item.updated_at = now.clone();
                    Some((item.id.clone(), item.vault_id.clone()))
                });
                let (item_id, vault_id) = named.unwrap();
                self.event("item_updated", "item", &item_id, Some(&vault_id));
                json!({ "success": true })
            }
        };
        Some(completed(200, &answer))
    }

    fn page(&mut self, request: &Received) -> Value {
        let query: HashMap<_, _> = url::form_urlencoded::parse(request.query.as_bytes())
            .into_owned()
            .collect();
        let rows: Vec<Value> = if query["phase"] == "vaults" {
            let vaults = self.vaults.iter().filter(|vault| self.stays(&vault.id));
            vaults.map(|vault| vault.json(&self.name)).collect()
        } else {
            if !query.contains_key("cursor") {
                self.refreshes += 1;
            }
            let readable = self.items.iter().filter(|item| self.shows(&item.vault_id));
            readable.map(as_sent).collect()
        };
        let start: usize = query.get("cursor").map_or(0, |cursor| {
            cursor.strip_prefix("row-").unwrap().parse().unwrap()
        });
        let end = rows.len().min(start + self.page_size);
        let watermark = match query.get("syncCursor") {
            Some(id) => json!({ "id": id }),
            None => self.cursor(),
        };
        let mut page = json!({
            "phase": query["phase"],
            "hasMore": end < rows.len(),
            "nextCursor": (end < rows.len()).then(|| format!("row-{end}")),
            "syncCursor": watermark,
        });
        page[query["phase"].as_str()] = json!(rows[start.min(end)..end]);
        completed(200, &page)
    }

    fn changes(&self, request: &Received) -> Value {
        let query: HashMap<_, _> = url::form_urlencoded::parse(request.query.as_bytes())
            .into_owned()
            .collect();
        let since = query.get("sinceId").map_or("", String::as_str);
        if self.forgotten_cursors.iter().any(|cursor| cursor == since) {
            return completed(
                200,
                &json!({ "events": [], "cursor": self.cursor(), "hasMore": false,
                "requiresFullRefresh": true, "wasRestored": false }),
            );
        }
        if self.never_ends {
            let number = self.received.len();
            let id = format!("{since}-{number}");
            let event = json!({ "type": "operation_resolved", "entityType": "operation",
                "entityId": "of-another-device", "timestamp": "0" });
            return completed(
                200,
                &json!({ "events": [event], "cursor": { "id": id },
                "hasMore": true, "requiresFullRefresh": false, "wasRestored": false }),
            );
        }
        let since = since.strip_prefix("place_").unwrap_or_default();
        let is_here = since.is_empty() || self.events.iter().any(|event| event["id"] == since);
        if !is_here {
            return completed(
                200,
                &json!({ "events": [], "cursor": self.place(""), "hasMore": false,
                "requiresFullRefresh": true, "wasRestored": true }),
            );
        }
        let mut newer = self
            .events
            .iter()
            .filter(|event| event["id"].as_str().unwrap() > since)
            .filter(|event| self.shows_event(event));
        let events: Vec<_> = newer.by_ref().take(100).collect();
        let last = events
            .last()
            .map_or(since, |event| event["id"].as_str().unwrap());
        // The place and the Vault of an event only decide who hears of it.
        let shown = events.iter().map(|event| {
            json!({ "type": event["type"], "entityType": event["entityType"],
                "entityId": event["entityId"], "timestamp": event["timestamp"] })
        });
        completed(
            200,
            &json!({
                "events": shown.collect::<Vec<_>>(),
                "cursor": self.place(last),
                "hasMore": newer.next().is_some(),
                "requiresFullRefresh": false,
                "wasRestored": false,
            }),
        )
    }

    fn item(&self, path: &str) -> Value {
        let item_id = path.trim_start_matches("/api/v1/items/");
        let with_files = item_id.ends_with("/authority");
        let item_id = item_id.trim_end_matches("/authority");
        let Some(item) = self.items.iter().find(|item| item.id == item_id) else {
            return problem(404, "NOT_FOUND");
        };
        if self.vault(&item.vault_id).is_none() {
            return match with_files {
                true => problem(404, "NOT_FOUND"),
                false => problem(403, "FORBIDDEN"),
            };
        }
        let mut value = as_sent(item);
        if !with_files {
            let fields = value.as_object_mut().unwrap();
            fields.remove("attachments");
            fields.remove("inVaultSince");
        }
        completed(200, &value)
    }

    fn travel_mode(&mut self, request: &Received) -> Value {
        if self.travel_policy_unreadable {
            return problem(503, "UNAVAILABLE");
        }
        if request.path.ends_with("/disable") {
            let body = request.json();
            let attempt_id = body["attemptId"].as_str().unwrap().to_owned();
            if self.prove(&attempt_id, &body).is_none() {
                return problem(401, "UNAUTHORIZED");
            }
            self.staying = None;
            self.event("travel_mode_updated", "user", USER, None);
        } else if request.method != "GET" {
            if self.staying.is_some() {
                return problem(409, "CONFLICT");
            }
            let staying = serde_json::from_value(request.json()["stayingVaultIds"].clone());
            self.staying = Some(staying.expect("Travel mode names the Vaults that stay"));
            self.event("travel_mode_updated", "user", USER, None);
            if self.lose_replies > 0 {
                self.lose_replies -= 1;
                return network_failure();
            }
        }
        completed(
            200,
            &json!({ "enabled": self.staying.is_some(), "stayingVaultIds": self.staying.clone().unwrap_or_default() }),
        )
    }

    pub(super) fn answer(&mut self, request: &Received) -> Value {
        if self.offline {
            return network_failure();
        }
        if request.path == "/api/meta" {
            if request.header("authorization").is_none() && request.header("bittery-door").is_none()
            {
                self.bare_probes += 1;
            }
            if self.desktop {
                return completed(
                    200,
                    &super::find_server_tests::metadata_with(&["desktop-server"]),
                );
            }
            return completed(200, &super::find_server_tests::metadata());
        }
        if !self.has_cookie && request.header("bittery-door") != Some(&self.door) {
            return problem(403, "SERVER_CLOSED");
        }
        if request.path == "/api/v1/auth/registration-status" {
            return completed(200, &json!({ "allowPublicSignup": false }));
        }
        if request.path == "/api/v1/door" {
            // Its own name is not the one that this Device uses.
            let address = format!("https://official.example.test/open#{}", self.door);
            return completed(200, &json!({ "address": address, "shareLinksOpen": true }));
        }
        if let Some((path, answer)) = &self.strange {
            if format!("{} {}", request.method, request.path).contains(path) {
                return answer.clone();
            }
        }
        if let Some(answer) = self.login(request) {
            return answer;
        }
        if self.session(request).is_none() {
            self.refused_sessions += 1;
            let token = request.header("authorization").unwrap_or_default();
            let code = self.ended.get(token.trim_start_matches("Bearer "));
            return problem(401, code.copied().unwrap_or("UNAUTHORIZED"));
        }
        if let Some(refusal) = self.refusal_on_a_journey(request) {
            return refusal;
        }
        if request.path == "/api/v1/sessions/current" && request.method == "DELETE" {
            let token = self.session(request).unwrap().token.clone();
            self.sessions.retain(|session| session.token != token);
            self.signed_out.push(token);
            return completed(200, &json!({ "success": true }));
        }
        if let (Some(token), "DELETE") = (
            request.path.strip_prefix("/api/v1/sessions/session-of-"),
            request.method.as_str(),
        ) {
            self.sessions.retain(|session| session.token != token);
            return completed(200, &json!({ "success": true }));
        }
        if request.path == "/api/v1/sessions/current/refresh" {
            let answer = self.renew(request);
            if self.lose_replies > 0 {
                self.lose_replies -= 1;
                return network_failure();
            }
            return answer;
        }
        if let Some(operation_id) = request.header("idempotency-key").map(str::to_owned) {
            if self.writes_fail {
                return network_failure();
            }
            let answer = self.operation(&operation_id, request);
            if self.lose_replies > 0 {
                self.lose_replies -= 1;
                return network_failure();
            }
            return answer;
        }
        let answer = self.file_request(request);
        if let Some(answer) = answer.or_else(|| self.team_request(request)) {
            if request.method != "GET" && self.lose_file_replies > 0 {
                self.lose_file_replies -= 1;
                return network_failure();
            }
            return answer;
        }
        let path = request.path.as_str();
        if path == "/api/v1/users/me" {
            if request.method == "PATCH" {
                self.name = text(&request.json(), "name");
                // Everybody who shares a Vault with this User reads it there.
                for vault_id in self
                    .vaults
                    .iter()
                    .map(|it| it.id.clone())
                    .collect::<Vec<_>>()
                {
                    self.event("vault_updated", "vault", &vault_id, Some(&vault_id));
                }
                return completed(200, &json!({ "success": true }));
            }
            completed(200, &self.me())
        } else if path == "/api/v1/users/me/kit-check" {
            self.kit_checked_at = Some(CREATED_AT);
            completed(200, &json!({ "success": true }))
        } else if path == "/api/v1/users/me/recovery-key" {
            completed(200, &json!({ "success": true }))
        } else if path == "/api/v1/users/me/password-changes" {
            self.take_credentials(&request.json());
            completed(200, &json!({ "success": true }))
        } else if let Some(operation_id) = path.strip_prefix("/api/v1/operations/") {
            match self.decisions.get(operation_id) {
                Some(decision) => completed(200, &decision.outcome),
                None => problem(404, "NOT_FOUND"),
            }
        } else if path.starts_with("/api/v1/travel-mode") {
            self.travel_mode(request)
        } else if self.sync_fails && path.starts_with("/api/v1/sync/") {
            problem(503, "UNAVAILABLE")
        } else if path == "/api/v1/sync/changes" {
            self.changes(request)
        } else if path == "/api/v1/sync/bootstrap" {
            self.page(request)
        } else if path.starts_with("/api/v1/items/") {
            self.item(path)
        } else {
            problem(503, "UNAVAILABLE")
        }
    }
}

fn move_files(item: &mut AuthorityItemRecord, body: &Value) {
    let target = text(body, "targetVaultId");
    for file in &mut item.attachments {
        let mut named = body["attachments"].as_array().unwrap().iter();
        let moved = named
            .find(|moved| moved["attachmentId"] == file.id.as_str())
            .expect("a Move names every file");
        file.vault_id = target.clone();
        file.envelope_version += 1;
        file.encrypted_attachment_key = text(moved, "encryptedAttachmentKey");
        file.attachment_key_iv = text(moved, "attachmentKeyIv");
        file.encrypted_name = text(moved, "encryptedName");
        file.encryption_iv = text(moved, "encryptionIv");
        file.encrypted_content_type = text(moved, "encryptedContentType");
        file.encrypted_content_type_iv = text(moved, "encryptedContentTypeIv");
    }
    item.vault_id = target;
}

pub(super) fn seal_item(item: &mut AuthorityItemRecord, content: &ItemDraft, key: &[u8; 32]) {
    let content = super::create::item_plaintext(content).unwrap();
    let context = item_scope(item);
    let sealed = encrypt_with_aad(&content, key, &context).unwrap();
    item.encrypted_data = sealed.ciphertext;
    item.encryption_iv = sealed.iv;
    item.encryption_algorithm = sealed.algorithm;
}

/// What is stored for the file of `add_file`.
pub(super) fn stored_file(vault_id: &str) -> Vec<u8> {
    let scope = AttachmentBlobScope::new(vault_id.into(), "file".into(), USER.into());
    let mut encryptor = AttachmentBlobEncryptor::new(&[13; 32], &scope).unwrap();
    let mut sealed = encryptor.push(b"text");
    sealed.extend(encryptor.finish());
    sealed
}

pub(super) fn json_network_failure() -> Value {
    network_failure()
}

/// `notes.txt`, whose key is wrapped with the key of its Vault.
fn sealed_file(item_id: &str, vault_id: &str, vault_key: &[u8; 32]) -> AuthorityAttachmentRecord {
    use base64::Engine as _;
    let key = [13; 32];
    let seal = |plaintext: &str, key: &[u8], entity_type: &str| {
        encrypt_with_aad(
            plaintext,
            key,
            &seal_scope(vault_id, "file", entity_type, 1),
        )
        .unwrap()
    };
    let encoded = base64::engine::general_purpose::STANDARD.encode(key);
    let wrapped = seal(&encoded, vault_key, "attachment_key");
    let name = seal("notes.txt", &key, "attachment_name");
    let content_type = seal("text/plain", &key, "attachment_content_type");
    AuthorityAttachmentRecord {
        id: "file".into(),
        item_id: item_id.into(),
        vault_id: vault_id.into(),
        blob_vault_id: vault_id.into(),
        storage_key: "attachments/file".into(),
        encrypted_name: name.ciphertext,
        encryption_iv: name.iv,
        encryption_algorithm: name.algorithm,
        encrypted_attachment_key: wrapped.ciphertext,
        attachment_key_iv: wrapped.iv,
        attachment_key_algorithm: wrapped.algorithm,
        encrypted_content_type: content_type.ciphertext,
        encrypted_content_type_iv: content_type.iv,
        envelope_version: 1,
        file_size: 4,
        uploaded_by: USER.into(),
        created_at: CREATED_AT.into(),
    }
}

impl TestServer {
    pub(super) fn new() -> Arc<Self> {
        Arc::new(Self {
            steps: Arc::default(),
            state: Mutex::new(ServerState {
                credentials: Credentials::first().clone(),
                name: "User One".into(),
                kit_checked_at: None,
                names_email: EMAIL.into(),
                storage: "https://objects.example.test".into(),
                login_attempts: BTreeMap::new(),
                kdf_iterations: None,
                signed_out: Vec::new(),
                sessions: Vec::new(),
                issued_tokens: 0,
                session_ms: SESSION_MS,
                leaks: Vec::new(),
                asked_about_leaks: Vec::new(),
                asset_links: HashMap::new(),
                asked_for_links: Vec::new(),
                leak_service: None,
                reached_file_limit: None,
                now_ms: super::test_runtime::START_MS,
                renewals: 0,
                strange: None,
                keeps_old_content: false,
                team: Default::default(),
                refused_sessions: 0,
                vaults: Vec::new(),
                items: Vec::new(),
                decisions: BTreeMap::new(),
                effects: Vec::new(),
                events: Vec::new(),
                received: Vec::new(),
                offline: false,
                door: DOOR.into(),
                tls_key: None,
                desktop: false,
                bare_probes: 0,
                has_cookie: false,
                writes_fail: false,
                lose_replies: 0,
                lose_file_replies: 0,
                page_size: 500,
                refreshes: 0,
                staying: None,
                ended: BTreeMap::new(),
                travel_policy_unreadable: false,
                stalled: None,
                sync_fails: false,
                on_the_way: None,
                refuses_files: false,
                refuses_new_vaults: false,
                issued_events: 0,
                forgotten_cursors: Vec::new(),
                always_superseded: false,
                never_ends: false,
            }),
            neighbour: Mutex::default(),
            changed: tokio::sync::Notify::new(),
            arrivals: tokio::sync::Semaphore::new(0),
            streams: Mutex::default(),
            calls: AtomicU64::new(0),
        })
    }

    pub(super) fn set_neighbour(&self, other: &Arc<TestServer>) {
        other.state().door = NEIGHBOUR_DOOR.into();
        *self.neighbour.lock().unwrap() = Some(other.clone());
    }

    fn neighbour(&self) -> Option<Arc<TestServer>> {
        self.neighbour.lock().unwrap().clone()
    }

    /// The next answer that is on its way arrives.
    pub(super) fn let_arrive(&self) {
        self.arrivals.add_permits(1);
    }

    pub(super) fn state(&self) -> std::sync::MutexGuard<'_, ServerState> {
        self.state.lock().unwrap()
    }

    /// Changes the Server like another device or person, and tells every open stream.
    pub(super) fn change<T>(&self, change: impl FnOnce(&mut ServerState) -> T) -> T {
        let value = change(&mut self.state());
        self.changed.notify_waiters();
        value
    }

    pub(super) fn add_vault(&self, vault_id: &str, holds: Holds) {
        self.change(|state| {
            state.vaults.push(ServerVault {
                id: vault_id.into(),
                name: format!("Vault {vault_id}"),
                icon: None,
                short_form: Value::Null,
                color: Value::Null,
                shared: holds == Holds::AsMember,
                role: match holds {
                    Holds::AsOwner => "owner",
                    Holds::AsMember => "member",
                },
                holds,
                key: TEST_VAULT_KEY,
                key_version: 1,
                wrapped_key: wrapped_vault_key(holds, vault_id, &TEST_VAULT_KEY, 1),
                others: match holds {
                    Holds::AsOwner => Vec::new(),
                    // Whoever made it and gave this person access.
                    Holds::AsMember => vec![ServerMember {
                        id: "user-vera".into(),
                        name: "Vera".into(),
                        role: "owner",
                    }],
                },
                former: Vec::new(),
            });
            state.event("vault_created", "vault", vault_id, Some(vault_id));
        });
    }

    pub(super) fn add_item(&self, vault_id: &str, item_id: &str, content: &ItemDraft) {
        self.change(|state| {
            let key = state.vault(vault_id).unwrap().key;
            let category = match content {
                ItemDraft::Login(_) => "login",
                ItemDraft::SecureNote(_) => "secure-note",
                ItemDraft::CreditCard(_) => "credit-card",
                ItemDraft::Identity(_) => "identity",
                ItemDraft::Authenticator(_) => "totp",
            };
            let body = json!({
                "category": category,
                "encryptedData": "", "encryptionIv": "", "encryptionAlgorithm": "",
            });
            state.create_item(vault_id, item_id, &body);
            seal_item(state.item_mut(item_id).unwrap(), content, &key);
        });
    }

    pub(super) fn add_file(&self, item_id: &str) {
        self.change(|state| {
            let vault_id = state.item_mut(item_id).unwrap().vault_id.clone();
            let key = state.vault(&vault_id).unwrap().key;
            let file = sealed_file(item_id, &vault_id, &key);
            state.item_mut(item_id).unwrap().attachments.push(file);
            state.event("item_updated", "item", item_id, Some(&vault_id));
        });
    }

    /// Somebody joins a Vault, or has another name now.
    pub(super) fn add_member(&self, vault_id: &str, user_id: &str, name: &str) {
        self.change(|state| {
            let vault = state.vault_mut(vault_id);
            let member = ServerMember {
                id: user_id.into(),
                name: name.into(),
                role: "member",
            };
            match vault.others.iter_mut().find(|other| other.id == user_id) {
                Some(known) => *known = member,
                None => vault.others.push(member),
            }
            state.event(
                "vault_member_added",
                "vault_member",
                user_id,
                Some(vault_id),
            );
        });
    }

    pub(super) fn remove_member(&self, vault_id: &str, user_id: &str) {
        self.change(|state| state.end_access(vault_id, user_id));
    }

    /// Somebody else edits an Item.
    pub(super) fn edit_item(&self, item_id: &str, content: &ItemDraft) {
        self.edit_item_as(NEIGHBOUR_USER, item_id, content);
    }

    pub(super) fn edit_item_as(&self, user_id: &str, item_id: &str, content: &ItemDraft) {
        self.change(|state| {
            let vault_id = state.item_mut(item_id).unwrap().vault_id.clone();
            let key = state.vault(&vault_id).unwrap().key;
            let now = super::create::rfc3339(state.now_ms).unwrap();
            let item = state.item_mut(item_id).unwrap();
            item.updated_at = now;
            item.version += 1;
            item.encryption_version = item.version;
            item.last_modified_by = user_id.into();
            item.encrypted_by_user_id = user_id.into();
            seal_item(item, content, &key);
            state.event("item_updated", "item", item_id, Some(&vault_id));
        });
    }

    /// Somebody who may do it gives the Vault a new key and seals its content again.
    pub(super) fn replace_key(&self, vault_id: &str, new: [u8; 32]) {
        self.change(|state| {
            let old = state.vault(vault_id).unwrap().key;
            for item in state
                .items
                .iter_mut()
                .filter(|item| item.vault_id == vault_id)
            {
                let content = open(item, &old).unwrap();
                let context = item_scope(item);
                let sealed = encrypt_with_aad(&content, &new, &context).unwrap();
                item.encrypted_data = sealed.ciphertext;
                item.encryption_iv = sealed.iv;
                for file in &mut item.attachments {
                    let context =
                        seal_scope(vault_id, &file.id, "attachment_key", file.envelope_version);
                    let current = EncryptedData {
                        ciphertext: file.encrypted_attachment_key.clone(),
                        iv: file.attachment_key_iv.clone(),
                        algorithm: file.attachment_key_algorithm.clone(),
                    };
                    let wrapped =
                        rewrap_attachment_key(&current, &old, &new, &context, &context).unwrap();
                    file.encrypted_attachment_key = wrapped.ciphertext;
                    file.attachment_key_iv = wrapped.iv;
                }
            }
            state.hand_out_key(vault_id, new);
        });
    }

    pub(super) fn revoke_access(&self, vault_id: &str) {
        self.change(|state| {
            state.vaults.retain(|vault| vault.id != vault_id);
            state.event("vault_access_revoked", "vault", vault_id, Some(vault_id));
        });
    }

    /// Somebody else ends every Session there is. The code says why, if the devices have to know.
    pub(super) fn end_sessions(&self, code: Option<&'static str>) {
        self.change(|state| {
            for session in state.sessions.drain(..) {
                state.ended.extend(code.map(|code| (session.token, code)));
            }
        });
    }

    /// Something happened, and the devices may look.
    pub(super) fn hint(&self) {
        self.change(|state| state.event("travel_mode_updated", "user", USER, None));
    }

    /// Changes the Travel policy on another device.
    pub(super) fn hide_vaults(&self, vault_ids: &[&str]) {
        self.change(|state| {
            let staying = state.vaults.iter().map(|vault| vault.id.clone());
            let staying = staying.filter(|id| !vault_ids.contains(&id.as_str()));
            state.staying = (!vault_ids.is_empty()).then(|| staying.collect());
            state.event("travel_mode_updated", "user", USER, None);
        });
    }

    /// The content of every Item. Each one has to open with the current key of its Vault.
    pub(super) fn contents(&self) -> BTreeMap<String, String> {
        let state = self.state();
        let content = |item: &AuthorityItemRecord| {
            let vault = state.vaults.iter().find(|vault| vault.id == item.vault_id);
            open(item, &vault?.key).map(|content| (item.id.clone(), content))
        };
        let contents: BTreeMap<_, _> = state.items.iter().filter_map(content).collect();
        let readable = state
            .items
            .iter()
            .filter(|item| state.vault(&item.vault_id).is_some())
            .count();
        assert_eq!(
            contents.len(),
            readable,
            "every stored Item opens with the current key"
        );
        contents
    }

    /// How often a Device asked for anything, including the next hint.
    pub(super) fn calls(&self) -> u64 {
        self.calls.load(Ordering::SeqCst)
    }

    /// The writes that carry an Operation ID, as `(Operation ID, body)`.
    pub(super) fn writes(&self) -> Vec<(String, Value)> {
        let state = self.state();
        let mut writes = Vec::new();
        for request in &state.received {
            if let Some(operation_id) = request.header("idempotency-key") {
                writes.push((operation_id.to_owned(), request.json()));
            }
        }
        writes
    }

    pub(super) fn last_requests(&self) -> Vec<String> {
        let state = self.state();
        let last = state.received.iter().rev().take(10);
        last.map(|request| format!("{} {}", request.method, request.path))
            .collect()
    }

    async fn until_it_answers(&self, path: &str) {
        loop {
            let mut changed = std::pin::pin!(self.changed.notified());
            changed.as_mut().enable();
            let stalled = self.state().stalled.clone();
            if !stalled.is_some_and(|part| path.contains(&part)) {
                return;
            }
            changed.await;
        }
    }

    async fn next_hint(&self, dispatch_id: &str) -> Value {
        loop {
            let mut changed = std::pin::pin!(self.changed.notified());
            changed.as_mut().enable();
            {
                let state = self.state();
                let mut streams = self.streams.lock().unwrap();
                let Some(seen) = streams.get_mut(dispatch_id).filter(|_| !state.offline) else {
                    return json!({ "type": "ended" });
                };
                if *seen < state.events.len() {
                    *seen = state.events.len();
                    return json!({ "type": "chunk", "bytes": b"event: sync\ndata: {}\n\n" });
                }
            }
            changed.await;
        }
    }
}

impl ServerState {
    /// Somebody else loses a Vault. They hear of it in an event of their own.
    pub(super) fn end_access(&mut self, vault_id: &str, user_id: &str) {
        let ended = super::create::rfc3339(self.now_ms).unwrap();
        let vault = self.vault_mut(vault_id);
        let former = vault.others.iter().find(|other| other.id == user_id);
        vault.former.extend(former.map(
            |person| json!({ "userId": person.id, "name": person.name, "accessEndedAt": ended }),
        ));
        vault.others.retain(|other| other.id != user_id);
        self.event(
            "vault_member_removed",
            "vault_member",
            user_id,
            Some(vault_id),
        );
    }

    fn known_leaks(&mut self, request: Received) -> Value {
        let beginning = request.path.rsplit('/').next().unwrap().to_owned();
        self.asked_about_leaks.push(request);
        if let Some(answer) = &self.leak_service {
            return answer.clone().unwrap_or_else(network_failure);
        }
        let known = self.leaks.iter();
        let lines = known.filter_map(|(hash, count)| {
            Some(format!("{}:{count}", hash.strip_prefix(&beginning)?))
        });
        let padding = format!("{}:0", "0".repeat(35));
        let lines: Vec<_> = lines.chain([padding]).collect();
        json!({
            "type": "completed", "status": 200,
            "headers": [{ "name": "content-type", "value": "text/plain" }],
            "body": lines.join("\r\n").as_bytes(),
        })
    }

    /// Names a key as the next one of the Vault, whether or not its content is sealed under it.
    pub(super) fn hand_out_key(&mut self, vault_id: &str, key: [u8; 32]) {
        let vault = self.vault_mut(vault_id);
        vault.key = key;
        vault.key_version += 1;
        vault.wrapped_key = wrapped_vault_key(vault.holds, vault_id, &key, vault.key_version);
        self.event("vault_key_rotated", "vault_key", vault_id, Some(vault_id));
    }

    /// Replaces what the Items of a Vault say, sealed under any key.
    pub(super) fn reseal_items(
        &mut self,
        vault_id: &str,
        key: &[u8; 32],
        content: impl Fn(&AuthorityItemRecord) -> ItemDraft,
    ) {
        for item in self
            .items
            .iter_mut()
            .filter(|item| item.vault_id == vault_id)
        {
            let content = content(item);
            seal_item(item, &content, key);
            item.attachments.clear();
        }
    }
}

fn open(item: &AuthorityItemRecord, key: &[u8; 32]) -> Option<String> {
    decrypt_with_aad(
        &EncryptedData {
            ciphertext: item.encrypted_data.clone(),
            iv: item.encryption_iv.clone(),
            algorithm: item.encryption_algorithm.clone(),
        },
        key,
        &item_scope(item),
    )
    .ok()
}

fn received(request: &Value) -> Received {
    let url = url::Url::parse(request["url"].as_str().unwrap()).unwrap();
    let headers = request["headers"].as_array().unwrap().iter();
    Received {
        method: request["method"].as_str().unwrap().into(),
        path: url.path().into(),
        query: url.query().unwrap_or_default().into(),
        body: serde_json::from_value(request["body"].clone()).unwrap_or_default(),
        headers: headers
            .map(|header| {
                let field = |name: &str| header[name].as_str().unwrap().to_owned();
                (field("name"), field("value"))
            })
            .collect(),
    }
}

#[async_trait]
impl SerializedHttpExecutor for TestServer {
    async fn verify_route(
        &self,
        origin: &str,
        pin: crate::TlsPin,
    ) -> Result<Vec<u8>, RuntimeError> {
        let state = self.state();
        if origin == SAVED_ROUTE && state.tls_key == Some(pin) {
            let metadata = if state.desktop {
                super::find_server_tests::metadata_with(&["desktop-server"])
            } else {
                super::find_server_tests::metadata()
            };
            Ok(serde_json::to_vec(&metadata).unwrap())
        } else {
            Err(RuntimeError::new(
                crate::RuntimeErrorCode::ServerKeyMismatch,
                "unverified route",
            ))
        }
    }

    async fn invoke(&self, request: zeroize::Zeroizing<String>) -> Result<String, RuntimeError> {
        if let Some(other) = self.neighbour().filter(|_| request.contains(NEIGHBOUR)) {
            return other.invoke(request).await;
        }
        self.calls.fetch_add(1, Ordering::SeqCst);
        let request: Value = serde_json::from_str(&request).unwrap();
        let url = request["url"].as_str().unwrap_or_default();
        let opening = request.get("request").unwrap_or(&request);
        if opening["url"].as_str().is_some_and(|url| {
            url.starts_with("https://vault.example.test/")
                || url.starts_with(SAVED_ROUTE)
                || url.starts_with(DHCP_FIRST)
                || url.starts_with(DHCP_NEXT)
        }) {
            if let Some(key) = self.state().tls_key {
                if opening["tlsPin"] != json!(key) {
                    return Err(RuntimeError::new(
                        crate::RuntimeErrorCode::ServerKeyMismatch,
                        "key changed",
                    ));
                }
            }
        }
        let has_door = request.to_string().to_lowercase().contains("bittery-door");
        if has_door && request["type"].is_null() {
            assert!(
                url.starts_with("https://vault.example.test/")
                    || url.starts_with(NEIGHBOUR)
                    || url.starts_with(SAVED_ROUTE)
                    || url.starts_with(DHCP_FIRST)
                    || url.starts_with(DHCP_NEXT),
                "the secret goes to {url}"
            );
        }
        for secret in [DOOR, NEIGHBOUR_DOOR] {
            assert!(!url.contains(secret), "the secret is in {url}");
        }
        if let Some(website) = url.strip_suffix("/.well-known/assetlinks.json") {
            let mut state = self.state();
            state.asked_for_links.push(request.clone());
            let answer = state.asset_links.get(website).map(|(status, body)| {
                json!({ "type": "completed", "status": status, "headers": [], "body": body.as_bytes() })
            });
            return Ok(answer.unwrap_or_else(network_failure).to_string());
        }
        if url.starts_with("https://api.pwnedpasswords.com/") {
            return Ok(self.state().known_leaks(received(&request)).to_string());
        }
        match request["type"].as_str() {
            Some("openStream") => {
                let opening = received(&request["request"]);
                self.until_it_answers(&opening.path).await;
                let mut state = self.state();
                if state.offline {
                    return Ok(network_failure().to_string());
                }
                let knows_door = opening.header("bittery-door") == Some(&state.door);
                if !knows_door || state.session(&opening).is_none() {
                    return Ok(json!({
                        "type": "opened", "status": 401,
                        "headers": [{ "name": "content-type", "value": "application/problem+json" }]
                    })
                    .to_string());
                }
                let dispatch_id = request["request"]["dispatchId"].as_str().unwrap();
                let seen = state.events.len();
                let mut streams = self.streams.lock().unwrap();
                streams.insert(dispatch_id.into(), seen);
                return Ok(json!({
                    "type": "opened", "status": 200,
                    "headers": [{ "name": "content-type", "value": "text/event-stream" }]
                })
                .to_string());
            }
            Some("readStream") => {
                let dispatch_id = request["dispatchId"].as_str().unwrap();
                if !self.streams.lock().unwrap().contains_key(dispatch_id) {
                    if let Some(other) = self.neighbour() {
                        return Ok(other.next_hint(dispatch_id).await.to_string());
                    }
                }
                return Ok(self.next_hint(dispatch_id).await.to_string());
            }
            _ => {}
        }
        let request = received(&request);
        self.state().received.push(request.clone());
        self.steps.pass(Step::Network).await;
        self.until_it_answers(&request.path).await;
        let (answer, is_on_the_way) = {
            let mut state = self.state();
            let path = state.on_the_way.as_ref();
            let is_on_the_way = path.is_some_and(|part| request.path.contains(part));
            (state.answer(&request), is_on_the_way)
        };
        self.changed.notify_waiters();
        if is_on_the_way {
            self.arrivals.acquire().await.unwrap().forget();
        }
        Ok(answer.to_string())
    }

    fn cancel(&self, dispatch_id: &str) {
        if let Some(other) = self.neighbour() {
            other.cancel(dispatch_id);
        }
        self.streams.lock().unwrap().remove(dispatch_id);
        self.changed.notify_waiters();
    }
}

/// An Item in the spelling of the Server.
fn as_sent(item: &AuthorityItemRecord) -> Value {
    let mut sent = serde_json::to_value(item).unwrap();
    let category = match item.category {
        AuthorityItemCategory::SecureNote => "secure-note",
        AuthorityItemCategory::CreditCard => "credit-card",
        _ => return sent,
    };
    sent["category"] = json!(category);
    sent
}
