//! Signup and Account recovery.
//!
//! Core creates every key, and keeps what it needs between two requests in memory only. After the
//! submission it always signs in with the new credentials and installs the Account over the path of any
//! other sign-in. That also answers the question a lost reply leaves open: whether the Server applied
//! the submission.

use super::*;
use crate::{
    account_keys::{
        open_with_recovery_key, reseal_owner_vault_key, AccountCredentials, MasterUnlockKey,
        NewAccountKeys, ResealedAccountKeys,
    },
    auth_http::SubmissionAnswer,
    authentication::try_authenticate,
    replica::{resealed_vault_creation, OperationKind},
    server_contract::{KdfParamsRequest, ResetPasswordRequest, SignupRequest},
    AccountKeyKind, SecretString, SignupPlan,
};
use bittery_crypto_core::{
    generate_recovery_key, generate_secret_key, generate_uuid, get_secret_key_hint,
    normalize_email, validate_recovery_key, KdfProfile,
};

/// Another Device can create a Vault or replace a Vault key between a read and the submission.
pub(super) const MAX_SUBMISSIONS: usize = 3;

/// What waits in memory for the next request of a signup, a recovery or a new key.
pub(super) enum AccountSetup {
    Signup {
        secret_key: Zeroizing<String>,
        recovery_key: Zeroizing<String>,
    },
    Recovery {
        server_url: String,
        insecure_transport_confirmed: bool,
        email: String,
        recovery_token: Zeroizing<String>,
    },
    /// The person saves it before it counts.
    NewKey {
        account_id: AccountId,
        kind: AccountKeyKind,
        key: Zeroizing<String>,
    },
}

