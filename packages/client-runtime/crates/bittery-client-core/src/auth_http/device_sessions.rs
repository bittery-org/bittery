//! Fixed Session-management mutations. They are online-only foreground commands, never queued.
use super::success_command::{SuccessCommand, SuccessCommandWording, MERGE_PATCH};
use super::*;
use crate::server_contract;

const DEVICE_SESSION_RESPONSE_BYTES: u32 = 64 * 1024;

const DEVICE_SESSION_WORDING: SuccessCommandWording = SuccessCommandWording {
    invalid: "Session response is invalid",
    not_applied: "Session change was not applied",
    refused: "Session change failed",
    cancelled: "Session change cancelled",
    unreachable: "Server is unreachable",
    too_large: "Session change answer is unavailable",
};

#[derive(Clone, Copy)]
pub(crate) enum DeviceSessionMutation<'a> {
    Rename {
        session_id: &'a str,
        device_name: &'a str,
    },
    Revoke {
        session_id: &'a str,
    },
}

impl AuthHttpClient<'_> {
    /// Both mutations are idempotent on the Server, so an unreachable Server or a lost reply
    /// is reported as the connection it needs rather than an uncertain effect; the host may
    /// simply repeat the command.
    pub(crate) async fn device_session_mutation(
        &self,
        token: &str,
        mutation: DeviceSessionMutation<'_>,
        cancellation: RequestCancellation,
    ) -> Result<TeamPageHttpAnswer<()>, RuntimeError> {
        let (method, session_id, body) = match mutation {
            DeviceSessionMutation::Rename {
                session_id,
                device_name,
            } => (
                HttpMethod::Patch,
                session_id,
                serde_json::to_vec(&server_contract::RenameSessionRequest {
                    device_name: device_name.to_owned(),
                })
                .map_err(|_| {
                    RuntimeError::invariant("Session rename request could not be serialized")
                })?,
            ),
            DeviceSessionMutation::Revoke { session_id } => {
                (HttpMethod::Delete, session_id, Vec::new())
            }
        };
        if session_id.is_empty() {
            return Err(RuntimeError::invariant("Session identity is empty"));
        }
        let command = SuccessCommand {
            method,
            url: self.endpoint(&["api", "v1", "sessions", session_id])?,
            body: (!body.is_empty()).then_some((MERGE_PATCH, body)),
            response_bytes: DEVICE_SESSION_RESPONSE_BYTES,
            wording: &DEVICE_SESSION_WORDING,
        };
        self.success_command(token, &command, cancellation).await
    }

    /// A Session for the browser extension. `ReauthenticationRequired` applied nothing.
    pub(crate) async fn create_extension_session(
        &self,
        token: &str,
        request: &server_contract::CreateExtensionSessionRequest,
        cancellation: RequestCancellation,
    ) -> Result<TeamPageHttpAnswer<server_contract::RefreshSessionResponse>, RuntimeError> {
        let made = self.post_json_unless_refused(
            &["api", "v1", "sessions", "current", "extension"],
            request,
            201,
            DEVICE_SESSION_RESPONSE_BYTES,
            Some(token),
            cancellation,
        );
        Ok(match made.await? {
            Some(session) => TeamPageHttpAnswer::Present(session),
            None => TeamPageHttpAnswer::ReauthenticationRequired(None),
        })
    }

    /// Ends the Session of this token. The Server refuses one that has ended already.
    pub(crate) async fn end_session(
        &self,
        token: &str,
        cancellation: RequestCancellation,
    ) -> Result<(), RuntimeError> {
        let url = self.endpoint(&["api", "v1", "sessions", "current"])?;
        let headers = self.headers(Some(token))?;
        let limit = DEVICE_SESSION_RESPONSE_BYTES;
        let request = HttpDispatch::new(HttpMethod::Delete, url.into(), headers, Vec::new(), limit);
        // Whoever signs out in one tab makes the others load again.
        let ended = self.execute(request.outliving_the_page(), cancellation);
        ended.await.map(|_| ())
    }
}
