//! Changing the master password, the email, the Secret Key or the Recovery Key of an unlocked Account.
//!
//! Every change starts with a sign-in with the current credentials. It proves the master password, and
//! its answer carries the private key and all Vault keys as the Server has them now. After the
//! submission Core signs in with the new credentials, and with the current ones if that fails, so that
//! a lost reply does not leave open which of them count.
//!
//! The Account then opens like after a Quick unlock: same generation, same unsent changes. The worker
//! rests from start to end, so it does not run into a Session that the change has ended. The person can
//! go on meanwhile. Lock and removal cancel its requests instead of waiting for them.

use super::account_setup::{
    kdf_params, not_applied, outcome_unknown, recovery_key_proof, require_not_cancelled,
    settle_submission, vault_keys_were_outdated, AccountSetup, SubmittedCredentials,
    MAX_SUBMISSIONS,
};
use super::changes::AccountScope;
use super::session::ended_meanwhile;
use super::*;
use crate::{
    account_keys::{
        seal_existing_for_recovery, AccountCredentials, MasterUnlockKey, ResealedAccountKeys,
    },
    auth_http::{CredentialChangeRequest, SubmissionAnswer},
    authentication::try_authenticate,
    platform_storage::{AccountMetadataDocument, QuickUnlockDocument},
    server_contract::{
        AuthVaultKeyResponse, EmailChangeRequest, ErrorCode, PasswordChangeRequest,
        RecoveryKeyRequest, SecretKeyRotationRequest,
    },
    AccountKeyKind, CredentialChange, EmergencyKit, SecretString,
};
use bittery_crypto_core::{
    generate_recovery_key, generate_secret_key, get_secret_key_hint, is_same_password,
    normalize_email, KdfProfile,
};

/// An unlocked Account, and what this Device stores about how it is opened.
pub(super) struct Installed {
    pub(super) state: Arc<AccountState>,
    /// Every request to the Server ends with the next Lock. What is stored after one is not
    /// interrupted, because a Lock waits for that.
    pub(super) alive: Alive,
    metadata: AccountMetadataDocument,
    quick_unlock: QuickUnlockDocument,
}

pub(super) struct Credentials {
    pub(super) email: String,
    master_password: SecretString,
    secret_key: SecretString,
    kdf_profile: KdfProfile,
}

impl Credentials {
    fn input(&self) -> AuthenticationInput<'_> {
        AuthenticationInput {
            email: &self.email,
            master_password: &self.master_password,
            secret_key: &self.secret_key,
            pinned_kdf_profile: Some(&self.kdf_profile),
        }
    }
}

/// The answer to a sign-in with the current credentials.
pub(super) struct Proof {
    pub(super) token: Zeroizing<String>,
    master_unlock_key: MasterUnlockKey,
    encrypted_private_key: String,
    vault_keys: Vec<AuthVaultKeyResponse>,
    /// Another device may have made it stronger since this one signed in.
    kdf_profile: KdfProfile,
}

/// The new master unlock key has to wrap the key of every own Vault again. During a journey the Server
/// does not name them all, and whoever is asked for a password then should not open them either.
fn require_every_vault(state: &AccountState) -> Result<(), RuntimeError> {
    if state.is_travelling() {
        return Err(RuntimeError::new(
            RuntimeErrorCode::TravelModeOn,
            "new credentials do not reach a Vault that Travel mode hides",
        ));
    }
    Ok(())
}

impl Runtime {
    pub(super) async fn change_credentials(
        &self,
        request: RuntimeRequest,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let RuntimeRequest::ChangeCredentials {
            account_id,
            current_master_password,
            change,
        } = request
        else {
            unreachable!("the caller passes a credential change")
        };
        let unlocked = {
            let installed = self.installed_credentials(&account_id).await?;
            if change != CredentialChange::RecoveryKey {
                require_every_vault(&installed.state)?;
            }
            let signing_in = self.begin_signing_in(&account_id);
            let signing_in = installed.alive.run(&cancellation, signing_in).await?;
            let current = installed.credentials(current_master_password);
            let unlocked = if change == CredentialChange::RecoveryKey {
                self.change_recovery_key(&installed, &current, &cancellation)
                    .await?;
                true
            } else {
                self.replace_credentials(&installed, &current, &change, &cancellation)
                    .await?
            };
            // The worker goes on before anybody waits for it.
            drop(signing_in);
            unlocked
                && self
                    .after_unlock(&installed.alive, &account_id, &cancellation)
                    .await
                    .is_ok()
        };
        if !unlocked {
            // The live keys and the Session belong to the replaced credentials. The new ones are
            // stored, so the master password opens the Account again.
            let _ = self.lock(&account_id).await;
        }
        Ok(RuntimeResponse::CredentialsChanged { unlocked })
    }

