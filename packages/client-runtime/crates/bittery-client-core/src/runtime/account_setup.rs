//! Signup and Account recovery.
//!
//! Core creates every key, and keeps what it needs between two requests in memory only. After the
//! submission it always signs in with the new credentials and installs the Account over the path of any
//! other sign-in. That also answers the question a lost reply leaves open: whether the Server applied
//! the submission.

use super::*;
use crate::{
    account_keys::{
        open_with_recovery_key, AccountCredentials, MasterUnlockKey, NewAccountKeys,
        ResealedAccountKeys,
    },
    auth_http::SubmissionAnswer,
    authentication::try_authenticate,
    server_contract::{
        EncryptedVaultKeyRequest, KdfParamsRequest, RecoveryDataResponse, ResetPasswordRequest,
        SignupRequest,
    },
    AccountKeyKind, EmergencyKit, SecretString,
};
use bittery_crypto_core::{
    derive_recovery_key_proof, generate_recovery_key, generate_secret_key, generate_uuid,
    get_secret_key_hint, normalize_email, validate_recovery_key, KdfProfile,
};

/// Another Device can create a Vault or replace a Vault key between a read and the submission.
pub(super) const MAX_SUBMISSIONS: usize = 3;

/// What waits in memory for the next request of a signup, a recovery or a new key.
pub(super) enum AccountSetup {
    Signup {
        secret_key: Zeroizing<String>,
        recovery_key: Zeroizing<String>,
    },
    Recovery(Recovery),
    /// The person saves it before it counts.
    NewKey {
        account_id: AccountId,
        kind: AccountKeyKind,
        key: Zeroizing<String>,
    },
}

/// A recovery that the Server has begun.
#[derive(Clone)]
pub(super) struct Recovery {
    server_url: String,
    insecure_transport_confirmed: bool,
    email: String,
    /// Nothing until a Server without mail has seen the proof of the Recovery Key.
    recovery_token: Option<Zeroizing<String>>,
    keys: Option<RecoveryKeys>,
}

#[derive(Clone)]
struct RecoveryKeys {
    /// The one that the person has typed. It opens the Account until the new ones count.
    current: SecretString,
    new_secret_key: SecretString,
    new_recovery_key: SecretString,
}

/// The credentials that the Server was asked to store.
pub(super) struct SubmittedCredentials<'a> {
    pub(super) user_id: &'a str,
    pub(super) email: &'a str,
    pub(super) master_password: &'a str,
    pub(super) secret_key: &'a str,
    pub(super) kdf_profile: &'a KdfProfile,
}

impl Runtime {
    pub(super) async fn request_account_setup(
        &self,
        request: RuntimeRequest,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let alive = self.until_any_lock()?;
        match request {
            RuntimeRequest::PrepareSignup => Ok(self.prepare_signup()),
            request @ RuntimeRequest::CompleteSignup { .. } => {
                self.complete_signup(alive, request, cancellation).await
            }
            RuntimeRequest::SendRecoveryCode {
                server_url,
                email,
                insecure_transport_confirmed,
            } => {
                // What an earlier recovery still waits for must not take the place of this one.
                let alive = self.start_recovery(&alive, &server_url)?;
                let email = normalize_email(&email);
                let http = self.setup_http(&server_url, insecure_transport_confirmed)?;
                let sent = http.send_recovery_code(&email, cancellation.clone());
                let code_required = alive.run(&cancellation, sent).await?;
                if !code_required {
                    let recovery = Recovery {
                        server_url,
                        insecure_transport_confirmed,
                        email,
                        recovery_token: None,
                        keys: None,
                    };
                    self.keep_recovery(&alive, recovery);
                }
                Ok(RuntimeResponse::RecoveryBegun { code_required })
            }
            RuntimeRequest::VerifyRecovery {
                server_url,
                email,
                code,
                insecure_transport_confirmed,
            } => {
                let email = normalize_email(&email);
                let http = self.setup_http(&server_url, insecure_transport_confirmed)?;
                let checked = http.verify_recovery(&email, code, cancellation.clone());
                let token = alive.run(&cancellation, checked).await?;
                let accepted = token.is_some();
                let mut access = self.access();
                if !alive.is_over() {
                    access.setup = token.map(|recovery_token| {
                        AccountSetup::Recovery(Recovery {
                            server_url,
                            insecure_transport_confirmed,
                            email,
                            recovery_token: Some(recovery_token),
                            keys: None,
                        })
                    });
                }
                Ok(RuntimeResponse::RecoveryCodeChecked { accepted })
            }
            RuntimeRequest::PrepareRecovery { recovery_key } => {
                self.prepare_recovery(alive, recovery_key, cancellation)
                    .await
            }
            RuntimeRequest::RecoverAccount {
                new_master_password,
            } => {
                self.recover_account(alive, &new_master_password, cancellation)
                    .await
            }
            RuntimeRequest::DiscardAccountSetup => {
                // Nobody waits here: what still runs has to notice by itself.
                let _ = self.access().end_sign_ins();
                Ok(RuntimeResponse::AccountSetupDiscarded)
            }
            _ => unreachable!("only signup and recovery requests enter this module"),
        }
    }

