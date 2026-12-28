//! Turning Travel mode on and off. What the Server says afterwards counts, and is stored here at once.
use super::changes::AccountScope;
use super::foreground_server::ForegroundServerFlow;
use super::*;
use crate::{
    auth_http::Failure,
    replica::{OperationKind, TravelPolicy},
    TravelModeCommandResult,
};

const UNREACHABLE: RuntimeErrorCode = RuntimeErrorCode::RetryableTransport;

impl Runtime {
    /// Everything else goes from every Device, also what somebody shares later.
    pub(super) async fn enable_travel_mode(
        &self,
        account_id: AccountId,
        mut staying_vault_ids: Vec<String>,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_open()?;
        // The Server takes every Vault along that is created during a journey, chosen or not. So all new ones
        // are created before it begins.
        // Another tab may have stored one, or locked, and this request can be part of what ends with that.
        let _ended = self.follow_other_tabs(&account_id).await?;
        let has_new_vaults = || {
            let state = self.require_snapshot(&account_id)?;
            Ok::<_, RuntimeError>(state.has_vaults_only_here())
        };
        if has_new_vaults()? {
            let creates_a_vault = |work: &OperationRecord| work.kind == OperationKind::CreateVault;
            let created = ForegroundServerFlow::open_after(
                self,
                &account_id,
                creates_a_vault,
                &cancellation,
                UNREACHABLE,
            );
            let created = created.await.map(|_| ());
            if has_new_vaults()? {
                return Err(RuntimeError::new(
                    RuntimeErrorCode::VaultNotCreated,
                    "a new Vault is not at the Server",
                ));
            }
            created?;
        }
        // Nothing else holds it up, also not a refresh that takes its time.
        let flow =
            ForegroundServerFlow::open(self, &account_id, &cancellation, UNREACHABLE).await?;
        staying_vault_ids.retain(|vault_id| flow.expected.vaults.contains_key(vault_id));
        let wanted = TravelPolicy::Only(staying_vault_ids.iter().cloned().collect());
        let selection = crate::server_contract::EnableTravelModeRequest { staying_vault_ids };
        let token = flow.token().await?;
        let answer = flow
            .http
            .enable_travel_mode(&token, &selection, cancellation.clone())
            .await;
        self.finish_travel_command(flow, answer, |policy| *policy == wanted)
            .await
    }

    pub(super) async fn disable_travel_mode(
        &self,
        account_id: AccountId,
        master_password: crate::SecretString,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_open()?;
        let flow =
            ForegroundServerFlow::open(self, &account_id, &cancellation, UNREACHABLE).await?;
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
                // The request that turns it off names the Session.
                session: None,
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
        self.finish_travel_command(flow, answer, |policy| *policy == TravelPolicy::Off)
            .await
    }

    /// A setting is sent once. When its answer is missing or makes no sense, only the current policy
    /// says what became of it.
    async fn finish_travel_command(
        &self,
        flow: ForegroundServerFlow<'_>,
        answer: Result<crate::server_contract::TravelModeResponse, RuntimeError>,
        is_what_was_asked: impl FnOnce(&TravelPolicy) -> bool,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let account_id = flow.expected.account_id.clone();
        let policy = match answer {
            Ok(answer) => Ok(answer.into()),
            Err(error) if error.code == RuntimeErrorCode::RetryableTransport => {
                current_policy(&flow).await
            }
            Err(error) => Err(error),
        };
        let result = match policy {
            Ok(policy) => {
                self.apply_travel_policy(&AccountScope::from(&flow.expected), &policy)
                    .await?;
                if is_what_was_asked(&policy) {
                    TravelModeCommandResult::Confirmed
                } else {
                    TravelModeCommandResult::RetryRequired
                }
            }
            Err(error) if error.code == RuntimeErrorCode::RetryableTransport => {
                // The setting may have arrived. The next refresh reads the policy again.
                self.require_authority_refresh(&account_id).await?;
                TravelModeCommandResult::Uncertain
            }
            Err(error) => return Err(error),
        };
        Ok(RuntimeResponse::TravelMode { account_id, result })
    }
}

async fn current_policy(flow: &ForegroundServerFlow<'_>) -> Result<TravelPolicy, RuntimeError> {
    let mut token = flow.token().await?;
    loop {
        let answer = flow
            .http
            .get_travel_mode(&token, flow.cancellation.clone())
            .await;
        match answer {
            Ok(answer) => return Ok(answer.into()),
            Err(Failure::Refused { status: 401, .. }) => {
                token = flow.newer_token(&token, None).await?;
            }
            Err(failure) => return Err(failure.into()),
        }
    }
}