    pub(super) async fn installed_credentials(
        &self,
        account_id: &AccountId,
    ) -> Result<Installed, RuntimeError> {
        let alive = self.session(account_id)?.alive.clone();
        let state = self.require_snapshot(account_id)?;
        let missing = || {
            RuntimeError::new(
                RuntimeErrorCode::CredentialUnavailable,
                "This Device does not store the credentials of this Account",
            )
        };
        let storage = &self.platform_storage;
        let metadata = storage.load_account_metadata(account_id, &state.incarnation);
        let metadata = metadata.await?.ok_or_else(missing)?;
        let quick_unlock = storage.load_quick_unlock(account_id, &state.incarnation);
        let quick_unlock = quick_unlock.await?.ok_or_else(missing)?;
        Ok(Installed {
            state,
            alive,
            metadata,
            quick_unlock,
        })
    }

    /// Compares the master password with the unlocked Account, so that a typing error shows before the
    /// person saves the new key. The change itself proves it at the Server.
    pub(super) async fn prepare_account_key(
        &self,
        session: &Session,
        account_id: AccountId,
        current_master_password: &str,
        kind: AccountKeyKind,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let installed = self.installed_credentials(&account_id).await?;
        if kind == AccountKeyKind::SecretKey {
            require_every_vault(&installed.state)?;
        }
        self.require_password(session, current_master_password)
            .await?;
        let key = Zeroizing::new(match kind {
            AccountKeyKind::SecretKey => generate_secret_key(),
            AccountKeyKind::RecoveryKey => generate_recovery_key(),
        });
        let new_key = SecretString::from(key.as_str());
        let http = installed.http(self)?;
        let address = http.address_to_pass_on(installed.metadata.insecure_transport_confirmed);
        let kit = EmergencyKit {
            server_url: address.await?,
            email: normalize_email(&installed.metadata.email),
            // A new Secret Key ends the Recovery Key.
            secret_key: Some(match kind {
                AccountKeyKind::SecretKey => new_key.clone(),
                AccountKeyKind::RecoveryKey => installed.quick_unlock.secret_key.clone(),
            }),
            recovery_key: (kind == AccountKeyKind::RecoveryKey).then(|| new_key.clone()),
        };
        let response = RuntimeResponse::AccountKeyPrepared { key: new_key, kit };
        let mut access = self.access();
        if session.alive.is_over() {
            return Err(ended_meanwhile());
        }
        access.setup = Some(AccountSetup::NewKey {
            account_id,
            kind,
            key,
        });
        Ok(response)
    }

    /// The master password is proved before the code is sent, so only the code can be wrong later.
    pub(super) async fn prepare_email_change(
        &self,
        request: RuntimeRequest,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let RuntimeRequest::PrepareEmailChange {
            account_id,
            current_master_password,
            new_email,
        } = request
        else {
            unreachable!("the caller passes a new email")
        };
        let installed = self.installed_credentials(&account_id).await?;
        require_every_vault(&installed.state)?;
        let alive = &installed.alive;
        let signing_in = self.begin_signing_in(&account_id);
        let _signing_in = alive.run(&cancellation, signing_in).await?;
        let current = installed.credentials(current_master_password);
        let http = installed.http(self)?;
        let proof = self
            .prove_current_credentials(&http, &installed, &current)
            .await?
            .ok_or_else(credentials_rejected)?;
        let email = normalize_email(&new_email);
        let code = http.request_email_change_code(&proof.token, email, cancellation.clone());
        Ok(RuntimeResponse::EmailChangePrepared {
            code_required: alive.run(&cancellation, code).await?,
        })
    }

