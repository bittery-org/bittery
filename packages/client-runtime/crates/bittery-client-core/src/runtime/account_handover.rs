//! The first start of the browser extension: the desktop app hands its open Accounts over, so that nobody
//! has to type an address, a password and a Secret Key (ADR 0004).
//!
//! Core there seals for Core here. Nothing proves who asks, so the app asks the person every time, and
//! they prove themselves. The master unlock key stays where it is: the extension asks for it afterwards
//! like for any Account that it is signed in to.
use super::foreground_server::{AttemptFuture, ForegroundServerFlow, ServerCommandAttempt};
use super::inactivity::Moment;
use super::install::Installation;
use super::local_access::sign_in_required;
use super::session::ended_meanwhile;
use super::*;
use crate::{
    auth_http::DeviceSessionMutation,
    authentication_installation::parse_session_expiry_ms,
    platform_storage::{AccountMetadataDocument, CurrentSessionDocument, QuickUnlockDocument},
    protocol::{AccountsRequest, SealedAccounts},
    server_contract::{CreateExtensionSessionRequest, RefreshSessionResponse},
    wire::secret_json,
    Incarnation, SecretString,
};
use bittery_crypto_core::{
    generate_uuid, open_account, seal_account, validate_kdf_profile, validate_secret_key,
    HandoverKey, KdfProfile,
};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

/// The person has a minute for their answer, and then the Server has to answer too.
const TIME_MS: u64 = 90_000;

const UNREACHABLE: RuntimeErrorCode = RuntimeErrorCode::ConnectionRequired;

/// Everything that a sign-in would have brought, except the master unlock key.
#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Handed {
    /// The whole address, with its secret part.
    server_url: String,
    insecure_transport_confirmed: bool,
    user_id: String,
    email: String,
    name: String,
    team_name: Option<String>,
    team_avatar_url: Option<String>,
    secret_key_hint: String,
    #[zeroize(skip)]
    kdf_profile: KdfProfile,
    encrypted_private_key: String,
    secret_key: SecretString,
    token: SecretString,
    session_id: String,
    expires_at: String,
}

/// How the person shows that they are there, although the app is open.
pub enum PersonProof {
    /// Of the first of the Accounts.
    MasterPassword(SecretString),
    Biometrics {
        prompt_message: String,
    },
}

/// What the app has sent, and what it ends again when the extension does not say that it has it.
pub struct HandedAccounts {
    pub answer: SealedAccounts,
    sessions: Vec<NewSession>,
}

struct NewSession {
    account_id: AccountId,
    session_id: String,
}

/// Waits for the answer of the app. A Lock drops it, and so does the next request.
pub(super) struct AskedAccounts {
    asker: String,
    request_id: String,
    key: HandoverKey,
    at: Moment,
    alive: SigningIn,
}

impl ServerCommandAttempt for CreateExtensionSessionRequest {
    type Output = RefreshSessionResponse;
    fn attempt<'s>(
        &'s self,
        http: &'s AuthHttpClient<'s>,
        token: &'s str,
        cancellation: RequestCancellation,
    ) -> AttemptFuture<'s, RefreshSessionResponse> {
        Box::pin(http.create_extension_session(token, self, cancellation))
    }
}

/// In the app. Only its native part calls these, because a window could open the answer.
impl Runtime {
    /// `asker` is the program that the host has verified, and never what the message says about it. The
    /// Sessions are made last, after the proof.
    pub async fn hand_over_accounts(
        &self,
        asker: &str,
        request: &AccountsRequest,
        account_ids: &[AccountId],
        proof: PersonProof,
    ) -> Result<HandedAccounts, RuntimeError> {
        // The computer may have slept, and nobody has looked at the time since.
        self.evaluate_inactivity().await?;
        let first = account_ids.first().ok_or_else(nothing_asked)?;
        let session = self.session(first)?;
        let never = RequestCancellation::new();
        let proved = async {
            match proof {
                PersonProof::MasterPassword(password) => {
                    self.require_password(&session, &password).await
                }
                PersonProof::Biometrics { prompt_message } => {
                    self.prove_with_biometrics(first, &prompt_message).await
                }
            }
        };
        session.alive.run(&never, proved).await?;
        let mut sessions = Vec::new();
        let sealed = self
            .seal_accounts(asker, request, account_ids, &mut sessions)
            .await;
        match sealed {
            Ok(answer) => Ok(HandedAccounts { answer, sessions }),
            Err(error) => {
                self.end_new_sessions(&sessions).await;
                Err(error)
            }
        }
    }

