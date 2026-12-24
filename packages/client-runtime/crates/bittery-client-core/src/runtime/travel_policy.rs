//! The Travel policy: read it from the Server, and store it together with what it hides.
use super::changes::AccountScope;
use super::worker::Link;
use super::*;
use crate::{
    auth_http::Failure, authentication_installation::prepare_verified_travel_policy,
    platform_storage::VerifiedTravelModePolicy,
};

impl Runtime {
    /// Fails without a readable answer. The previous policy stays in force then.
    pub(super) async fn read_travel_policy(
        &self,
        link: &Link<'_>,
    ) -> Result<VerifiedTravelModePolicy, Failure> {
        let token = self.token(link).await?;
        let answer = link
            .http
            .get_travel_mode(&token, link.cancellation.clone())
            .await?;
        prepare_verified_travel_policy(&answer, self.now()).map_err(|_| Failure::NoAnswer)
    }

    /// Stores a policy that the Server just named to the person who asked for it. When this returns,
    /// nothing of a hidden Vault is open any more. So the caller is no transfer itself.
    pub(super) async fn apply_travel_policy(
        &self,
        scope: &AccountScope,
        policy: &VerifiedTravelModePolicy,
    ) -> Result<Arc<AccountState>, RuntimeError> {
        let (stored, ended) = self
            .change_and_end(scope, |state| {
                state.apply_travel_policy(policy.clone());
                Ok(())
            })
            .await;
        stored?;
        ended.gone().await;
        self.wake_workers();
        self.require_snapshot(&scope.account_id)
    }
}
