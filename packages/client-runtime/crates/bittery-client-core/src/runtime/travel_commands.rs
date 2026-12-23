//! Foreground Travel settings reuse the Account execution and verified-policy owners.
use super::changes::AccountScope;
use super::*;
use crate::{
    platform_storage::VerifiedTravelModePolicy, TravelModeCommandResult, TravelModeEnforcement,
    TravelModePolicy,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TravelSelectionAction {
    Save,
    Enable,
}

pub(super) fn policy_projection(policy: &VerifiedTravelModePolicy) -> TravelModePolicy {
    TravelModePolicy {
        enabled: policy.enabled,
        hidden_vault_ids: policy.hidden_vault_ids.clone(),
        server_enabled_at_ms: policy.server_enabled_at_ms.map(|value| value.to_string()),
        server_updated_at_ms: policy.server_updated_at_ms.map(|value| value.to_string()),
        verified_at_ms: policy.verified_at_ms.map(|value| value.to_string()),
    }
}

/// What one Travel command needs from this Device.
struct TravelCommand<'a> {
    state: Arc<AccountState>,
    session: crate::platform_storage::CurrentSessionDocument,
    http: AuthHttpClient<'a>,
    metadata: crate::platform_storage::AccountMetadataDocument,
}

pub(super) fn travel_enforcement(state: &AccountState) -> TravelModeEnforcement {
    match &state.travel_policy {
        None => TravelModeEnforcement::Unverified,
        Some(policy) if !policy.enabled && state.needs_refresh => TravelModeEnforcement::Refreshing,
        Some(_) => TravelModeEnforcement::Ready,
    }
}

