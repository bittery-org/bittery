//! The Travel policy: read it from the Server, and store it together with what it hides.
use super::changes::AccountScope;
use super::worker::Link;
use super::*;
use crate::{auth_http::Failure, platform_storage::CurrentSessionDocument, replica::TravelPolicy};

impl Runtime {
    /// Fails without a readable answer. The previous policy stays in force then.
    pub(super) async fn read_travel_policy(
        &self,
        link: &Link<'_>,
    ) -> Result<TravelPolicy, Failure> {
        let token = self.token(link).await?;
        let answer = link.http.get_travel_mode(&token, link.cancellation.clone());
        Ok(answer.await?.into())
    }

    /// The same without a worker, with a Session that may be over.
    pub(super) async fn ask_for_travel_policy(
        &self,
        session: &CurrentSessionDocument,
    ) -> Result<TravelPolicy, Failure> {
        let metadata = self
            .platform_storage
            .load_account_metadata(&session.account_id, &session.incarnation)
            .await?
            .ok_or_else(super::local_access::sign_in_required)?;
        let http = self.sessionless_http(
            &metadata.normalized_server_url,
            metadata.insecure_transport_confirmed,
        )?;
        let answer = http.get_travel_mode(&session.token, RequestCancellation::new());
        Ok(answer.await?.into())
    }

    /// Stores a policy that the Server just named to the person who asked for it. When this returns,
    /// nothing of another Vault is open any more. So the caller is no transfer itself.
    pub(super) async fn apply_travel_policy(
        &self,
        scope: &AccountScope,
        policy: &TravelPolicy,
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
