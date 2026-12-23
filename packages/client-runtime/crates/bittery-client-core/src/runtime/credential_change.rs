//! Changing the master password, the email, the Secret Key or the Recovery Key of an unlocked Account.
//!
//! Every change starts with a sign-in with the current credentials. It proves the master password, and
//! its answer carries the private key and all Vault keys as the Server has them now. After the
//! submission Core signs in with the new credentials, and with the current ones if that fails, so that
//! a lost reply does not leave open which of them count.
//!
//! The Account then opens like after a Quick unlock: same generation, same unsent changes. A change
//! holds Account execution from start to end, so no other work of this Account runs into a Session that
//! the change has ended. Lock and removal cancel its requests instead of waiting for them.

use super::account_setup::{
    kdf_params, not_applied, outcome_unknown, require_not_cancelled, settle_submission,
    vault_keys_were_outdated, AccountSetup, SubmittedCredentials, MAX_SUBMISSIONS,
};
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
    AccountKeyKind, CredentialChange, SecretString,
};
use bittery_crypto_core::{
    derive_keys, generate_recovery_key, generate_secret_key, get_secret_key_hint, normalize_email,
    KdfProfile,
};
use subtle::ConstantTimeEq;

/// What this Device stores about how the Account is opened.
pub(super) struct Installed {
    pub(super) snapshot: Arc<AccountState>,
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
}

impl Runtime {
    pub(super) async fn request_credential_change(
        &self,
        request: RuntimeRequest,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let account_id = request
            .account_id()
            .expect("a credential change names its Account")
            .clone();
        let response = {
            let _admission = self.teardown_admission.read().await;
            self.reject_request_during_pending_teardown(&request)?;
            let lock = self.account_execution_lock(&account_id)?;
            let execution = lock.lock().await;
            let installed = self.installed_credentials(&account_id).await?;
            let lifetime = RequestCancellation::new();
            let _foreground = self.foreground_attachments.register(
                &account_id,
                &installed.snapshot.incarnation,
                lifetime.clone(),
            )?;
            require_not_cancelled(&cancellation)?;
            match request {
                RuntimeRequest::PrepareAccountKey {
                    current_master_password,
                    kind,
                    ..
                } => self.prepare_account_key(&installed, &current_master_password, kind),
                RuntimeRequest::PrepareEmailChange {
                    current_master_password,
                    new_email,
                    ..
                } => {
                    self.prepare_email_change(
                        &installed,
                        current_master_password,
                        &new_email,
                        lifetime,
                    )
                    .await
                }
                RuntimeRequest::ChangeCredentials {
                    current_master_password,
                    change: CredentialChange::RecoveryKey,
                    ..
                } => {
                    self.change_recovery_key(
                        &installed,
                        current_master_password,
                        cancellation,
                        lifetime,
                    )
                    .await
                }
                RuntimeRequest::ChangeCredentials {
                    current_master_password,
                    change,
                    ..
                } => {
                    self.change_credentials(
                        installed,
                        current_master_password,
                        change,
                        cancellation,
                        lifetime,
                        execution,
                    )
                    .await
                }
                _ => unreachable!("only credential changes enter this module"),
            }?
        };
        if response == (RuntimeResponse::CredentialsChanged { unlocked: false }) {
            // The live keys and the Session belong to the replaced credentials. The new ones are
            // stored, so the master password opens the Account again.
            let _ = self
                .retire_account_access(&account_id, AccessRetirement::Lock)
                .await;
        }
        Ok(response)
    }

    pub(super) async fn installed_credentials(
        &self,
        account_id: &AccountId,
    ) -> Result<Installed, RuntimeError> {
        self.require_native_local_unlock_allowed(account_id)?;
        let snapshot = self.require_setup_access(account_id)?;
        let missing = || {
            RuntimeError::new(
                RuntimeErrorCode::CredentialUnavailable,
                "This Device does not store the credentials of this Account",
            )
        };
        let metadata = self
            .platform_storage
            .load_account_metadata(account_id, &snapshot.incarnation)
            .await?
            .ok_or_else(missing)?;
        let quick_unlock = self
            .platform_storage
            .load_quick_unlock(account_id, &snapshot.incarnation)
            .await?
            .ok_or_else(missing)?;
        Ok(Installed {
            snapshot,
            metadata,
            quick_unlock,
        })
    }