    /// Answers whether the Account is open with the new credentials.
    async fn replace_credentials(
        &self,
        installed: &Installed,
        current: &Credentials,
        change: &CredentialChange,
        cancellation: &RequestCancellation,
    ) -> Result<bool, RuntimeError> {
        let (state, alive) = (&installed.state, &installed.alive);
        let mut next = Credentials {
            email: current.email.clone(),
            master_password: current.master_password.clone(),
            secret_key: current.secret_key.clone(),
            kdf_profile: current.kdf_profile.clone(),
        };
        match change {
            CredentialChange::MasterPassword {
                new_master_password,
            } => {
                // It signs in as before, so nobody could tell a lost request from one that arrived.
                if is_same_password(&current.master_password, new_master_password) {
                    return Err(RuntimeError::new(
                        RuntimeErrorCode::MasterPasswordUnchanged,
                        "the new master password is the current one",
                    ));
                }
                next.master_password = new_master_password.clone();
            }
            CredentialChange::Email { new_email, .. } => next.email = normalize_email(new_email),
            CredentialChange::SecretKey => {
                let key =
                    self.prepared_account_key(&state.account_id, AccountKeyKind::SecretKey)?;
                next.secret_key = SecretString::from(key.as_str());
            }
            CredentialChange::RecoveryKey => unreachable!("it does not replace the credentials"),
        }
        let sealed =
            AccountCredentials::create(&next.email, &next.master_password, &next.secret_key)?;
        next.kdf_profile = sealed.kdf_profile.clone();

        let http = installed.http(self)?;
        let never = RequestCancellation::new();
        let mut submission = 1;
        let verified = loop {
            let Some(proof) = self
                .prove_current_credentials(&http, installed, current)
                .await?
            else {
                // An earlier attempt may have arrived after all. Then the new credentials tell.
                let signed_in = try_authenticate(&http, next.input(), never.clone());
                match alive.run(&never, signed_in).await? {
                    Some(verified) if verified.user.id == state.user_id => break Some(verified),
                    _ => return Err(credentials_rejected()),
                }
            };
            // Read again, because a refresh may have brought a newer key meanwhile.
            let known = self.require_snapshot(&state.account_id)?;
            let request = change_request(change, &known, &proof, &sealed, &next)?;
            // From here on the caller cannot take the change back.
            require_not_cancelled(cancellation)?;
            let submitted = http.change_credentials(&proof.token, &request, never.clone());
            let answer = alive.run(&never, submitted).await?;
            if found_an_old_sign_in(&answer) && submission > 1 {
                return Err(not_applied());
            }
            if found_an_old_sign_in(&answer)
                || (submission < MAX_SUBMISSIONS && vault_keys_were_outdated(&answer))
            {
                submission += 1;
                continue;
            }
            if matches!(answer, SubmissionAnswer::Accepted) {
                // Whatever happens next, only these open the Account.
                if !self.store_credentials(installed, &next, &sealed).await? {
                    return Ok(false);
                }
            }
            let submitted = SubmittedCredentials {
                user_id: &state.user_id,
                email: &next.email,
                master_password: &next.master_password,
                secret_key: &next.secret_key,
                kdf_profile: &next.kdf_profile,
            };
            let settled = settle_submission(&http, answer, submitted, never.clone());
            match alive.run(&never, settled).await {
                Ok(verified) => break verified,
                Err(error)
                    if matches!(
                        error.code,
                        RuntimeErrorCode::NotApplied | RuntimeErrorCode::OutcomeUnknown
                    ) =>
                {
                    // Signing in also ends the Session of the lost request, so that a late delivery
                    // cannot apply it after all.
                    let current_still_counts = self
                        .prove_current_credentials(&http, installed, current)
                        .await;
                    return Err(match current_still_counts {
                        Ok(Some(_)) => not_applied(),
                        _ => outcome_unknown(),
                    });
                }
                Err(error) => return Err(error),
            }
        };
        self.access().setup = None;
        // If opening fails, a Quick unlock with the new credentials still works.
        let is_stored = self.store_credentials(installed, &next, &sealed).await?;
        let Some(verified) = verified.filter(|_| is_stored) else {
            return Ok(false);
        };
        let scope = AccountScope::from(state);
        let opened = self.open_verified(alive, &scope, verified).await;
        Ok(opened.is_ok())
    }