/// One signup or recovery per Runtime. A request takes the setup out. The generation tells it whether
/// somebody discarded the setup while it ran.
#[derive(Default)]
pub(super) struct AccountSetupSlot {
    generation: u64,
    setup: Option<AccountSetup>,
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
        let _admission = self.teardown_admission.read().await;
        self.reject_request_during_pending_teardown(&request)?;
        self.ensure_open()?;
        match request {
            RuntimeRequest::PrepareSignup => Ok(self.prepare_signup()),
            request @ RuntimeRequest::CompleteSignup { .. } => {
                self.complete_signup(request, cancellation).await
            }
            RuntimeRequest::VerifyRecovery {
                server_url,
                email,
                code,
                insecure_transport_confirmed,
            } => {
                let email = normalize_email(&email);
                let token = self
                    .sessionless_http(&server_url, insecure_transport_confirmed)?
                    .verify_recovery(&email, code, cancellation)
                    .await?;
                let accepted = token.is_some();
                self.replace_account_setup(token.map(|recovery_token| AccountSetup::Recovery {
                    server_url,
                    insecure_transport_confirmed,
                    email,
                    recovery_token,
                }));
                Ok(RuntimeResponse::RecoveryCodeChecked { accepted })
            }
            RuntimeRequest::RecoverAccount {
                recovery_key,
                new_master_password,
            } => {
                self.recover_account(&recovery_key, &new_master_password, cancellation)
                    .await
            }
            RuntimeRequest::DiscardAccountSetup => {
                self.discard_account_setup();
                Ok(RuntimeResponse::AccountSetupDiscarded)
            }
            _ => unreachable!("only signup and recovery requests enter this module"),
        }
    }

    /// Lock, Wipe, close and leaving the page end here.
    pub(super) fn discard_account_setup(&self) {
        self.replace_account_setup(None);
    }

    #[cfg(test)]
    pub(super) fn holds_account_setup(&self) -> bool {
        self.account_setup_slot().setup.is_some()
    }

    pub(super) fn replace_account_setup(&self, setup: Option<AccountSetup>) {
        let mut slot = self.account_setup_slot();
        slot.generation += 1;
        slot.setup = setup;
    }

    pub(super) fn prepared_account_key(
        &self,
        account_id: &AccountId,
        kind: AccountKeyKind,
    ) -> Result<Zeroizing<String>, RuntimeError> {
        match &self.account_setup_slot().setup {
            Some(AccountSetup::NewKey {
                account_id: prepared_for,
                kind: prepared_kind,
                key,
            }) if prepared_for == account_id && *prepared_kind == kind => Ok(key.clone()),
            _ => Err(setup_missing()),
        }
    }

    fn account_setup_slot(&self) -> std::sync::MutexGuard<'_, AccountSetupSlot> {
        self.account_setup
            .lock()
            .expect("Account setup lock poisoned")
    }

    fn require_account_setup(&self, generation: u64) -> Result<(), RuntimeError> {
        if self.account_setup_slot().generation == generation {
            Ok(())
        } else {
            Err(setup_missing())
        }
    }

    pub(super) fn sessionless_http(
        &self,
        server_url: &str,
        insecure_transport_confirmed: bool,
    ) -> Result<AuthHttpClient<'_>, RuntimeError> {
        let config = self.auth_client_config.clone().ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::AuthenticationUnavailable,
                "authentication is not configured for this Runtime",
            )
        })?;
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
        self.replace_account_setup(Some(AccountSetup::Signup {
            secret_key,
            recovery_key,
        }));
        response
    }

    /// Takes the prepared keys out for good: whatever comes of this request, they are not used again.
    async fn complete_signup(
        &self,
        request: RuntimeRequest,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let RuntimeRequest::CompleteSignup {
            server_url,
            email,
            name,
            master_password,
            signup_verification_token,
            invitation_token,
            plan,
            organization_name,
            insecure_transport_confirmed,
        } = request
        else {
            unreachable!("the caller passes a signup")
        };
        let (generation, secret_key, recovery_key) = {
            let mut slot = self.account_setup_slot();
            let Some(AccountSetup::Signup {
                secret_key,
                recovery_key,
            }) = slot.setup.take()
            else {
                return Err(setup_missing());
            };
            (slot.generation, secret_key, recovery_key)
        };
        let http = self.sessionless_http(&server_url, insecure_transport_confirmed)?;
        let email = normalize_email(&email);
        let user_id = generate_uuid();
        let vault_id = generate_uuid();
        let credentials = AccountCredentials::create(&email, &master_password, &secret_key)?;
        let keys = NewAccountKeys::create(&user_id, &vault_id, &credentials.master_unlock_key)?;
        let mut request = SignupRequest {
            user_id: Some(user_id.clone()),
            vault_id: Some(vault_id),
            email: email.clone(),
            signup_verification_token: signup_verification_token.to_string(),
            invitation_token: invitation_token.map(|token| token.expose_for_delivery().to_owned()),
            name,
            plan: plan.map(|plan| SignupPlan::as_str(plan).to_owned()),
            organization_name,
            secret_key_hint: get_secret_key_hint(&secret_key),
            encrypted_master_key: credentials.seal_for_recovery(&recovery_key, &email)?,
            srp_salt: credentials.srp_salt,
            srp_verifier: credentials.srp_verifier,
            public_key: keys.public_key,
            encrypted_private_key: keys.encrypted_private_key,
            // The hint of either key is its first two segments.
            recovery_key_hint: get_secret_key_hint(&recovery_key),
            encrypted_vault_key: keys.encrypted_vault_key,
            kdf_params: kdf_params(&credentials.kdf_profile)?,
        };
        self.require_account_setup(generation)?;
        require_not_cancelled(&cancellation)?;
        let answer = http.sign_up(&request, cancellation.clone()).await;
        request.signup_verification_token.zeroize();
        request.invitation_token.zeroize();
        let verified = settle_submission(
            &http,
            answer?,
            SubmittedCredentials {
                user_id: &user_id,
                email: &email,
                master_password: &master_password,
                secret_key: &secret_key,
                kdf_profile: &credentials.kdf_profile,
            },
            cancellation,
        )
        .await?;
        let evidence = AuthenticationInstallationEvidence::new(
            secret_key.to_string(),
            insecure_transport_confirmed,
        );
        Ok(RuntimeResponse::SignupCompleted {
            account_id: self.open_account(generation, verified, evidence).await,
        })
    }

    async fn recover_account(
        &self,
        recovery_key: &str,
        new_master_password: &str,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let (generation, server_url, insecure_transport_confirmed, email, recovery_token) = {
            let mut slot = self.account_setup_slot();
            let Some(AccountSetup::Recovery {
                server_url,
                insecure_transport_confirmed,
                email,
                recovery_token,
            }) = slot.setup.take()
            else {
                return Err(setup_missing());
            };
            (
                slot.generation,
                server_url,
                insecure_transport_confirmed,
                email,
                recovery_token,
            )
        };
        let http = self.sessionless_http(&server_url, insecure_transport_confirmed)?;
        let opened = open_recovery(
            &http,
            &recovery_token,
            recovery_key,
            &email,
            cancellation.clone(),
        )
        .await;
        // Nothing was sent yet. A person who mistyped the Recovery Key or lost the connection tries
        // again with the same emailed code.
        if match &opened {
            Ok(opened) => opened.is_none(),
            Err(error) => matches!(
                error.code,
                RuntimeErrorCode::ConnectionRequired | RuntimeErrorCode::RetryableTransport
            ),
        } {
            let mut slot = self.account_setup_slot();
            if slot.generation == generation {
                slot.setup = Some(AccountSetup::Recovery {
                    server_url: server_url.clone(),
                    insecure_transport_confirmed,
                    email: email.clone(),
                    recovery_token: recovery_token.clone(),
                });
            }
        }
        let Some((mut data, mut old_master_unlock_key)) = opened? else {
            return Ok(RuntimeResponse::RecoveryKeyRejected);
        };

        let secret_key = Zeroizing::new(generate_secret_key());
        let credentials = AccountCredentials::create(&email, new_master_password, &secret_key)?;
        let mut request = ResetPasswordRequest {
            recovery_token: recovery_token.to_string(),
            encrypted_private_key: String::new(),
            encrypted_vault_keys: Vec::new(),
            encrypted_master_key: credentials.seal_for_recovery(recovery_key, &email)?,
            srp_salt: credentials.srp_salt,
            srp_verifier: credentials.srp_verifier,
            recovery_key_hint: get_secret_key_hint(recovery_key),
            secret_key_hint: Some(get_secret_key_hint(&secret_key)),
            kdf_params: kdf_params(&credentials.kdf_profile)?,
        };
        let mut submission = 1;
        let answer = loop {
            let keys = ResealedAccountKeys::create(
                &data.user_id,
                &data.encrypted_private_key,
                data.vault_keys
                    .iter()
                    .map(|vault| (&*vault.vault_id, &*vault.encrypted_vault_key)),
                &old_master_unlock_key,
                &credentials.master_unlock_key,
            )?;
            request.encrypted_private_key = keys.encrypted_private_key;
            request.encrypted_vault_keys = keys.encrypted_vault_keys;
            self.require_account_setup(generation)?;
            require_not_cancelled(&cancellation)?;
            let answer = http.reset_password(&request, cancellation.clone()).await;
            if submission == MAX_SUBMISSIONS || !answer.as_ref().is_ok_and(vault_keys_were_outdated)
            {
                break answer;
            }
            submission += 1;
            let Some(current) = open_recovery(
                &http,
                &recovery_token,
                recovery_key,
                &email,
                cancellation.clone(),
            )
            .await?
            else {
                return Ok(RuntimeResponse::RecoveryKeyRejected);
            };
            (data, old_master_unlock_key) = current;
        };
        request.recovery_token.zeroize();
        let verified = settle_submission(
            &http,
            answer?,
            SubmittedCredentials {
                user_id: &data.user_id,
                email: &email,
                master_password: new_master_password,
                secret_key: &secret_key,
                kdf_profile: &credentials.kdf_profile,
            },
            cancellation,
        )
        .await?;
        let mut evidence = AuthenticationInstallationEvidence::new(
            secret_key.to_string(),
            insecure_transport_confirmed,
        );
        evidence.replaced_master_unlock_key = Some(old_master_unlock_key);
        Ok(RuntimeResponse::AccountRecovered {
            account_id: self.open_account(generation, verified, evidence).await,
            secret_key: SecretString::from(secret_key.as_str()),
        })
    }

    /// `None` means that the Server has the new credentials and this Device could not open the Account
    /// with them. That is no failure of the signup or the recovery: the person can sign in.
    async fn open_account(
        &self,
        generation: u64,
        verified: Option<VerifiedAuthentication>,
        evidence: AuthenticationInstallationEvidence,
    ) -> Option<AccountId> {
        let verified = verified?;
        // Nothing opens after a Lock.
        self.require_account_setup(generation).ok()?;
        match self
            .install_verified_authentication(verified, evidence)
            .await
        {
            Ok(RuntimeResponse::SignedIn { account_id, .. }) => Some(account_id),
            _ => None,
        }
    }

    /// A Vault creation that waits to be sent carries its key under the old master unlock key. The
    /// Server would accept it, and nobody could ever open that Vault.
    pub(super) async fn reseal_waiting_vault_creations(
        &self,
        snapshot: ReplicaSnapshot,
        old_master_unlock_key: &MasterUnlockKey,
        new_master_unlock_key: &MasterUnlockKey,
        vaults_on_server: &HashSet<String>,
    ) -> Result<ReplicaSnapshot, RuntimeError> {
        let mutations: Vec<_> = snapshot
            .operations
            .iter()
            .filter(|operation| operation.kind == OperationKind::CreateVault)
            // The Server applied this one, and the recovery has sealed its key again.
            .filter(|operation| !vaults_on_server.contains(operation.vault_id()))
            .filter_map(|operation| {
                let replacement = resealed_vault_creation(operation, |encrypted_vault_key| {
                    reseal_owner_vault_key(
                        encrypted_vault_key,
                        operation.vault_id(),
                        &snapshot.user_id,
                        old_master_unlock_key,
                        new_master_unlock_key,
                    )
                    .map(|(resealed, _)| resealed)
                });
                // A key that the old credentials do not open was lost before this recovery.
                Some(PlanMutation::ReplaceVaultCreation {
                    operation_id: operation.operation_id.clone(),
                    replacement: replacement.ok()?,
                })
            })
            .collect();
        if mutations.is_empty() {
            return Ok(snapshot);
        }
        match self
            .replica
            .execute_recomputing(GuardedCommitPlan::new(
                snapshot.account_id,
                snapshot.incarnation,
                snapshot.revision,
                snapshot.lock_epoch,
                mutations,
            ))
            .await?
        {
            RecomputedPlanResult::Applied { snapshot } => Ok(snapshot),
            RecomputedPlanResult::Missing | RecomputedPlanResult::Fenced { .. } => Err(
                startup_invariant("Account changed while its waiting work was sealed again"),
            ),
        }
    }
}

