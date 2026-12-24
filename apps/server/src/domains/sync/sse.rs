use std::{convert::Infallible, time::Duration};

use async_stream::stream;
use axum::{
    extract::State,
    response::{
        sse::{Event, Sse},
        IntoResponse as AxumIntoResponse, Response as AxumResponse,
    },
    Extension,
};
use serde_json::json;
use time::OffsetDateTime;
use tokio::sync::broadcast::error::RecvError;
use tracing::warn;

use crate::{
    domains::sessions::control::load_session_revocation,
    domains::sessions::service::VerifiedSession,
    domains::sync::{
        generate_sync_connection_id, sse_heartbeat_event, sse_json_event, timestamp_millis,
        SYNC_STREAM_HEARTBEAT_INTERVAL_MS,
    },
    http::error::ApiError,
    AppState,
};

/// Tells one tab or device that something changed, for as long as its own Session lives. What happens
/// to other Sessions of the same User does not touch it.
pub(crate) async fn sync_events(
    State(state): State<AppState>,
    session: Option<Extension<VerifiedSession>>,
) -> AxumResponse {
    let Some(Extension(session)) = session else {
        return ApiError::unauthorized("A valid bearer session is required.").into_response();
    };
    let mut notices = state.sync_pubsub.subscribe();
    let connected = json!({
        "type": "connected",
        "userId": session.user_id,
        "connectionId": generate_sync_connection_id(),
        "timestamp": timestamp_millis(OffsetDateTime::now_utc()),
    });

    let stream = stream! {
        let Ok(event) = sse_json_event("connected", &connected) else {
            return;
        };
        yield Ok::<Event, Infallible>(event);

        // The first beat comes at once. It finds a Session that ended just before this subscribed.
        let mut heartbeat =
            tokio::time::interval(Duration::from_millis(SYNC_STREAM_HEARTBEAT_INTERVAL_MS));
        loop {
            let mut is_beat = false;
            tokio::select! {
                changed = notices.changed.recv() => {
                    if matches!(changed, Err(RecvError::Closed)) {
                        break;
                    }
                    let ping = json!({ "timestamp": timestamp_millis(OffsetDateTime::now_utc()) });
                    let Ok(event) = sse_json_event("sync", &ping) else {
                        break;
                    };
                    yield Ok(event);
                    continue;
                }
                ended = notices.ended.recv() => match ended {
                    Ok(user_id) if user_id != session.user_id => continue,
                    Err(RecvError::Closed) => break,
                    Ok(_) | Err(RecvError::Lagged(_)) => {}
                },
                _ = heartbeat.tick() => is_beat = true,
            }
            if is_over(&state, &session).await {
                if let Some(event) = revocation(&state, &session).await {
                    yield Ok(event);
                }
                break;
            }
            if is_beat {
                let Ok(event) = sse_heartbeat_event() else {
                    break;
                };
                yield Ok(event);
            }
        }
    };

    Sse::new(stream).into_response()
}

/// Also when nobody can say. The client connects again and hears what is true then.
async fn is_over(state: &AppState, session: &VerifiedSession) -> bool {
    match state.sessions.verify_token(&session.token).await {
        Ok(verified) => verified.is_none(),
        Err(error) => {
            warn!(session_id = %session.session_id, error = %error, "failed to verify SSE session");
            true
        }
    }
}

/// Why somebody else ended the Session, if that is why it is over.
async fn revocation(state: &AppState, session: &VerifiedSession) -> Option<Event> {
    let (user_id, session_id) = (&session.user_id, &session.session_id);
    let revocation = match load_session_revocation(&state.db_pool, user_id, session_id).await {
        Ok(revocation) => revocation?,
        Err(error) => {
            warn!(user_id = %user_id, error = %error, "failed to check session revocation");
            return None;
        }
    };
    let event = json!({
        "session_id": session_id,
        "reason": revocation.reason,
        "timestamp": revocation.timestamp,
    });
    sse_json_event("session_revoked", &event).ok()
}

#[cfg(test)]
mod tests {
    use axum::{
        body::to_bytes,
        extract::State,
        http::{header::CONTENT_TYPE, StatusCode},
    };
    use serde_json::Value;

    use crate::AppState;

    use super::sync_events;

    async fn assert_problem(response: axum::response::Response, status: StatusCode, code: &str) {
        assert_eq!(response.status(), status);
        assert_eq!(
            response.headers().get(CONTENT_TYPE).unwrap(),
            "application/problem+json"
        );
        let request_id = response
            .headers()
            .get("bittery-request-id")
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        let body: Value = serde_json::from_slice(
            &to_bytes(response.into_body(), usize::MAX)
                .await
                .expect("problem body should be readable"),
        )
        .expect("problem body should be JSON");
        assert_eq!(body["status"], status.as_u16());
        assert_eq!(body["code"], code);
        assert_eq!(body["requestId"], request_id);
    }

    #[tokio::test]
    async fn missing_session_uses_problem_details() {
        let response = sync_events(State(AppState::database_free_test()), None).await;

        assert_problem(response, StatusCode::UNAUTHORIZED, "UNAUTHORIZED").await;
    }
}
