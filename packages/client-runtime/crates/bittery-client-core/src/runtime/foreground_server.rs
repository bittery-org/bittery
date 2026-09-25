//! One closed, Account-scoped foreground request to the Server.
//!
//! It holds the Account's execution lock, registers as foreground work (so Lock, Account
//! removal and caller loss retire it), reads through the Account's own Session, and publishes
//! only while the Account is still the one it opened with.
use super::foreground_attachment_lifecycle::ForegroundAttachmentGuard;
use super::team_page::{Renewal, TeamReadLifetime};
use super::*;
use crate::{
    auth_http::{TeamPageHttpAnswer, TeamPageHttpRoute},
    platform_storage::CurrentSessionDocument,
};
use serde::de::DeserializeOwned;

/// The module-specific errors a flow reports, so each request keeps its own wording.
#[derive(Clone, Copy)]
pub(super) struct ForegroundServerErrors {
    pub(super) cancelled: fn() -> RuntimeError,
    pub(super) authentication_required: fn() -> RuntimeError,
}

pub(super) struct ForegroundServerFlow<'a> {
    pub(super) runtime: &'a Runtime,
    pub(super) expected: ReplicaSnapshot,
    pub(super) session: CurrentSessionDocument,
    pub(super) http: AuthHttpClient<'a>,
    pub(super) lifetime: TeamReadLifetime<'a>,
    errors: ForegroundServerErrors,
    foreground: ForegroundAttachmentGuard,
    // Declared last so the Account's execution lock is released after everything above.
    _execution: tokio::sync::OwnedMutexGuard<()>,
}

impl<'a> ForegroundServerFlow<'a> {
    pub(super) async fn open(
        runtime: &'a Runtime,
        account_id: &AccountId,
        cancellation: &'a RequestCancellation,
        errors: ForegroundServerErrors,
    ) -> Result<Self, RuntimeError> {
        let execution = runtime.account_execution_lock(account_id)?;
        let execution = tokio::select! {
            biased;
            () = cancellation.cancelled() => return Err((errors.cancelled)()),
            guard = execution.lock_owned() => guard,
        };
        let expected = runtime.require_snapshot(account_id)?;
        runtime.require_team_page_scope(&expected, cancellation)?;
        let foreground = runtime.foreground_attachments.register(
            account_id,
            &expected.incarnation,
            cancellation.clone(),
        )?;
        let metadata = runtime
            .platform_storage
            .load_account_metadata(account_id, &expected.incarnation)
            .await?
            .ok_or_else(errors.authentication_required)?;
        runtime.require_team_page_scope(&expected, cancellation)?;
        let session = runtime
            .effective_session(account_id, &expected.incarnation)
            .await?
            .ok_or_else(errors.authentication_required)?;
        let http = AuthHttpClient::new(
            &runtime.http_transport,
            &metadata.normalized_server_url,
            metadata.insecure_transport_confirmed,
            runtime
                .auth_client_config
                .clone()
                .ok_or_else(errors.authentication_required)?,
        )?;
        Ok(Self {
            runtime,
            expected,
            session,
            http,
            lifetime: TeamReadLifetime {
                cancellation,
                renewed: false,
            },
            errors,
            foreground,
            _execution: execution,
        })
    }

    /// An online-only read: an unreachable Server is `ConnectionRequired`.
    pub(super) async fn read<T: DeserializeOwned>(
        &mut self,
        route: TeamPageHttpRoute<'_>,
    ) -> Result<Option<T>, RuntimeError> {
        self.runtime
            .server_read(
                &self.http,
                &self.expected,
                &mut self.session,
                route,
                &mut self.lifetime,
            )
            .await
    }

    /// Settles one authenticated attempt under the shared single-renewal rule.
    pub(super) async fn settle_with_one_renewal<T>(
        &mut self,
        answer: TeamPageHttpAnswer<T>,
    ) -> Result<Renewal<T>, RuntimeError> {
        self.runtime
            .settle_with_one_renewal(
                &self.http,
                &self.expected,
                &mut self.session,
                &mut self.lifetime,
                answer,
            )
            .await
    }

    pub(super) async fn require_current(&self) -> Result<(), RuntimeError> {
        self.runtime
            .require_team_page_session(&self.expected, &self.session, self.lifetime.cancellation)
            .await
    }

    /// Publishes under the publication lock. A read (`control: false`) is also withheld while
    /// a policy verification is pending; a control result of an already-sent command is not.
    pub(super) async fn publish(
        &self,
        response: RuntimeResponse,
        control: bool,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.require_current().await?;
        let _publication = self
            .runtime
            .publication
            .lock()
            .expect("publication lock poisoned");
        self.runtime
            .require_team_page_scope(&self.expected, self.lifetime.cancellation)?;
        let publication = self
            .runtime
            .foreground_attachments
            .publication(&self.foreground);
        let admitted = if control {
            publication.begin_control_result()
        } else {
            publication.begin()
        };
        if !admitted {
            return Err((self.errors.cancelled)());
        }
        Ok(response)
    }
}