    async fn seal_accounts(
        &self,
        asker: &str,
        request: &AccountsRequest,
        account_ids: &[AccountId],
        sessions: &mut Vec<NewSession>,
    ) -> Result<SealedAccounts, RuntimeError> {
        let never = RequestCancellation::new();
        let mut accounts = Vec::new();
        let mut opened = Vec::new();
        for account_id in account_ids {
            let flow = ForegroundServerFlow::open(self, account_id, &never, UNREACHABLE).await?;
            if flow.metadata.normalized_server_url == crate::LOCAL_ORIGIN
                || flow.http.tls_pin().is_some()
            {
                return Err(nothing_asked());
            }
            let storage = &self.platform_storage;
            let quick_unlock = storage.load_quick_unlock(account_id, &flow.expected.incarnation);
            let quick_unlock = quick_unlock.await?.ok_or_else(sign_in_required)?;
            let wanted = CreateExtensionSessionRequest {
                client_id: request.client_id.clone(),
                user_agent: request.user_agent.clone(),
            };
            let made = flow.send(&wanted).await?.ok_or_else(nothing_asked)?;
            sessions.push(NewSession {
                account_id: account_id.clone(),
                session_id: made.session_id.clone(),
            });
            let metadata = &flow.metadata;
            accounts.push(Handed {
                server_url: flow.http.whole_address(),
                insecure_transport_confirmed: metadata.insecure_transport_confirmed,
                user_id: metadata.user_id.clone(),
                email: metadata.email.clone(),
                name: metadata.name.clone(),
                team_name: metadata.team_name.clone(),
                team_avatar_url: metadata.team_avatar_url.clone(),
                secret_key_hint: metadata.secret_key_hint.clone(),
                kdf_profile: metadata.pinned_kdf_profile.clone(),
                encrypted_private_key: flow.session.keys.encrypted_private_key.clone(),
                secret_key: quick_unlock.secret_key.clone(),
                token: made.token.into(),
                session_id: made.session_id,
                expires_at: made.expires_at,
            });
            opened.push(flow.session.alive.clone());
        }
        let accounts = secret_json(&accounts).map(Zeroizing::new);
        let accounts = accounts.map_err(|_| opens_nothing())?;
        let sealed = seal_account(&accounts, &request.public_key, asker, &request.request_id);
        let (public_key, sealed) = sealed.map_err(|_| opens_nothing())?;
        // Whoever has locked one of them meanwhile hands nothing over.
        if opened.iter().any(Alive::is_over) {
            return Err(ended_meanwhile());
        }
        Ok(SealedAccounts {
            request_id: request.request_id.clone(),
            public_key,
            sealed: serde_json::to_string(&sealed).map_err(|_| opens_nothing())?,
        })
    }

    /// The extension did not say that it has them.
    pub async fn take_back_accounts(&self, handed: HandedAccounts) {
        self.end_new_sessions(&handed.sessions).await;
    }

    /// Also for an Account that was locked meanwhile. What cannot be ended here stays unused for seven days
    /// and stands among the devices.
    async fn end_new_sessions(&self, sessions: &[NewSession]) {
        for NewSession {
            account_id,
            session_id,
        } in sessions
        {
            let ended = async {
                let incarnation = self.require_snapshot(account_id)?.incarnation.clone();
                let storage = &self.platform_storage;
                let metadata = storage.load_account_metadata(account_id, &incarnation);
                let metadata = metadata.await?.ok_or_else(sign_in_required)?;
                let own = self.stored_session(account_id, &incarnation).await?;
                let own = own.ok_or_else(sign_in_required)?;
                let is_confirmed = metadata.insecure_transport_confirmed;
                let http = self.sessionless_http(&metadata.whole_address(), is_confirmed)?;
                let revoke = DeviceSessionMutation::Revoke { session_id };
                let never = RequestCancellation::new();
                http.device_session_mutation(&own.token, revoke, never)
                    .await
            };
            let _ = ended.await;
        }
    }
}

/// In the extension.
impl Runtime {
    /// After a click of the person. `asker` is what the desktop app sees of this program, and `user_agent`
    /// names the browser among the devices.
    pub(super) fn request_accounts(
        &self,
        asker: String,
        user_agent: String,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let alive = self.until_any_lock()?;
        let config = self.auth_client_config.as_ref();
        let config = config.ok_or_else(nothing_asked)?;
        let key = HandoverKey::generate();
        let request = AccountsRequest {
            request_id: generate_uuid(),
            public_key: key.public_key(),
            client_id: config.client_id.clone(),
            user_agent,
        };
        let at = self.moment()?;
        self.access().asked_accounts = Some(AskedAccounts {
            asker,
            request_id: request.request_id.clone(),
            key,
            at,
            alive,
        });
        Ok(RuntimeResponse::AccountsRequested { request })
    }