impl Runtime {
    /// The caller holds Account execution.
    async fn begin_travel_command(
        &self,
        account_id: &AccountId,
    ) -> Result<TravelCommand<'_>, RuntimeError> {
        let (state, _) = self.require_accepting_account(account_id)?;
        let metadata = self
            .platform_storage
            .load_account_metadata(account_id, &state.incarnation)
            .await?
            .ok_or_else(session_required)?;
        let session = self
            .effective_session(account_id, &state.incarnation)
            .await?
            .ok_or_else(session_required)?;
        let http = AuthHttpClient::new(
            &self.http_transport,
            &metadata.normalized_server_url,
            metadata.insecure_transport_confirmed,
            self.auth_client_config
                .clone()
                .ok_or_else(session_required)?,
        )?;
        Ok(TravelCommand {
            state,
            session,
            http,
            metadata,
        })
    }

    pub(super) async fn refresh_travel_mode(
        &self,
        account_id: AccountId,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_open()?;
        let execution = self.account_execution_lock(&account_id)?;
        let execution = execution.lock().await;
        let mut command = self.begin_travel_command(&account_id).await?;
        let mut renewal = outcome::OutcomeResolutionAuthBudget::default();
        let policy = self
            .read_travel_policy(
                &account_id,
                &command.http,
                &mut command.session,
                cancellation,
                &mut renewal,
            )
            .await;
        self.finish_travel_command(command, execution, policy, |_| true)
            .await
    }

    pub(super) async fn change_travel_mode_selection(
        &self,
        account_id: AccountId,
        hidden_vault_ids: Vec<String>,
        action: TravelSelectionAction,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_open()?;
        crate::platform_storage::validate_travel_hidden_vault_ids(&hidden_vault_ids)
            .map_err(|_| denied("Travel Vault selection is invalid"))?;
        if action == TravelSelectionAction::Enable && hidden_vault_ids.is_empty() {
            return Err(denied("Enabling Travel mode requires a selected Vault"));
        }
        let execution = self.account_execution_lock(&account_id)?;
        let execution = execution.lock().await;
        let mut command = self.begin_travel_command(&account_id).await?;
        let is_enabled = command
            .state
            .travel_policy
            .as_ref()
            .is_some_and(|policy| policy.enabled);
        if action == TravelSelectionAction::Save && is_enabled {
            return Err(denied(
                "Travel Vault selection can be saved only while Travel mode is disabled",
            ));
        }
        for vault_id in &hidden_vault_ids {
            if command.state.vault(vault_id).is_none() {
                return Err(denied("Only a visible Vault can be hidden"));
            }
            command.state.require_vault_accepting_work(vault_id)?;
        }
        let selection = crate::server_contract::HiddenVaultsRequest {
            hidden_vault_ids: hidden_vault_ids.clone(),
        };
        let token = command.session.token.clone();
        let answer = match action {
            TravelSelectionAction::Save => {
                command
                    .http
                    .set_travel_mode_hidden_vaults(&token, &selection, cancellation.clone())
                    .await
            }
            TravelSelectionAction::Enable => {
                command
                    .http
                    .enable_travel_mode(&token, &selection, cancellation.clone())
                    .await
            }
        };
        let policy = self
            .settle_travel_answer(&mut command, answer, cancellation)
            .await;
        self.finish_travel_command(command, execution, policy, |policy| {
            policy.enabled == (action == TravelSelectionAction::Enable)
                && policy.hidden_vault_ids.len() == hidden_vault_ids.len()
                && hidden_vault_ids
                    .iter()
                    .all(|id| policy.hidden_vault_ids.contains(id))
        })
        .await
    }

    pub(super) async fn disable_travel_mode(
        &self,
        account_id: AccountId,
        master_password: crate::SecretString,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_open()?;
        let execution = self.account_execution_lock(&account_id)?;
        let execution = execution.lock().await;
        let mut command = self.begin_travel_command(&account_id).await?;
        let quick = self
            .platform_storage
            .load_quick_unlock(&account_id, &command.state.incarnation)
            .await?
            .ok_or_else(|| {
                RuntimeError::new(
                    RuntimeErrorCode::CredentialUnavailable,
                    "Travel disable requires existing local password-proof credentials",
                )
            })?;
        let proof = crate::authentication::prepare_password_proof(
            &command.http,
            crate::authentication::AuthenticationInput {
                email: &command.metadata.email,
                master_password: &master_password,
                secret_key: &quick.secret_key,
                pinned_kdf_profile: Some(&command.metadata.pinned_kdf_profile),
            },
            cancellation.clone(),
        )
        .await?;
        drop(quick);
        drop(master_password);
        // Nothing of the proof stays here once the request has it.
        let token = command.session.token.clone();
        let request = command.http.disable_travel_mode(
            &token,
            crate::server_contract::DisableTravelModeRequest {
                attempt_id: proof.attempt_id.clone(),
                client_public_key: proof.client_public_key.clone(),
                client_proof: proof.client_proof().to_owned(),
            },
            cancellation.clone(),
        );
        drop(proof);
        let answer = request.await;
        let policy = self
            .settle_travel_answer(&mut command, answer, cancellation)
            .await;
        self.finish_travel_command(command, execution, policy, |policy| !policy.enabled)
            .await
    }

    /// A setting is sent once. When its answer is missing or makes no sense, only the current policy
    /// says what became of it.
    async fn settle_travel_answer(
        &self,
        command: &mut TravelCommand<'_>,
        answer: Result<crate::server_contract::TravelModeResponse, RuntimeError>,
        cancellation: RequestCancellation,
    ) -> Result<VerifiedTravelModePolicy, RuntimeError> {
        let now_ms = self.clock.now_ms()?;
        let policy = match answer {
            Ok(answer) => {
                crate::authentication_installation::prepare_verified_travel_policy(&answer, now_ms)
                    .ok()
            }
            Err(error) if error.code == RuntimeErrorCode::RetryableTransport => None,
            Err(error) => return Err(error),
        };
        match policy {
            Some(policy) => Ok(policy),
            None => {
                self.read_travel_policy(
                    &command.state.account_id,
                    &command.http,
                    &mut command.session,
                    cancellation,
                    &mut outcome::OutcomeResolutionAuthBudget::default(),
                )
                .await
            }
        }
    }

    /// Answers only when no host holds anything of a hidden Vault any more.
    async fn finish_travel_command(
        &self,
        command: TravelCommand<'_>,
        execution: tokio::sync::MutexGuard<'_, ()>,
        policy: Result<VerifiedTravelModePolicy, RuntimeError>,
        is_what_was_asked: impl FnOnce(&VerifiedTravelModePolicy) -> bool,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let account_id = command.state.account_id.clone();
        let result = match policy {
            Ok(policy) => {
                let state = self
                    .apply_travel_policy(&AccountScope::from(&command.state), &policy)
                    .await?;
                if is_what_was_asked(&policy) {
                    TravelModeCommandResult::Confirmed {
                        policy: policy_projection(&policy),
                        enforcement: travel_enforcement(&state),
                    }
                } else {
                    TravelModeCommandResult::RetryRequired {
                        policy: policy_projection(&policy),
                    }
                }
            }
            Err(error) if error.code == RuntimeErrorCode::RetryableTransport => {
                // The setting may have arrived. The next refresh reads the policy again.
                self.require_authority_refresh(&account_id).await?;
                TravelModeCommandResult::Uncertain {
                    last_verified_policy: command
                        .state
                        .travel_policy
                        .as_ref()
                        .map(policy_projection),
                }
            }
            Err(error) => return Err(error),
        };
        drop(execution);
        self.foreground_attachments
            .ended_work_is_gone(&account_id)
            .await;
        Ok(RuntimeResponse::TravelMode { account_id, result })
    }
}

fn session_required() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationRequired,
        "Travel settings require the unlocked Account and a Session",
    )
}

fn denied(message: &'static str) -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::AccessDenied, message)
}
