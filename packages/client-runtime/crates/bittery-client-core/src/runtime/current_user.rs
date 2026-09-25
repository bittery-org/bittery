//! A closed, online-only foreground read of the Server-only fields of the signed-in User.
//!
//! Name, email, Team and Secret Key hint are local (`AccountStatus.display_identity`). This
//! read answers only what the Server alone holds, and never returns key material.
use super::team_page::{role, TeamReadLifetime};
use super::*;
use crate::{auth_http::TeamPageHttpRoute, protocol::CurrentUserData, server_contract};

impl Runtime {
    pub(super) async fn read_current_user(
        &self,
        account_id: AccountId,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let execution = self.account_execution_lock(&account_id)?;
        let _execution = tokio::select! {
            biased;
            () = cancellation.cancelled() => return Err(cancelled()),
            guard = execution.lock() => guard,
        };
        let expected = self.require_snapshot(&account_id)?;
        self.require_team_page_scope(&expected, &cancellation)?;
        let foreground = self.foreground_attachments.register(
            &account_id,
            &expected.incarnation,
            cancellation.clone(),
        )?;
        let metadata = self
            .platform_storage
            .load_account_metadata(&account_id, &expected.incarnation)
            .await?
            .ok_or_else(authentication_required)?;
        self.require_team_page_scope(&expected, &cancellation)?;
        let mut session = self
            .effective_session(&account_id, &expected.incarnation)
            .await?
            .ok_or_else(authentication_required)?;
        let http = AuthHttpClient::new(
            &self.http_transport,
            &metadata.normalized_server_url,
            metadata.insecure_transport_confirmed,
            self.auth_client_config
                .clone()
                .ok_or_else(authentication_required)?,
        )?;
        let mut lifetime = TeamReadLifetime {
            cancellation: &cancellation,
            renewed: false,
        };
        let user: server_contract::MeResponse = self
            .server_read(
                &http,
                &expected,
                &mut session,
                TeamPageHttpRoute::User,
                &mut lifetime,
            )
            .await?
            .ok_or_else(authentication_required)?;
        if user.id != expected.user_id {
            return Err(RuntimeError::new(
                RuntimeErrorCode::AuthenticationUnavailable,
                "Current User read returned another User",
            ));
        }
        // Map only what callers need; `encryptedPrivateKey` and `publicKey` stay behind.
        let result = CurrentUserData {
            role: role(user.role),
            has_recovery_key: user.has_recovery_key,
        };
        self.require_team_page_session(&expected, &session, &cancellation)
            .await?;
        let _publication = self.publication.lock().expect("publication lock poisoned");
        self.require_team_page_scope(&expected, &cancellation)?;
        if !self.foreground_attachments.publication(&foreground).begin() {
            return Err(cancelled());
        }
        Ok(RuntimeResponse::CurrentUser { user: result })
    }
}

fn cancelled() -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::Cancelled, "Current User read cancelled")
}

fn authentication_required() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationRequired,
        "Current User read requires an unlocked Account and Session",
    )
}
