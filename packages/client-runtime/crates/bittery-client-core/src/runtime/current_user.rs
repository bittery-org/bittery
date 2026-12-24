//! The page of an Account: what only the Server knows about the signed-in User, their name, and whether
//! they still have their Emergency Kit. All of it needs a connection.
//!
//! Name, email, Team and Secret Key hint are local (`AccountStatus.display_identity`). This
//! read answers only what the Server alone holds, and never returns key material.
use super::foreground_server::{
    AttemptFuture, ForegroundServerErrors, ForegroundServerFlow, ServerCommandAttempt,
};
use super::team_page::role;
use super::*;
use crate::{
    auth_http::{AccountPageCommand, TeamPageHttpRoute},
    protocol::CurrentUserData,
    server_contract,
};

const ERRORS: ForegroundServerErrors = ForegroundServerErrors {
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
            password_changed_at: user.password_changed_at,
            recovery_key_created_at: user.recovery_key_created_at,
            kit_checked_at: user.kit_checked_at,
        };
        // It may have been changed on another device.
        self.take_over_name(&flow, &user.name).await?;
        Ok(RuntimeResponse::CurrentUser { user: result })
    }

    pub(super) async fn change_name(
        &self,
        account_id: AccountId,
        name: &str,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let name = name.trim();
        if !(1..=100).contains(&name.chars().count()) || name.chars().any(char::is_control) {
            return Err(RuntimeError::new(
                RuntimeErrorCode::InvariantViolation,
                "a name has 1 to 100 characters and no control characters",
            ));
        }
        let flow = ForegroundServerFlow::open(self, &account_id, &cancellation, ERRORS).await?;
        flow.send(&AccountPageCommand::ChangeName(name)).await?;
        self.take_over_name(&flow, name).await?;
        Ok(RuntimeResponse::NameChanged)
    }

    async fn take_over_name(
        &self,
        flow: &ForegroundServerFlow<'_>,
        name: &str,
    ) -> Result<(), RuntimeError> {
        if name.is_empty() || flow.metadata.name == name {
            return Ok(());
        }
        let account_id = &flow.expected.account_id;
        let _sign_in = self.sign_in_of(account_id).await?;
        let storage = &self.platform_storage;
        let metadata = storage.load_account_metadata(account_id, &flow.expected.incarnation);
        // Somebody may have signed out or in again meanwhile.
        let Some(mut metadata) = metadata.await? else {
            return Ok(());
        };
        metadata.name = name.to_owned();
        storage.store_account_metadata(&metadata).await?;
        self.access().account(account_id).identity = Some(account_presentation(&metadata));
        self.publish_change();
        Ok(())
    }

    /// Core compares, so nothing about the Secret Key leaves this Device.
    pub(super) async fn check_emergency_kit(
        &self,
        account_id: AccountId,
        last_characters: &str,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let flow = ForegroundServerFlow::open(self, &account_id, &cancellation, ERRORS).await?;
        let quick_unlock = self
            .platform_storage
            .load_quick_unlock(&account_id, &flow.expected.incarnation);
        let quick_unlock = quick_unlock.await?.ok_or_else(authentication_required)?;
        let typed = Zeroizing::new(last_characters.trim().to_uppercase());
        let is_right = quick_unlock.secret_key.rsplit('-').next() == Some(typed.as_str());
        if is_right {
            flow.send(&AccountPageCommand::RecordKitCheck).await?;
        }
        Ok(RuntimeResponse::EmergencyKitChecked { is_right })
    }
}

impl ServerCommandAttempt for AccountPageCommand<'_> {
    type Output = ();
    fn attempt<'s>(
        &'s self,
        http: &'s AuthHttpClient<'s>,
        token: &'s str,
        cancellation: RequestCancellation,
    ) -> AttemptFuture<'s, Self::Output> {
        Box::pin(http.account_page_command(token, *self, cancellation))
    }
}

fn authentication_required() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationRequired,
        "Current User read requires an unlocked Account and Session",
    )
}