    /// Compares the master password with the unlocked Account, so that a typing error shows before the
    /// person saves the new key. The change itself proves it at the Server.
    fn prepare_account_key(
        &self,
        installed: &Installed,
        current_master_password: &str,
        kind: AccountKeyKind,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let account_id = &installed.snapshot.account_id;
        let typed = derive_keys(
            current_master_password,
            &installed.quick_unlock.secret_key,
            &normalize_email(&installed.metadata.email),
            &installed.metadata.pinned_kdf_profile,
        )
        .map_err(|_| startup_invariant("Account keys could not be derived"))?;
        let opens = self
            .copy_live_master_unlock_key(account_id, &installed.snapshot.incarnation)
            .is_some_and(|live| bool::from(live.ct_eq(&typed.master_unlock_key)));
        if !opens {
            return Err(credentials_rejected());
        }
        let key = Zeroizing::new(match kind {
            AccountKeyKind::SecretKey => generate_secret_key(),
            AccountKeyKind::RecoveryKey => generate_recovery_key(),
        });
        let response = RuntimeResponse::AccountKeyPrepared {
            key: SecretString::from(key.as_str()),
        };
        self.replace_account_setup(Some(AccountSetup::NewKey {
            account_id: account_id.clone(),
            kind,
            key,
        }));
        Ok(response)
    }

    /// The master password is proved before the code is sent, so only the code can be wrong later.
    async fn prepare_email_change(
        &self,
        installed: &Installed,
        current_master_password: SecretString,
        new_email: &str,
        lifetime: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let current = installed.credentials(current_master_password);
        let http = installed.http(self)?;
        let proof = self
            .prove_current_credentials(&http, installed, &current, &lifetime)
            .await?
            .ok_or_else(credentials_rejected)?;
        Ok(RuntimeResponse::EmailChangePrepared {
            code_required: http
                .request_email_change_code(&proof.token, normalize_email(new_email), lifetime)
                .await?,
        })
    }

