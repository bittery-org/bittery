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
use tokio::sync::broadcast;
use tracing::warn;

use crate::{
    domains::sessions::control::load_session_revocation,
    domains::sessions::service::VerifiedSession,
    domains::sync::pubsub::SyncNotification,
    domains::sync::{
        generate_sync_connection_id, sse_heartbeat_event, sse_json_event, timestamp_millis,
        SYNC_STREAM_HEARTBEAT_INTERVAL_MS,
    },
    http::error::ApiError,
    AppState,
};

pub(crate) async fn sync_events(
    State(state): State<AppState>,
    session: Option<Extension<VerifiedSession>>,
) -> AxumResponse {
    let Some(Extension(session)) = session else {
        return ApiError::unauthorized("A valid bearer session is required.").into_response();
    };
    let pool = &state.db_pool;

    // Check for persisted session revocation before establishing stream
    match load_session_revocation(pool, &session.user_id, &session.session_id).await {
        Ok(Some(revocation)) => {
            let rejection_stream = stream! {
                match sse_json_event("session_revoked", &json!({
                    "session_id": session.session_id,
                    "reason": revocation.reason,
                    "timestamp": revocation.timestamp,
                })) {
                    Ok(event) => yield Ok::<Event, Infallible>(event),
                    Err(error) => {
                        warn!(error = %error.message, "failed to encode session_revoked event");
                    }
                }
            };
            return Sse::new(rejection_stream).into_response();
        }
        Ok(None) => {}
        Err(error) => {
            warn!(user_id = %session.user_id, error = %error, "failed to check session revocation");
        }
    }

    // Subscribe to notifications
    let (mut sync_rx, mut control_rx) = state.sync_pubsub.subscribe(&session.user_id).await;

    let sync_pubsub = state.sync_pubsub.clone();
    let sessions = state.sessions.clone();
    let session_user_id = session.user_id.clone();
    let session_id = session.session_id.clone();
    let session_token = session.token.clone();
    let connection_id = generate_sync_connection_id();
    let heartbeat_interval = Duration::from_millis(SYNC_STREAM_HEARTBEAT_INTERVAL_MS);

    let stream = stream! {
        let mut last_heartbeat_at = std::time::Instant::now();

        // Send connected event
        match sse_json_event(
            "connected",
            &json!({
                "type": "connected",
                "userId": session_user_id,
                "connectionId": connection_id,
                "timestamp": timestamp_millis(OffsetDateTime::now_utc()),
            }),
        ) {
            Ok(event) => yield Ok::<Event, Infallible>(event),
            Err(error) => {
                warn!(error = %error.message, "failed to initialize sync event stream");
                sync_pubsub.unsubscribe(&session_user_id).await;
                return;
            }
        }

        loop {
            // Heartbeat
            if last_heartbeat_at.elapsed() >= heartbeat_interval {
                // Verify session is still valid
                match sessions.verify_token(&session_token).await {
                    Ok(Some(_)) => {}
                    Ok(None) => break,
                    Err(error) => {
                        warn!(
                            session_id = %session_id,
                            error = %error,
                            "failed to verify SSE session"
                        );
                        break;
                    }
                }

                match sse_heartbeat_event() {
                    Ok(event) => yield Ok(event),
                    Err(error) => {
                        warn!(error = %error.message, "failed to encode heartbeat");
                        break;
                    }
                }
                last_heartbeat_at = std::time::Instant::now();
            }

            // Wait for a notification or heartbeat timeout
            tokio::select! {
                result = sync_rx.recv() => {
                    match result {
                        Ok(()) => {
                            // Something changed — tell client to fetch
                            match sse_json_event("sync", &json!({
                                "timestamp": timestamp_millis(OffsetDateTime::now_utc()),
                            })) {
                                Ok(event) => yield Ok(event),
                                Err(error) => {
                                    warn!(error = %error.message, "failed to encode sync ping");
                                    break;
                                }
                            }
                        }
                        Err(broadcast::error::RecvError::Lagged(_)) => {
                            // Missed some notifications — just send one sync ping
                            match sse_json_event("sync", &json!({
                                "timestamp": timestamp_millis(OffsetDateTime::now_utc()),
                            })) {
                                Ok(event) => yield Ok(event),
                                Err(error) => {
                                    warn!(error = %error.message, "failed to encode sync ping");
                                    break;
                                }
                            }
                        }
                        Err(broadcast::error::RecvError::Closed) => break,
                    }
                }
                result = control_rx.recv() => {
                    match result {
                        Ok(SyncNotification::SessionRevoked { session_id: revoked_id, reason }) => {
                            if revoked_id == session_id {
                                match sse_json_event("session_revoked", &json!({
                                    "session_id": revoked_id,
                                    "reason": reason,
                                    "timestamp": timestamp_millis(OffsetDateTime::now_utc()),
                                })) {
                                    Ok(event) => yield Ok(event),
                                    Err(error) => {
                                        warn!(error = %error.message, "failed to encode session_revoked");
                                    }
                                }
                                break;
                            }
                        }
                        Ok(SyncNotification::Sync) => {
                            // Shouldn't arrive on control channel, but handle gracefully
                            match sse_json_event("sync", &json!({
                                "timestamp": timestamp_millis(OffsetDateTime::now_utc()),
                            })) {
                                Ok(event) => yield Ok(event),
                                Err(_) => break,
                            }
                        }
                        Err(broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(broadcast::error::RecvError::Closed) => break,
                    }
                }
                _ = tokio::time::sleep(heartbeat_interval) => {
                    // Heartbeat timeout — loop back to top for the heartbeat
                }
            }
        }

        // Cleanup
        sync_pubsub.unsubscribe(&session_user_id).await;
    };

    Sse::new(stream).into_response()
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
