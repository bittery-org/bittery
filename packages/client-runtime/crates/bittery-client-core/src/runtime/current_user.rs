//! A closed, online-only foreground read of the Server-only fields of the signed-in User.
//!
//! Name, email, Team and Secret Key hint are local (`AccountStatus.display_identity`). This
//! read answers only what the Server alone holds, and never returns key material.
use super::foreground_server::{ForegroundServerErrors, ForegroundServerFlow};
use super::team_page::role;
use super::*;
use crate::{auth_http::TeamPageHttpRoute, protocol::CurrentUserData, server_contract};

const ERRORS: ForegroundServerErrors = ForegroundServerErrors {
    cancelled,
    authentication_required,
    unreachable: RuntimeErrorCode::ConnectionRequired,
};

impl Runtime {
    pub(super) async fn read_current_user(
        &self,
        account_id: AccountId,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let flow = ForegroundServerFlow::open(self, &account_id, &cancellation, ERRORS).await?;
        let user: server_contract::MeResponse = flow
            .read(TeamPageHttpRoute::User)
            .await?
            .ok_or_else(authentication_required)?;
        if user.id != flow.expected.user_id {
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
        flow.publish(RuntimeResponse::CurrentUser { user: result })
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