/// The Account's keys, read right before they are sealed again, and the master unlock key that opens
/// them. `None` means that this Recovery Key does not.
async fn open_recovery(
    http: &AuthHttpClient<'_>,
    recovery_token: &str,
    recovery_key: &str,
    email: &str,
    cancellation: RequestCancellation,
) -> Result<
    Option<(
        crate::server_contract::RecoveryDataResponse,
        MasterUnlockKey,
    )>,
    RuntimeError,
> {
    if !validate_recovery_key(recovery_key) {
        return Ok(None);
    }
    let data = http.recovery_data(recovery_token, cancellation).await?;
    let opened = open_with_recovery_key(&data.encrypted_master_key, recovery_key, email)?;
    Ok(opened.map(|master_unlock_key| (data, master_unlock_key)))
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
        },
        cancellation,
    )
    .await;
    match (signed_in, answer) {
        (Ok(Some(verified)), _) if verified.user.id == submitted.user_id => Ok(Some(verified)),
        (_, SubmissionAnswer::Accepted) => Ok(None),
        (Ok(None), SubmissionAnswer::Refused(error)) => Err(error),
        (Ok(None), SubmissionAnswer::Unanswered) => Err(not_applied()),
        _ => Err(outcome_unknown()),
    }
}

/// The Server applied nothing, because the User's Vault keys changed since they were read.
pub(super) fn vault_keys_were_outdated(answer: &SubmissionAnswer) -> bool {
    matches!(answer, SubmissionAnswer::Refused(error)
        if error.team_page_problem.as_ref().is_some_and(|problem| problem.status == 409))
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

pub(super) fn kdf_params(profile: &KdfProfile) -> Result<KdfParamsRequest, RuntimeError> {
    let number = |value: u32| {
        i32::try_from(value).map_err(|_| startup_invariant("KDF profile is out of range"))
    };
    Ok(KdfParamsRequest {
        algorithm: profile.algorithm.clone(),
        iterations: number(profile.iterations)?,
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
