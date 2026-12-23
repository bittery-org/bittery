//! One closed, Account-scoped foreground request to the Server.
//!
//! It holds no lock, so nothing waits for it. It registers as foreground work (so Lock, Account
//! removal and caller loss end it), asks for the current Session before every request, and publishes
//! only while the Account is still the one it opened with.
use super::foreground_attachment_lifecycle::ForegroundAttachmentGuard;
use super::team_page::TeamPageListKind;
use super::*;
use crate::{
    auth_http::{TeamPageHttpAnswer, TeamPageHttpPage, TeamPageHttpRoute},
    platform_storage::{AccountMetadataDocument, CurrentSessionDocument},
    protocol::TeamPageProblem,
    SecretString,
};
use serde::de::DeserializeOwned;
use std::{collections::HashSet, future::Future, pin::Pin};

const MAX_LIST_PAGES: usize = 64;
const MAX_LIST_ITEMS: usize = 5_000;

/// One attempt's pending answer, borrowing the attempt, the client and the Session token.
/// `Send` wherever the host executor is (the Web executor is single-threaded).
#[cfg(not(target_arch = "wasm32"))]
pub(super) type AttemptFuture<'s, T> =
    Pin<Box<dyn Future<Output = Result<TeamPageHttpAnswer<T>, RuntimeError>> + Send + 's>>;
#[cfg(target_arch = "wasm32")]
pub(super) type AttemptFuture<'s, T> =
    Pin<Box<dyn Future<Output = Result<TeamPageHttpAnswer<T>, RuntimeError>> + 's>>;

/// One authenticated command.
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
    /// What a read says when the Server does not answer. A page of its own is "offline"; a part of
    /// another page is a problem that may be over soon.
    pub(super) unreachable: RuntimeErrorCode,
}

pub(super) struct ForegroundServerFlow<'a> {
    pub(super) runtime: &'a Runtime,
    pub(super) expected: Arc<AccountState>,
    pub(super) metadata: AccountMetadataDocument,
    pub(super) http: AuthHttpClient<'a>,
    pub(super) cancellation: &'a RequestCancellation,
    errors: ForegroundServerErrors,
    pub(super) foreground: ForegroundAttachmentGuard,
}

