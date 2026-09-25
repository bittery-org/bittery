//! The Account's own Sessions: one closed online-only read and two online-only commands.
//!
//! Nothing here is queued. An unreachable Server is `ConnectionRequired`, and Core never
//! revokes the Session it holds for the Account: `SignOut` stays that Session's only exit.
use super::foreground_server::{ForegroundServerErrors, ForegroundServerFlow};
use super::team_page::{Renewal, TeamPageListKind};
use super::*;
use crate::{auth_http::DeviceSessionMutation, protocol::DeviceSession, server_contract};
use std::collections::HashSet;

/// The Server's own bound on a device name, in bytes after trimming.
const MAX_DEVICE_NAME_BYTES: usize = 100;

const ERRORS: ForegroundServerErrors = ForegroundServerErrors {
    cancelled: device_session_cancelled,
    authentication_required: device_session_authentication_required,
};

impl Runtime {
    pub(super) async fn request_device_sessions(
        &self,
        request: RuntimeRequest,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let account_id = request
            .account_id()
            .expect("Device Session requests are Account scoped")
            .clone();
        let mut flow = ForegroundServerFlow::open(self, &account_id, &cancellation, ERRORS).await?;
        match request {
            RuntimeRequest::ReadDeviceSessions { .. } => {
                let sessions = list(&mut flow).await?;
                flow.publish(RuntimeResponse::DeviceSessions { sessions }, false)
                    .await
            }
            RuntimeRequest::RenameDeviceSession {
                session_id,
                device_name,
                ..
            } => rename(&mut flow, &session_id, &device_name).await,
            RuntimeRequest::RevokeDeviceSession { session_id, .. } => {
                revoke(&mut flow, &session_id).await
            }
            _ => unreachable!("only Device Session requests enter this module"),
        }
    }
}

/// Every page of `GET /api/v1/sessions`. The current mark is the Server's, or the Session
/// Core holds for this Account, so a host can never unmark the Session it runs on.
async fn list(flow: &mut ForegroundServerFlow<'_>) -> Result<Vec<DeviceSession>, RuntimeError> {
    let entries: Vec<server_contract::SessionResponse> = flow
        .runtime
        .server_pages(
            &flow.http,
            &flow.expected,
            &mut flow.session,
            "",
            TeamPageListKind::DeviceSessions,
            &mut flow.lifetime,
        )
        .await?;
    let mut seen = HashSet::new();
    entries
        .into_iter()
        .map(|entry| {
            // An empty or repeated id makes every later decision about "this Session" unsafe.
            if entry.id.is_empty() || !seen.insert(entry.id.clone()) {
                return Err(device_session_authority_missing());
            }
            let is_current_session = entry.is_current_session || holds(flow, &entry.id);
            Ok(DeviceSession {
                id: entry.id,
                device_name: entry.device_name,
                platform: entry.platform,
                browser_name: entry.browser_name,
                browser_version: entry.browser_version,
                os_name: entry.os_name,
                os_version: entry.os_version,
                ip_address: entry.ip_address,
                last_active_at: entry.last_active_at,
                created_at: entry.created_at,
                is_current_session,
            })
        })
        .collect()
}

async fn rename(
    flow: &mut ForegroundServerFlow<'_>,
    session_id: &str,
    device_name: &str,
) -> Result<RuntimeResponse, RuntimeError> {
    if session_id.is_empty() {
        return Err(device_session_authority_missing());
    }
    let device_name = device_name.trim();
    if device_name.is_empty() || device_name.len() > MAX_DEVICE_NAME_BYTES {
        return Err(RuntimeError::new(
            RuntimeErrorCode::InvariantViolation,
            "Device name must be 1 to 100 bytes",
        ));
    }
    // The Server silently accepts an unknown id, so only a listed Session is renamed.
    // Renaming this Device's own Session is allowed.
    if !list(flow)
        .await?
        .iter()
        .any(|candidate| candidate.id == session_id)
    {
        return Err(device_session_authority_missing());
    }
    mutate(
        flow,
        DeviceSessionMutation::Rename {
            session_id,
            device_name,
        },
    )
    .await?;
    let response = RuntimeResponse::DeviceSessionRenamed {
        session_id: session_id.to_owned(),
        device_name: device_name.to_owned(),
    };
    flow.publish(response, true).await
}

async fn revoke(
    flow: &mut ForegroundServerFlow<'_>,
    session_id: &str,
) -> Result<RuntimeResponse, RuntimeError> {
    if session_id.is_empty() {
        return Err(device_session_authority_missing());
    }
    // Refused before any request: the host cannot sign this Device out behind SignOut.
    if holds(flow, session_id) {
        return refuse_current(flow, session_id).await;
    }
    // The Server groups a client's Sessions and marks the group current, so the host's word
    // that a Session is another Device's is checked against the Server's list.
    let target_is_current = list(flow)
        .await?
        .into_iter()
        .find(|candidate| candidate.id == session_id)
        .ok_or_else(device_session_authority_missing)?
        .is_current_session;
    if target_is_current {
        return refuse_current(flow, session_id).await;
    }
    mutate(flow, DeviceSessionMutation::Revoke { session_id }).await?;
    let response = RuntimeResponse::DeviceSessionRevoked {
        session_id: session_id.to_owned(),
    };
    flow.publish(response, true).await
}

async fn refuse_current(
    flow: &ForegroundServerFlow<'_>,
    session_id: &str,
) -> Result<RuntimeResponse, RuntimeError> {
    let response = RuntimeResponse::CurrentDeviceSessionRevokeRefused {
        session_id: session_id.to_owned(),
    };
    flow.publish(response, true).await
}

/// One command under the shared single-renewal rule: a 401 applied nothing, so the renewed
/// Session may repeat the same command.
async fn mutate(
    flow: &mut ForegroundServerFlow<'_>,
    mutation: DeviceSessionMutation<'_>,
) -> Result<(), RuntimeError> {
    loop {
        flow.require_current().await?;
        let answer = flow
            .http
            .device_session_mutation(
                flow.session.token.as_ref(),
                mutation,
                flow.lifetime.cancellation.clone(),
            )
            .await;
        // A held answer from a retired Account or caller is never reported, even a failure.
        flow.require_current().await?;
        match flow.settle_with_one_renewal(answer?).await? {
            Renewal::Settled(_) => return Ok(()),
            Renewal::Renewed => {}
        }
    }
}

/// Whether `session_id` is the Session Core holds for this Account.
fn holds(flow: &ForegroundServerFlow<'_>, session_id: &str) -> bool {
    flow.session.session_id.as_deref() == Some(session_id)
}

fn device_session_cancelled() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::Cancelled,
        "Device Session request was cancelled",
    )
}

fn device_session_authentication_required() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationRequired,
        "Device Sessions require an unlocked Account and Session",
    )
}

fn device_session_authority_missing() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthorityMissing,
        "Device Session is not listed for this Account",
    )
}