    #[cfg(test)]
    pub(super) fn holds_account_setup(&self) -> bool {
        self.access().setup.is_some()
    }

    pub(super) fn prepared_account_key(
        &self,
        account_id: &AccountId,
        kind: AccountKeyKind,
    ) -> Result<Zeroizing<String>, RuntimeError> {
        match &self.access().setup {
            Some(AccountSetup::NewKey {
                account_id: prepared_for,
                kind: prepared_kind,
                key,
            }) if prepared_for == account_id && *prepared_kind == kind => Ok(key.clone()),
            _ => Err(setup_missing()),
        }
    }

    /// Setup accepts a new address, so it must check for a change of key.
    pub(super) fn setup_http(
        &self,
        server_url: &str,
        insecure_transport_confirmed: bool,
    ) -> Result<AuthHttpClient<'_>, RuntimeError> {
        self.http_at(
            &self.setup_address(server_url)?,
            insecure_transport_confirmed,
        )
    }

    /// Accounts at the same origin can have different keys during re-pairing.
    pub(super) fn account_http(
        &self,
        metadata: &crate::platform_storage::AccountMetadataDocument,
    ) -> Result<AuthHttpClient<'_>, RuntimeError> {
        let mut http = self.http_at(
            &metadata.whole_address(),
            metadata.insecure_transport_confirmed,
        )?;
        if http.tls_pin().is_some() {
            let access = self.access();
            if let Some(account) = access.accounts.get(&metadata.account_id) {
                if account.door == metadata.door {
                    http.routes = account.routes.clone();
                }
            }
        }
        Ok(http)
    }

    /// Only for an address already checked by setup or saved with this Account.
    pub(super) fn http_at(
        &self,
        server_url: &str,
        insecure_transport_confirmed: bool,
    ) -> Result<AuthHttpClient<'_>, RuntimeError> {
        let mut config = self.auth_client_config.clone().ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::AuthenticationUnavailable,
                "authentication is not configured for this Runtime",
            )
        })?;
        config.language = *self.language.lock().expect("language lock poisoned");
        AuthHttpClient::new(
            &self.http_transport,
            server_url,
            insecure_transport_confirmed,
            config,
        )
    }

    fn prepare_signup(&self) -> RuntimeResponse {
        let secret_key = Zeroizing::new(generate_secret_key());
        let recovery_key = Zeroizing::new(generate_recovery_key());
        let response = RuntimeResponse::SignupPrepared {
            secret_key: SecretString::from(secret_key.as_str()),
            recovery_key: SecretString::from(recovery_key.as_str()),
        };
        self.access().setup = Some(AccountSetup::Signup {
            secret_key,
            recovery_key,
        });
        response
    }

    /// Takes the prepared keys out for good: whatever comes of this request, they are not used again.
    async fn complete_signup(
        &self,
        alive: SigningIn,
        request: RuntimeRequest,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let RuntimeRequest::CompleteSignup {
            server_url,
            email,
            name,
            vault_name,
            master_password,
            invitation_token,
            insecure_transport_confirmed,
        } = request
        else {
            unreachable!("the caller passes a signup")
        };
        let Some(AccountSetup::Signup {
            secret_key,
            recovery_key,
        }) = self.access().setup.take()
        else {
            return Err(setup_missing());
        };
        let http = self.setup_http(&server_url, insecure_transport_confirmed)?;
        let email = normalize_email(&email);
        let user_id = generate_uuid();
        let vault_id = generate_uuid();
        let credentials = AccountCredentials::create(&email, &master_password, &secret_key)?;
        let keys = NewAccountKeys::create(&user_id, &vault_id, &credentials.master_unlock_key)?;
        let mut request = SignupRequest {
            server_name: http.server_name(),
            user_id: user_id.clone(),
            vault_id: vault_id.clone(),
            email: email.clone(),
            invitation_token: invitation_token.map(|token| token.to_string()),
            name,
            vault_name,
            secret_key_hint: get_secret_key_hint(&secret_key),
            encrypted_master_key: credentials.seal_for_recovery(&recovery_key, &email)?,
            srp_salt: credentials.srp_salt,
            srp_verifier: credentials.srp_verifier,
            public_key: keys.public_key,
            encrypted_private_key: keys.encrypted_private_key,
            // The hint of either key is its first two segments.
            recovery_key_hint: get_secret_key_hint(&recovery_key),
            recovery_key_proof: recovery_key_proof(&recovery_key)?,
            encrypted_vault_key: keys.encrypted_vault_key,
            kdf_params: kdf_params(&credentials.kdf_profile)?,
        };
        let verified = alive.run(&cancellation, async {
            let desktop = http.paired_desktop(cancellation.clone()).await?;
            let answer = http.sign_up(&request, cancellation.clone()).await?;
            let submitted = SubmittedCredentials {
                user_id: &user_id,
                email: &email,
                master_password: &master_password,
                secret_key: &secret_key,
                kdf_profile: &credentials.kdf_profile,
            };
            Ok((
                settle_submission(&http, answer, submitted, cancellation.clone()).await?,
                desktop,
            ))
        });
        let verified = verified.await;
        request.invitation_token.zeroize();
        let (verified, desktop) = verified?;
        let mut evidence = AuthenticationInstallationEvidence::new(
            secret_key.to_string(),
            insecure_transport_confirmed,
        )
        .with_own_keys(vec![EncryptedVaultKeyRequest {
            vault_id,
            encrypted_vault_key: std::mem::take(&mut request.encrypted_vault_key),
            vault_key_version: 1,
        }]);
        evidence.uses_desktop_server = desktop;
        Ok(RuntimeResponse::SignupCompleted {
            account_id: self.open_account(alive, verified, evidence).await,
        })
    }

    /// Nothing changes yet: the person saves the new keys first, so that no lost reply locks them out.
    async fn prepare_recovery(
        &self,
        alive: SigningIn,
        recovery_key: SecretString,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let mut recovery = self.take_recovery()?;
        if recovery.recovery_token.is_none() {
            let proved = self.prove_recovery_key(&alive, &recovery, &recovery_key, &cancellation);
            recovery.recovery_token = proved.await?;
        }
        let opened = self.open_recovery(&alive, &recovery, &recovery_key, &cancellation);
        if opened.await?.is_none() {
            self.keep_recovery(&alive, recovery);
            return Ok(RuntimeResponse::RecoveryKeyRejected);
        }
        let confirmed = recovery.insecure_transport_confirmed;
        let address = async {
            self.setup_http(&recovery.server_url, confirmed)?
                .address_to_pass_on(confirmed)
                .await
        };
        let server_url = match alive.run(&cancellation, address).await {
            Ok(address) => address,
            Err(error) => {
                // Nothing has changed, so the person can try it again.
                self.keep_recovery(&alive, recovery);
                return Err(error);
            }
        };
        let keys = RecoveryKeys {
            current: recovery_key,
            new_secret_key: SecretString::from(generate_secret_key()),
            new_recovery_key: SecretString::from(generate_recovery_key()),
        };
        let kit = EmergencyKit {
            server_url,
            email: recovery.email.clone(),
            secret_key: Some(keys.new_secret_key.clone()),
            recovery_key: Some(keys.new_recovery_key.clone()),
        };
        recovery.keys = Some(keys);
        self.keep_recovery(&alive, recovery);
        Ok(RuntimeResponse::RecoveryPrepared { kit })
    }

    async fn recover_account(
        &self,
        alive: SigningIn,
        new_master_password: &str,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let recovery = self.take_recovery()?;
        let (Some(keys), Some(recovery_token)) = (&recovery.keys, &recovery.recovery_token) else {
            return Err(setup_missing());
        };
        let (http, desktop) = self
            .ask_for_recovery(&alive, &recovery, &cancellation, async {
                let http =
                    self.setup_http(&recovery.server_url, recovery.insecure_transport_confirmed)?;
                let desktop = http.paired_desktop(cancellation.clone()).await?;
                Ok((http, desktop))
            })
            .await?;
        let email = &recovery.email;
        let open = || async {
            self.open_recovery(&alive, &recovery, &keys.current, &cancellation)
                .await?
                // Somebody made a new Recovery Key since this one was checked.
                .ok_or_else(not_applied)
        };
        let (mut data, mut old_master_unlock_key) = open().await?;

        let credentials =
            AccountCredentials::create(email, new_master_password, &keys.new_secret_key)?;
        let mut request = ResetPasswordRequest {
            recovery_token: recovery_token.to_string(),
            encrypted_private_key: String::new(),
            encrypted_vault_keys: Vec::new(),
            encrypted_master_key: credentials.seal_for_recovery(&keys.new_recovery_key, email)?,
            srp_salt: credentials.srp_salt,
            srp_verifier: credentials.srp_verifier,
            recovery_key_hint: get_secret_key_hint(&keys.new_recovery_key),
            recovery_key_proof: recovery_key_proof(&keys.new_recovery_key)?,
            current_recovery_key_proof: recovery_key_proof(&keys.current)?,
            secret_key_hint: get_secret_key_hint(&keys.new_secret_key),
            kdf_params: kdf_params(&credentials.kdf_profile)?,
        };
        let mut submission = 1;
        let answer = loop {
            let sealed = ResealedAccountKeys::create(
                &data.user_id,
                &data.encrypted_private_key,
                data.vault_keys
                    .iter()
                    .map(|vault| (&*vault.vault_id, &*vault.encrypted_vault_key)),
                &old_master_unlock_key,
                &credentials.master_unlock_key,
                // Somebody who recovers starts from what the Server says.
                |_, _, _| true,
            )?;
            request.encrypted_private_key = sealed.encrypted_private_key;
            request.encrypted_vault_keys = sealed.encrypted_vault_keys;
            let submitted = http.reset_password(&request, cancellation.clone());
            let answer = alive.run(&cancellation, submitted).await;
            if submission == MAX_SUBMISSIONS || !answer.as_ref().is_ok_and(vault_keys_were_outdated)
            {
                break answer;
            }
            submission += 1;
            (data, old_master_unlock_key) = open().await?;
        };
        request.recovery_token.zeroize();
        let submitted = SubmittedCredentials {
            user_id: &data.user_id,
            email,
            master_password: new_master_password,
            secret_key: &keys.new_secret_key,
            kdf_profile: &credentials.kdf_profile,
        };
        let settled = settle_submission(&http, answer?, submitted, cancellation.clone());
        let verified = alive.run(&cancellation, settled).await;
        if matches!(&verified, Err(error) if error.proves_nothing_was_done()) {
            self.keep_recovery(&alive, recovery.clone());
        }
        let mut evidence = AuthenticationInstallationEvidence::new(
            keys.new_secret_key.to_string(),
            recovery.insecure_transport_confirmed,
        )
        .with_own_keys(std::mem::take(&mut request.encrypted_vault_keys));
        evidence.uses_desktop_server = desktop;
        let verified = verified?;
        if verified
            .as_ref()
            .is_some_and(|it| it.user.encrypted_private_key == request.encrypted_private_key)
        {
            evidence.recovered_from = Some(data.encrypted_private_key);
        }
        Ok(RuntimeResponse::AccountRecovered {
            account_id: self.open_account(alive, verified, evidence).await,
        })
    }

    fn take_recovery(&self) -> Result<Recovery, RuntimeError> {
        match self.access().setup.take() {
            Some(AccountSetup::Recovery(recovery)) => Ok(recovery),
            _ => Err(setup_missing()),
        }
    }

    /// While the Server changed nothing, the person tries again without a new code.
    fn keep_recovery(&self, alive: &Alive, recovery: Recovery) {
        let mut access = self.access();
        if !alive.is_over() {
            access.setup = Some(AccountSetup::Recovery(recovery));
        }
    }

    /// Where the Server sends no mail, the proof of the Recovery Key takes the place of the code. `None`
    /// means that it is not the one of this Account.
    async fn prove_recovery_key(
        &self,
        alive: &Alive,
        recovery: &Recovery,
        recovery_key: &str,
        cancellation: &RequestCancellation,
    ) -> Result<Option<Zeroizing<String>>, RuntimeError> {
        let ask = async {
            if !validate_recovery_key(recovery_key) {
                return Ok(None);
            }
            let http =
                self.setup_http(&recovery.server_url, recovery.insecure_transport_confirmed)?;
            let proof = recovery_key_proof(recovery_key)?;
            http.verify_recovery(&recovery.email, proof, cancellation.clone())
                .await
        };
        self.ask_for_recovery(alive, recovery, cancellation, ask)
            .await
    }

    /// The Account's keys as they are now, and the master unlock key that opens them. `None` means that
    /// this Recovery Key does not.
    async fn open_recovery(
        &self,
        alive: &Alive,
        recovery: &Recovery,
        recovery_key: &str,
        cancellation: &RequestCancellation,
    ) -> Result<Option<(RecoveryDataResponse, MasterUnlockKey)>, RuntimeError> {
        let read = async {
            let Some(recovery_token) = &recovery.recovery_token else {
                return Ok(None);
            };
            if !validate_recovery_key(recovery_key) {
                return Ok(None);
            }
            let http =
                self.setup_http(&recovery.server_url, recovery.insecure_transport_confirmed)?;
            let data = http.recovery_data(recovery_token, cancellation.clone());
            let data = data.await?;
            let sealed = &data.encrypted_master_key;
            let opened = open_with_recovery_key(sealed, recovery_key, &recovery.email)?;
            Ok(opened.map(|master_unlock_key| (data, master_unlock_key)))
        };
        self.ask_for_recovery(alive, recovery, cancellation, read)
            .await
    }

    /// Asks the Server something that changes nothing. The recovery stays if it can be asked again.
    async fn ask_for_recovery<T>(
        &self,
        alive: &Alive,
        recovery: &Recovery,
        cancellation: &RequestCancellation,
        ask: impl std::future::Future<Output = Result<T, RuntimeError>>,
    ) -> Result<T, RuntimeError> {
        let answer = alive.run(cancellation, ask).await;
        if matches!(&answer, Err(error) if matches!(
            error.code,
            RuntimeErrorCode::ConnectionRequired
                | RuntimeErrorCode::RetryableTransport
                | RuntimeErrorCode::RateLimited
                | RuntimeErrorCode::ServerClosed
                | RuntimeErrorCode::ServerKeyMismatch
        )) {
            self.keep_recovery(alive, recovery.clone());
        }
        answer
    }

    /// `None` means that the Server has the new credentials and this Device could not open the Account
    /// with them. That is no failure of the signup or the recovery: the person can sign in.
    async fn open_account(
        &self,
        alive: SigningIn,
        verified: Option<VerifiedAuthentication>,
        evidence: AuthenticationInstallationEvidence,
    ) -> Option<AccountId> {
        self.install(alive, verified?, evidence).await.ok()
    }
}