impl<'a> ForegroundServerFlow<'a> {
    pub(super) async fn open(
        runtime: &'a Runtime,
        account_id: &AccountId,
        cancellation: &'a RequestCancellation,
        errors: ForegroundServerErrors,
    ) -> Result<Self, RuntimeError> {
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
            metadata,
            http,
            cancellation,
            errors,
            foreground,
        })
    }

    pub(super) async fn token(&self) -> Result<SecretString, RuntimeError> {
        Ok(self.session().await?.token.clone())
    }

    /// The Session as it is now. The worker may have renewed it since the last request.
    pub(super) async fn session(&self) -> Result<CurrentSessionDocument, RuntimeError> {
        self.require_current()?;
        let session = self
            .runtime
            .effective_session(&self.expected.account_id, &self.expected.incarnation)
            .await?
            .ok_or_else(self.errors.authentication_required)?;
        self.require_current()?;
        Ok(session)
    }

    /// Another token for the same request, or the error that the Session is over.
    pub(super) async fn newer_token(
        &self,
        refused: &str,
        problem: Option<TeamPageProblem>,
    ) -> Result<SecretString, RuntimeError> {
        let (account_id, incarnation) = (&self.expected.account_id, &self.expected.incarnation);
        let newer = self
            .runtime
            .newer_session(account_id, incarnation, refused, self.cancellation)
            .await;
        self.require_current()?;
        newer.map(|session| session.token.clone()).map_err(|error| {
            let mut error = match error.code {
                RuntimeErrorCode::AuthenticationRequired => (self.errors.authentication_required)(),
                _ => error,
            };
            error.team_page_problem = problem.map(Box::new);
            error
        })
    }

    pub(super) async fn read<T: DeserializeOwned>(
        &self,
        route: TeamPageHttpRoute<'_>,
    ) -> Result<Option<T>, RuntimeError> {
        let mut token = self.token().await?;
        loop {
            let answer = self
                .http
                .read_server_resource(
                    &token,
                    route,
                    self.cancellation.clone(),
                    self.errors.unreachable,
                )
                .await;
            // An answer, even a failure, is never told to somebody whose Account was locked meanwhile.
            self.require_current()?;
            match answer? {
                TeamPageHttpAnswer::Present(value) => return Ok(Some(value)),
                TeamPageHttpAnswer::Absent => return Ok(None),
                TeamPageHttpAnswer::ReauthenticationRequired(problem) => {
                    token = self.newer_token(&token, problem).await?;
                }
            }
        }
    }

    /// Every page of a list. `id` is the Team or the Vault it belongs to.
    pub(super) async fn pages<T: DeserializeOwned>(
        &self,
        id: &str,
        kind: TeamPageListKind,
    ) -> Result<Vec<T>, RuntimeError> {
        let mut items = Vec::new();
        let mut cursor: Option<String> = None;
        let mut seen = HashSet::new();
        for _ in 0..MAX_LIST_PAGES {
            let page: TeamPageHttpPage<T> = self
                .read(kind.route(id, cursor.as_deref()))
                .await?
                .ok_or_else(|| {
                    RuntimeError::new(RuntimeErrorCode::AuthorityMissing, "the list is missing")
                })?;
            if items.len().saturating_add(page.items.len()) > MAX_LIST_ITEMS {
                return Err(invalid_list("the list exceeded its bound"));
            }
            items.extend(page.items);
            if !page.has_more {
                return Ok(items);
            }
            let next = page
                .next_cursor
                .filter(|value| !value.is_empty() && value.len() <= 1_024)
                .filter(|value| seen.insert(value.clone()));
            cursor = Some(next.ok_or_else(|| invalid_list("a page names no next one"))?);
        }
        Err(invalid_list("the list exceeded its page bound"))
    }

    /// Sends one command. A refused Session means that the Server has done nothing.
    pub(super) async fn send<C: ServerCommandAttempt>(
        &self,
        command: &C,
    ) -> Result<Option<C::Output>, RuntimeError> {
        let mut token = self.token().await?;
        loop {
            let answer = command
                .attempt(&self.http, &token, self.cancellation.clone())
                .await;
            let is_answered = matches!(
                answer,
                Ok(TeamPageHttpAnswer::Present(_) | TeamPageHttpAnswer::Absent)
            );
            if !(is_answered && command.reports_after_lock()) {
                self.require_current()?;
            }
            match answer? {
                TeamPageHttpAnswer::Present(value) => return Ok(Some(value)),
                TeamPageHttpAnswer::Absent => return Ok(None),
                TeamPageHttpAnswer::ReauthenticationRequired(problem) => {
                    token = self.newer_token(&token, problem).await?;
                }
            }
        }
    }

    /// Waits until this Device has what a command changed. If that fails, the worker goes on with it.
    pub(super) async fn refresh_authority(&self) -> bool {
        let fetched = self
            .runtime
            .fetch_now(&self.expected.account_id, self.cancellation);
        fetched.await.is_ok()
    }

    pub(super) fn require_current(&self) -> Result<(), RuntimeError> {
        self.runtime
            .require_team_page_scope(&self.expected, self.cancellation)
    }

    /// Publishes under the publication lock.
    pub(super) fn publish(
        &self,
        response: RuntimeResponse,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let _publication = self
            .runtime
            .publication
            .lock()
            .expect("publication lock poisoned");
        self.require_current()?;
        let foreground = &self.runtime.foreground_attachments;
        if !foreground.publication(&self.foreground).begin() {
            return Err((self.errors.cancelled)());
        }
        Ok(response)
    }
}

fn invalid_list(message: &'static str) -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::AuthenticationUnavailable, message)
}