    /// Signing in ends the Session this Device had, so the new one takes its place at once. `None`
    /// means that the Server refused the credentials.
    pub(super) async fn prove_current_credentials(
        &self,
        http: &AuthHttpClient<'_>,
        installed: &Installed,
        current: &Credentials,
    ) -> Result<Option<Proof>, RuntimeError> {
        let never = RequestCancellation::new();
        let signed_in = try_authenticate(http, current.input(), never.clone());
        let Some(verified) = installed.alive.run(&never, signed_in).await? else {
            return Ok(None);
        };
        let proof = Proof {
            token: verified.token.clone(),
            master_unlock_key: verified.master_unlock_key.clone(),
            encrypted_private_key: verified.user.encrypted_private_key.clone(),
            vault_keys: verified.vault_keys.clone(),
            kdf_profile: verified.kdf_profile.clone(),
        };
        let prepared = prepare_quick_unlock(
            verified,
            installed.metadata.clone(),
            installed.quick_unlock.clone(),
            false,
            &*self.clock,
        )?;
        let account_id = &installed.state.account_id;
        let _sign_in = self.sign_in_of(account_id).await?;
        if !self.is_still_signed_in(installed).await? {
            return Err(ended_meanwhile());
        }
        self.platform_storage
            .store_current_session(&prepared.current_session)
            .await?;
        self.note_session_available(account_id);
        Ok(Some(proof))
    }

    /// Another tab may have signed out, removed the Account or signed in again since the person began.
    async fn is_still_signed_in(&self, installed: &Installed) -> Result<bool, RuntimeError> {
        let (account_id, incarnation) = (&installed.state.account_id, &installed.state.incarnation);
        let storage = &self.platform_storage;
        let quick_unlock = storage.load_quick_unlock(account_id, incarnation).await?;
        Ok(quick_unlock.is_some())
    }

    /// Answers whether it did. What nobody is signed in to any more does not come back.
    async fn store_credentials(
        &self,
        installed: &Installed,
        next: &Credentials,
        sealed: &AccountCredentials,
    ) -> Result<bool, RuntimeError> {
        let (account_id, incarnation) = (&installed.state.account_id, &installed.state.incarnation);
        let _sign_in = self.sign_in_of(account_id).await?;
        if !self.is_still_signed_in(installed).await? {
            return Ok(false);
        }
        let storage = &self.platform_storage;
        // The person may have changed their name meanwhile.
        let metadata = storage.load_account_metadata(account_id, incarnation);
        let Some(mut metadata) = metadata.await? else {
            return Ok(false);
        };
        metadata.email = next.email.clone();
        metadata.secret_key_hint = get_secret_key_hint(&next.secret_key);
        metadata.pinned_kdf_profile = next.kdf_profile.clone();
        let mut quick_unlock = installed.quick_unlock.clone();
        quick_unlock.secret_key = next.secret_key.clone();
        storage.store_account_metadata(&metadata).await?;
        storage.store_quick_unlock(&quick_unlock).await?;
        let biometric_unlock = storage.load_biometric_unlock(account_id, incarnation).await;
        if let Ok(Some(_)) = biometric_unlock {
            let key = &sealed.master_unlock_key;
            let sealed = seal_biometric_unlock(account_id, incarnation, key)?;
            self.keep_biometric_unlock(&sealed).await?;
        }
        self.access().account(account_id).describe(&metadata);
        self.publish_change();
        Ok(true)
    }