/// Signs in with what was submitted. `None` means that the Server has it, but the sign-in failed.
pub(super) async fn settle_submission(
    http: &AuthHttpClient<'_>,
    answer: SubmissionAnswer,
    submitted: SubmittedCredentials<'_>,
    cancellation: RequestCancellation,
) -> Result<Option<VerifiedAuthentication>, RuntimeError> {
    let signed_in = try_authenticate(
        http,
        AuthenticationInput {
            email: submitted.email,
            master_password: submitted.master_password,
            secret_key: submitted.secret_key,
            pinned_kdf_profile: Some(submitted.kdf_profile),
            session: None,
        },
        cancellation,
    )
    .await;
    match (signed_in, answer) {
        (Ok(Some(verified)), _) if verified.user.id == submitted.user_id => Ok(Some(verified)),
        (_, SubmissionAnswer::Accepted) => Ok(None),
        // However often it was delivered, it always came to a closed door.
        (_, SubmissionAnswer::Refused(error))
            if matches!(
                error.code,
                RuntimeErrorCode::ServerClosed | RuntimeErrorCode::ServerKeyMismatch
            ) =>
        {
            Err(error)
        }
        (Ok(None), SubmissionAnswer::Refused(error)) => Err(error),
        (Ok(None), SubmissionAnswer::Unanswered) => Err(not_applied()),
        _ => Err(outcome_unknown()),
    }
}

