//! The Travel policy: read it from the Server, and store it together with what it hides.
use super::changes::AccountScope;
use super::outcome::OutcomeResolutionAuthBudget;
use super::*;
use crate::{
    authentication_installation::prepare_verified_travel_policy,
    platform_storage::{CurrentSessionDocument, VerifiedTravelModePolicy},
};

const POLICY_READ_TIMEOUT_MS: u64 = 15_000;

impl Runtime {
    /// Fails without a readable answer. The previous policy stays in force then.
    pub(super) async fn read_travel_policy(
        &self,
        account_id: &AccountId,
        http: &AuthHttpClient<'_>,
        session: &mut CurrentSessionDocument,
        cancellation: RequestCancellation,
        renewal: &mut OutcomeResolutionAuthBudget,
    ) -> Result<VerifiedTravelModePolicy, RuntimeError> {
        let attempt = RequestCancellation::new();
        let read = async {
            loop {
                match http.get_travel_mode(&session.token, attempt.clone()).await {
                    Ok(answer) => {
                        return prepare_verified_travel_policy(&answer, self.clock.now_ms()?);
                    }
                    Err(error)
                        if error.code == RuntimeErrorCode::AuthenticationRequired
                            && renewal.consume_renewal() =>
                    {
                        *session = self
                            .renew_session(account_id, session, http, attempt.clone())
                            .await?;
                    }
                    Err(error) => return Err(error),
                }
            }
        };
        let policy = tokio::select! {
            biased;
            () = cancellation.cancelled() => Err(RuntimeError::new(
                RuntimeErrorCode::Cancelled, "reading the Travel policy was cancelled")),
            policy = read => policy,
            () = self.device_timer.sleep_ms(POLICY_READ_TIMEOUT_MS) => Err(RuntimeError::new(
                RuntimeErrorCode::RetryableTransport, "reading the Travel policy took too long")),
        };
        attempt.cancel();
        policy
    }

    /// Stores a policy that the Server just named. The caller holds Account execution.
    pub(super) async fn apply_travel_policy(
        &self,
        scope: &AccountScope,
        policy: &VerifiedTravelModePolicy,
    ) -> Result<Arc<AccountState>, RuntimeError> {
        self.change_account(scope, |state| {
            state.apply_travel_policy(policy.clone());
            Ok(())
        })
        .await?;
        let state = self.require_snapshot(&scope.account_id)?;
        if state.needs_refresh {
            self.live_sync_wake.notify_waiters();
        }
        Ok(state)
    }
}
