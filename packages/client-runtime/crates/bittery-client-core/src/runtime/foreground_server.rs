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
use std::{future::Future, pin::Pin};

/// One attempt's pending answer, borrowing the attempt, the client and the Session token.
/// `Send` wherever the host executor is (the Web executor is single-threaded).
#[cfg(not(target_arch = "wasm32"))]
pub(super) type AttemptFuture<'s, T> =
    Pin<Box<dyn Future<Output = Result<TeamPageHttpAnswer<T>, RuntimeError>> + Send + 's>>;
#[cfg(target_arch = "wasm32")]
pub(super) type AttemptFuture<'s, T> =
    Pin<Box<dyn Future<Output = Result<TeamPageHttpAnswer<T>, RuntimeError>> + 's>>;

/// One authenticated Server command a flow may send again after a single renewal: a 401
/// answer must mean the Server applied nothing.
pub(super) trait ServerCommandAttempt: Sync {
    type Output: Send;
    /// Whether an answer still counts when the app was locked meanwhile. Only for a command whose
    /// answer carries nothing secret and whose effect the person must not be misled about.
    fn reports_after_lock(&self) -> bool {
        false
    }
    fn attempt<'s>(
        &'s self,
        http: &'s AuthHttpClient<'s>,
        token: &'s str,
        cancellation: RequestCancellation,
    ) -> AttemptFuture<'s, Self::Output>;
}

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

    /// Sends one command under the shared single-renewal rule. The Account and caller are
    /// checked before every attempt and again once its answer arrives, so a held answer - even
    /// a failure - from a retired Account or caller is never reported.
    pub(super) async fn send_with_one_renewal<C: ServerCommandAttempt>(
        &mut self,
        command: &C,
    ) -> Result<Option<C::Output>, RuntimeError> {
        loop {
            self.require_current().await?;
            let answer = command
                .attempt(
                    &self.http,
                    self.session.token.as_ref(),
                    self.lifetime.cancellation.clone(),
                )
                .await;
            if command.reports_after_lock() {
                match answer {
                    Ok(TeamPageHttpAnswer::Present(value)) => return Ok(Some(value)),
                    Ok(TeamPageHttpAnswer::Absent) => return Ok(None),
                    _ => {}
                }
            }
            self.require_current().await?;
            match self.settle_with_one_renewal(answer?).await? {
                Renewal::Settled(value) => return Ok(value),
                Renewal::Renewed => {}
            }
        }
    }

    /// Installs what a command changed. If that fails, the Sync event of the change does it later.
    pub(super) async fn refresh_authority(&mut self) {
        let _ = self
            .runtime
            .run_bootstrap(
                &self.expected.account_id,
                &self.http,
                self.session.clone(),
                self.lifetime.cancellation.clone(),
            )
            .await;
        // The refresh may have renewed the Session.
        if let Ok(Some(current)) = self
            .runtime
            .effective_session(&self.expected.account_id, &self.expected.incarnation)
            .await
        {
            self.session = current;
        }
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