    /// The master unlock key stays, and with it every other key and Session. No sign-in tells which
    /// Recovery Key the Server has, but storing the same one again does no harm.
    async fn change_recovery_key(
        &self,
        installed: &Installed,
        current: &Credentials,
        cancellation: &RequestCancellation,
    ) -> Result<(), RuntimeError> {
        let account_id = &installed.state.account_id;
        let recovery_key = self.prepared_account_key(account_id, AccountKeyKind::RecoveryKey)?;
        let http = installed.http(self)?;
        let mut proof = self
            .prove_current_credentials(&http, installed, current)
            .await?
            .ok_or_else(credentials_rejected)?;
        let request = CredentialChangeRequest::RecoveryKey(RecoveryKeyRequest {
            encrypted_master_key: seal_existing_for_recovery(
                &current.email,
                &current.master_password,
                &current.secret_key,
                &proof.kdf_profile,
                &recovery_key,
            )?,
            recovery_key_hint: get_secret_key_hint(&recovery_key),
            recovery_key_proof: recovery_key_proof(&recovery_key)?,
        });
        require_not_cancelled(cancellation)?;
        let never = RequestCancellation::new();
        for submission in 1..=MAX_SUBMISSIONS {
            let submitted = http.change_credentials(&proof.token, &request, never.clone());
            let answer = installed.alive.run(&never, submitted).await?;
            if submission == 1 && found_an_old_sign_in(&answer) {
                proof = self
                    .prove_current_credentials(&http, installed, current)
                    .await?
                    .ok_or_else(credentials_rejected)?;
                continue;
            }
            match answer {
                SubmissionAnswer::Accepted => {
                    self.access().setup = None;
                    return Ok(());
                }
                SubmissionAnswer::Refused(error) if submission == 1 => return Err(error),
                answer if found_an_old_sign_in(&answer) => return Err(not_applied()),
                SubmissionAnswer::Refused(_) => break,
                SubmissionAnswer::Unanswered => {}
            }
        }
        Err(outcome_unknown())
    }
}

impl Installed {
    pub(super) fn credentials(&self, master_password: SecretString) -> Credentials {
        Credentials {
            email: normalize_email(&self.metadata.email),
            master_password,
            secret_key: self.quick_unlock.secret_key.clone(),
            kdf_profile: self.metadata.pinned_kdf_profile.clone(),
        }
    }

    pub(super) fn http<'a>(
        &self,
        runtime: &'a Runtime,
    ) -> Result<AuthHttpClient<'a>, RuntimeError> {
        runtime.account_http(&self.metadata)
    }
}

fn found_an_old_sign_in(answer: &SubmissionAnswer) -> bool {
    matches!(answer, SubmissionAnswer::Refused(error) if needs_recent_sign_in(error))
}

/// The Server applied nothing, because it found the sign-in before the submission too old.
pub(super) fn needs_recent_sign_in(error: &RuntimeError) -> bool {
    error
        .team_page_problem
        .as_ref()
        .is_some_and(|problem| problem.code == ErrorCode::RecentSignInRequired)
}

fn change_request(
    change: &CredentialChange,
    state: &AccountState,
    proof: &Proof,
    sealed: &AccountCredentials,
    next: &Credentials,
) -> Result<CredentialChangeRequest, RuntimeError> {
    let ResealedAccountKeys {
        encrypted_private_key,
        encrypted_vault_keys,
    } = ResealedAccountKeys::create(
        &state.user_id,
        &proof.encrypted_private_key,
        proof
            .vault_keys
            .iter()
            .map(|key| (&*key.vault_id, &*key.encrypted_vault_key)),
        &proof.master_unlock_key,
        &sealed.master_unlock_key,
        |vault_id, version, key| state.takes_own_key(vault_id, version, key),
    )?;
    let srp_salt = sealed.srp_salt.clone();
    let srp_verifier = sealed.srp_verifier.clone();
    let kdf_params = kdf_params(&sealed.kdf_profile)?;
    Ok(match change {
        CredentialChange::MasterPassword { .. } => {
            CredentialChangeRequest::MasterPassword(PasswordChangeRequest {
                encrypted_private_key,
                encrypted_vault_keys,
                srp_salt,
                srp_verifier,
                kdf_params,
            })
        }
        CredentialChange::Email { code, .. } => {
            CredentialChangeRequest::Email(EmailChangeRequest {
                new_email: next.email.clone(),
                code: code.clone(),
                encrypted_private_key,
                encrypted_vault_keys,
                srp_salt,
                srp_verifier,
                kdf_params,
            })
        }
        CredentialChange::SecretKey => {
            CredentialChangeRequest::SecretKey(SecretKeyRotationRequest {
                secret_key_hint: get_secret_key_hint(&next.secret_key),
                encrypted_private_key,
                encrypted_vault_keys,
                srp_salt,
                srp_verifier,
                kdf_params,
            })
        }
        CredentialChange::RecoveryKey => unreachable!("it does not replace the credentials"),
    })
}