    async fn change_credentials(
        &self,
        installed: Installed,
        current_master_password: SecretString,
        change: CredentialChange,
        cancellation: RequestCancellation,
        lifetime: RequestCancellation,
        execution: tokio::sync::MutexGuard<'_, ()>,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let snapshot = &installed.snapshot;
        let current = installed.credentials(current_master_password);
        let mut next = Credentials {
            email: current.email.clone(),
            master_password: current.master_password.clone(),
            secret_key: current.secret_key.clone(),
            kdf_profile: current.kdf_profile.clone(),
        };
        match &change {
            CredentialChange::MasterPassword {
                new_master_password,
            } => next.master_password = new_master_password.clone(),
            CredentialChange::Email { new_email, .. } => next.email = normalize_email(new_email),
            CredentialChange::SecretKey => {
                let key =
                    self.prepared_account_key(&snapshot.account_id, AccountKeyKind::SecretKey)?;
                next.secret_key = SecretString::from(key.as_str());
            }
            CredentialChange::RecoveryKey => unreachable!("it does not replace the credentials"),
        }
        let sealed =
            AccountCredentials::create(&next.email, &next.master_password, &next.secret_key)?;
        next.kdf_profile = sealed.kdf_profile.clone();

        let http = installed.http(self)?;
        let mut submission = 1;
        let verified = loop {
            let Some(proof) = self
                .prove_current_credentials(&http, &installed, &current, &lifetime)
                .await?
            else {
                // An earlier attempt may have arrived after all. Then the new credentials tell.
                match try_authenticate(&http, next.input(), lifetime.clone()).await? {
                    Some(verified) if verified.user.id == snapshot.user_id => {
                        break Some(verified);
                    }
                    _ => return Err(credentials_rejected()),
                }
            };
            let request = change_request(&change, &snapshot.user_id, &proof, &sealed, &next)?;
            // From here on the caller cannot take the change back.
            require_not_cancelled(&cancellation)?;
            require_not_cancelled(&lifetime)?;
            let answer = http
                .change_credentials(&proof.token, &request, lifetime.clone())
                .await?;
            if found_an_old_sign_in(&answer) && submission > 1 {
                return Err(not_applied());
            }
            if found_an_old_sign_in(&answer)
                || (submission < MAX_SUBMISSIONS && vault_keys_were_outdated(&answer))
            {
                submission += 1;
                continue;
            }
            let settled = settle_submission(
                &http,
                answer,
                SubmittedCredentials {
                    user_id: &snapshot.user_id,
                    email: &next.email,
                    master_password: &next.master_password,
                    secret_key: &next.secret_key,
                    kdf_profile: &next.kdf_profile,
                },
                lifetime.clone(),
            )
            .await;
            match settled {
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
                        .prove_current_credentials(&http, &installed, &current, &lifetime)
                        .await;
                    return Err(match current_still_counts {
                        Ok(Some(_)) => not_applied(),
                        _ => outcome_unknown(),
                    });
                }
                Err(error) => return Err(error),
            }
        };
        self.replace_account_setup(None);
        Ok(RuntimeResponse::CredentialsChanged {
            unlocked: self
                .open_with_new_credentials(installed, &next, &sealed, verified, execution)
                .await
                .is_ok(),
        })
    }

    /// Signing in ends the Session this Device had, so the new one takes its place at once. `None`
    /// means that the Server refused the credentials.
    pub(super) async fn prove_current_credentials(
        &self,
        http: &AuthHttpClient<'_>,
        installed: &Installed,
        current: &Credentials,
        lifetime: &RequestCancellation,
    ) -> Result<Option<Proof>, RuntimeError> {
        let Some(verified) = try_authenticate(http, current.input(), lifetime.clone()).await?
        else {
            return Ok(None);
        };
        let proof = Proof {
            token: verified.token.clone(),
            master_unlock_key: verified.master_unlock_key.clone(),
            encrypted_private_key: verified.user.encrypted_private_key.clone(),
            vault_keys: verified.vault_keys.clone(),
        };
        let prepared = prepare_quick_unlock(
            verified,
            installed.metadata.clone(),
            installed.quick_unlock.clone(),
            false,
            &SystemClock,
        )?;
        self.platform_storage
            .store_current_session(&prepared.current_session)
            .await?;
        self.note_session_available(&installed.snapshot.account_id);
        Ok(Some(proof))
    }

    /// Stores the new credentials first. If opening fails, a Quick unlock with them still works.
    async fn open_with_new_credentials(
        &self,
        installed: Installed,
        next: &Credentials,
        sealed: &AccountCredentials,
        verified: Option<VerifiedAuthentication>,
        execution: tokio::sync::MutexGuard<'_, ()>,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let Installed {
            snapshot,
            mut metadata,
            mut quick_unlock,
        } = installed;
        let account_id = &snapshot.account_id;
        metadata.email = next.email.clone();
        metadata.secret_key_hint = get_secret_key_hint(&next.secret_key);
        metadata.pinned_kdf_profile = next.kdf_profile.clone();
        quick_unlock.secret_key = next.secret_key.clone();
        let storage = &self.platform_storage;
        storage.store_account_metadata(&metadata).await?;
        storage.store_quick_unlock(&quick_unlock).await?;
        if let Ok(Some(_)) = storage
            .load_biometric_unlock(account_id, &snapshot.incarnation)
            .await
        {
            storage
                .store_biometric_unlock(&seal_biometric_unlock(
                    account_id,
                    &snapshot.incarnation,
                    &sealed.master_unlock_key,
                )?)
                .await?;
        }
        {
            let _publication = self.publication.lock().expect("publication lock poisoned");
            self.account_display_identities
                .lock()
                .expect("Account display identity lock poisoned")
                .insert(account_id.clone(), account_presentation(&metadata));
        }
        // Whoever borrowed the replaced keys has to ask again.
        self.native_authority.retire_account(account_id);
        self.biometric.retire(account_id);
        let verified = verified.ok_or_else(outcome_unknown)?;
        let prepared = prepare_quick_unlock(verified, metadata, quick_unlock, false, &SystemClock)?;
        self.commit_quick_unlock(snapshot, prepared, execution)
            .await
    }

    /// The master unlock key stays, and with it every other key and Session. No sign-in tells which
    /// Recovery Key the Server has, but storing the same one again does no harm.
    async fn change_recovery_key(
        &self,
        installed: &Installed,
        current_master_password: SecretString,
        cancellation: RequestCancellation,
        lifetime: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let recovery_key =
            self.prepared_account_key(&installed.snapshot.account_id, AccountKeyKind::RecoveryKey)?;
        let current = installed.credentials(current_master_password);
        let http = installed.http(self)?;
        let mut proof = self
            .prove_current_credentials(&http, installed, &current, &lifetime)
            .await?
            .ok_or_else(credentials_rejected)?;
        let request = CredentialChangeRequest::RecoveryKey(RecoveryKeyRequest {
            encrypted_master_key: seal_existing_for_recovery(
                &current.email,
                &current.master_password,
                &current.secret_key,
                &current.kdf_profile,
                &recovery_key,
            )?,
            recovery_key_hint: get_secret_key_hint(&recovery_key),
        });
        require_not_cancelled(&cancellation)?;
        require_not_cancelled(&lifetime)?;
        for submission in 1..=MAX_SUBMISSIONS {
            let answer = http
                .change_credentials(&proof.token, &request, lifetime.clone())
                .await?;
            if submission == 1 && found_an_old_sign_in(&answer) {
                proof = self
                    .prove_current_credentials(&http, installed, &current, &lifetime)
                    .await?
                    .ok_or_else(credentials_rejected)?;
                continue;
            }
            match answer {
                SubmissionAnswer::Accepted => {
                    self.replace_account_setup(None);
                    return Ok(RuntimeResponse::CredentialsChanged { unlocked: true });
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
        runtime.sessionless_http(
            &self.metadata.normalized_server_url,
            self.metadata.insecure_transport_confirmed,
        )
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
    user_id: &str,
    proof: &Proof,
    sealed: &AccountCredentials,
    next: &Credentials,
) -> Result<CredentialChangeRequest, RuntimeError> {
    let ResealedAccountKeys {
        encrypted_private_key,
        encrypted_vault_keys,
    } = ResealedAccountKeys::create(
        user_id,
        &proof.encrypted_private_key,
        proof
            .vault_keys
            .iter()
            .map(|key| (&*key.vault_id, &*key.encrypted_vault_key)),
        &proof.master_unlock_key,
        &sealed.master_unlock_key,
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