/// The Server applied nothing, because the User's Vault keys changed since they were read.
pub(super) fn vault_keys_were_outdated(answer: &SubmissionAnswer) -> bool {
    matches!(answer, SubmissionAnswer::Refused(error)
        if error.code == RuntimeErrorCode::VaultKeySuperseded)
}

pub(super) fn not_applied() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::NotApplied,
        "The Server does not have the submitted credentials",
    )
}

pub(super) fn outcome_unknown() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::OutcomeUnknown,
        "The Server may have applied the request, and signing in did not tell",
    )
}

pub(super) fn recovery_key_proof(recovery_key: &str) -> Result<String, RuntimeError> {
    derive_recovery_key_proof(recovery_key)
        .map(|proof| proof.to_string())
        .map_err(|_| RuntimeError::invariant("The Recovery Key gives no proof"))
}

pub(super) fn kdf_params(profile: &KdfProfile) -> Result<KdfParamsRequest, RuntimeError> {
    let number = |value: u32| {
        i32::try_from(value).map_err(|_| RuntimeError::invariant("KDF profile is out of range"))
    };
    Ok(KdfParamsRequest {
        algorithm: profile.algorithm.clone(),
        memory_kib: number(profile.memory_kib)?,
        iterations: number(profile.iterations)?,
        parallelism: number(profile.parallelism)?,
        schema_version: number(profile.schema_version)?,
    })
}

pub(super) fn require_not_cancelled(
    cancellation: &RequestCancellation,
) -> Result<(), RuntimeError> {
    if cancellation.is_cancelled() {
        return Err(RuntimeError::new(
            RuntimeErrorCode::Cancelled,
            "caller cancelled before the submission",
        ));
    }
    Ok(())
}

fn setup_missing() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthorityMissing,
        "Nothing is prepared for this request",
    )
}