    /// Installs what is not here yet, and nothing before all of it is right. Either every Account comes or
    /// none. They stay locked until the app opens them. Every request has one try.
    pub(super) async fn take_accounts(
        &self,
        answer: SealedAccounts,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_open()?;
        let asked = {
            let mut access = self.access();
            let asked = &mut access.asked_accounts;
            asked.take_if(|asked| asked.request_id == answer.request_id)
        };
        let asked = asked.ok_or_else(opens_nothing)?;
        if asked.alive.is_over() || asked.at.until(self.moment()?) >= TIME_MS {
            return Err(opens_nothing());
        }
        let AskedAccounts {
            asker,
            request_id,
            key,
            ..
        } = asked;
        let sealed = serde_json::from_str(&answer.sealed).map_err(|_| opens_nothing())?;
        let accounts = open_account(key, &answer.public_key, &sealed, &asker, &request_id);
        let accounts = accounts.map_err(|_| opens_nothing())?;
        let accounts: Vec<Handed> = serde_json::from_str(&accounts).map_err(|_| opens_nothing())?;
        let installations = accounts.into_iter().map(|account| self.prepare(account));
        let installations = installations.collect::<Result<Vec<_>, _>>()?;
        let ids = installations.iter().map(|it| &it.metadata.account_id);
        let new_ids: Vec<_> = ids.cloned().collect();
        let mut account_ids = Vec::new();
        for installation in installations {
            match self.install_locked(installation).await {
                Ok(account_id) => account_ids.extend(account_id),
                Err(error) => {
                    self.give_back(&new_ids, &account_ids).await;
                    return Err(error);
                }
            }
        }
        self.publish_all();
        Ok(RuntimeResponse::AccountsTaken { account_ids })
    }

    /// Nobody keeps the Sessions of these Accounts. One that was here before is signed out again.
    async fn give_back(&self, new_ids: &[AccountId], taken: &[AccountId]) {
        for account_id in new_ids {
            let _ = self.remove_account(account_id.clone()).await;
        }
        for account_id in taken.iter().filter(|it| !new_ids.contains(it)) {
            let _ = self.sign_out(account_id).await;
        }
    }

    /// The same checks as after a sign-in.
    fn prepare(&self, mut account: Handed) -> Result<Installation, RuntimeError> {
        let confirmed = account.insecure_transport_confirmed;
        let http = self.sessionless_http(&account.server_url, confirmed)?;
        let now_ms = self.clock.now_ms()?;
        let ends_at_ms = parse_session_expiry_ms(&account.expires_at)?;
        if !validate_secret_key(&account.secret_key)
            || validate_kdf_profile(&account.kdf_profile, None).is_err()
            || ends_at_ms <= now_ms
        {
            return Err(opens_nothing());
        }
        // One that is here already gets its own id back when it is installed.
        let account_id = AccountId::from(generate_uuid());
        let incarnation = Incarnation::from(generate_uuid());
        let take = std::mem::take::<String>;
        let mut metadata = AccountMetadataDocument::new(
            account_id.clone(),
            incarnation.clone(),
            take(&mut account.user_id),
            take(&mut account.email),
            take(&mut account.name),
            http.normalized_server_url(),
            account.team_name.take(),
            account.team_avatar_url.take(),
            take(&mut account.secret_key_hint),
            now_ms,
            now_ms,
            confirmed,
            account.kdf_profile.clone(),
        )?;
        metadata.door = http.door().cloned();
        let quick_unlock = QuickUnlockDocument::new(
            account_id.clone(),
            incarnation.clone(),
            account.secret_key.to_string(),
            now_ms,
            None,
        )?;
        let mut current_session = CurrentSessionDocument::new(
            account_id,
            incarnation,
            account.token.to_string(),
            Some(take(&mut account.session_id)),
            ends_at_ms,
            Some(ends_at_ms),
            take(&mut account.encrypted_private_key),
        )?;
        current_session.renew_halfway(now_ms);
        Ok(Installation {
            // The Server says it before the Account opens for the first time.
            travel_policy: None,
            metadata,
            quick_unlock,
            biometric_unlock: None,
            current_session,
        })
    }
}

fn opens_nothing() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AccessDenied,
        "this answer brings no Account",
    )
}

fn nothing_asked() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::InvariantViolation,
        "there is no Account to hand over",
    )
}
