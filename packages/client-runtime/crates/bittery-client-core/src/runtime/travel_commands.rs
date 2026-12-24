//! Foreground Travel settings reuse the Account execution and verified-policy owners.
use super::changes::AccountScope;
use super::foreground_server::{ForegroundServerErrors, ForegroundServerFlow};
use super::*;
use crate::{
    auth_http::Failure, authentication_installation::prepare_verified_travel_policy,
    platform_storage::VerifiedTravelModePolicy, TravelModeCommandResult, TravelModeEnforcement,
    TravelModePolicy,
};

const ERRORS: ForegroundServerErrors = ForegroundServerErrors {
    cancelled,
    authentication_required: session_required,
    unreachable: RuntimeErrorCode::RetryableTransport,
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

pub(super) fn travel_enforcement(state: &AccountState) -> TravelModeEnforcement {
    match &state.travel_policy {
        None => TravelModeEnforcement::Unverified,
        Some(policy) if !policy.enabled && state.needs_refresh => TravelModeEnforcement::Refreshing,
        Some(_) => TravelModeEnforcement::Ready,
    }
}

impl Runtime {
    pub(super) async fn refresh_travel_mode(
        &self,
        account_id: AccountId,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let flow = ForegroundServerFlow::open(self, &account_id, &cancellation, ERRORS).await?;
        let policy = current_policy(&flow).await;
        self.finish_travel_command(flow, policy, |_| true).await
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
        let flow = ForegroundServerFlow::open(self, &account_id, &cancellation, ERRORS).await?;
        let is_enabled = flow
            .expected
            .travel_policy
            .as_ref()
            .is_some_and(|policy| policy.enabled);
        if action == TravelSelectionAction::Save && is_enabled {
            return Err(denied(
                "Travel Vault selection can be saved only while Travel mode is disabled",
            ));
        }
        for vault_id in &hidden_vault_ids {
            if flow.expected.vault(vault_id).is_none() {
                return Err(denied("Only a visible Vault can be hidden"));
            }
            flow.expected.require_vault_accepting_work(vault_id)?;
        }
        let selection = crate::server_contract::HiddenVaultsRequest {
            hidden_vault_ids: hidden_vault_ids.clone(),
        };
        let token = flow.token().await?;
        let answer = match action {
            TravelSelectionAction::Save => {
                flow.http
                    .set_travel_mode_hidden_vaults(&token, &selection, cancellation.clone())
                    .await
            }
            TravelSelectionAction::Enable => {
                flow.http
                    .enable_travel_mode(&token, &selection, cancellation.clone())
                    .await
            }
        };
        let policy = settled_policy(&flow, answer).await;
        self.finish_travel_command(flow, policy, |policy| {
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
        let flow = ForegroundServerFlow::open(self, &account_id, &cancellation, ERRORS).await?;
        let quick = self
            .platform_storage
            .load_quick_unlock(&account_id, &flow.expected.incarnation)
            .await?
            .ok_or_else(|| {
                RuntimeError::new(
                    RuntimeErrorCode::CredentialUnavailable,
                    "Travel disable requires existing local password-proof credentials",
                )
            })?;
        let proof = crate::authentication::prepare_password_proof(
            &flow.http,
            crate::authentication::AuthenticationInput {
                email: &flow.metadata.email,
                master_password: &master_password,
                secret_key: &quick.secret_key,
                pinned_kdf_profile: Some(&flow.metadata.pinned_kdf_profile),
            },
            cancellation.clone(),
        )
        .await?;
        drop(quick);
        drop(master_password);
        // Nothing of the proof stays here once the request has it.
        let token = flow.token().await?;
        let request = flow.http.disable_travel_mode(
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
        let policy = settled_policy(&flow, answer).await;
        self.finish_travel_command(flow, policy, |policy| !policy.enabled)
            .await
    }

    /// Answers only when no host holds anything of a hidden Vault any more.
    async fn finish_travel_command(
        &self,
        flow: ForegroundServerFlow<'_>,
        policy: Result<VerifiedTravelModePolicy, RuntimeError>,
        is_what_was_asked: impl FnOnce(&VerifiedTravelModePolicy) -> bool,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let account_id = flow.expected.account_id.clone();
        flow.require_current()?;
        let result = match policy {
            Ok(policy) => {
                let state = self
                    .apply_travel_policy(&AccountScope::from(&flow.expected), &policy)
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
                    last_verified_policy: flow
                        .expected
                        .travel_policy
                        .as_ref()
                        .map(policy_projection),
                }
            }
            Err(error) => return Err(error),
        };
        drop(flow);
        self.foreground_attachments
            .ended_work_is_gone(&account_id)
            .await;
        Ok(RuntimeResponse::TravelMode { account_id, result })
    }
}

/// A setting is sent once. When its answer is missing or makes no sense, only the current policy says
/// what became of it.
async fn settled_policy(
    flow: &ForegroundServerFlow<'_>,
    answer: Result<crate::server_contract::TravelModeResponse, RuntimeError>,
) -> Result<VerifiedTravelModePolicy, RuntimeError> {
    match answer {
        Ok(answer) => match prepare_verified_travel_policy(&answer, flow.runtime.now()) {
            Ok(policy) => Ok(policy),
            Err(_) => current_policy(flow).await,
        },
        Err(error) if error.code == RuntimeErrorCode::RetryableTransport => {
            current_policy(flow).await
        }
        Err(error) => Err(error),
    }
}

async fn current_policy(
    flow: &ForegroundServerFlow<'_>,
) -> Result<VerifiedTravelModePolicy, RuntimeError> {
    let mut token = flow.token().await?;
    loop {
        let answer = flow
            .http
            .get_travel_mode(&token, flow.cancellation.clone())
            .await;
        flow.require_current()?;
        match answer {
            Ok(answer) => return prepare_verified_travel_policy(&answer, flow.runtime.now()),
            Err(Failure::Refused { status: 401, .. }) => {
                token = flow.newer_token(&token, None).await?;
            }
            Err(failure) => return Err(failure.into()),
        }
    }
}

fn cancelled() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::Cancelled,
        "Travel settings were cancelled",
    )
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
