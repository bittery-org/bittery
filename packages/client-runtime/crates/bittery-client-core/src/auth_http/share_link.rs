//! The one route that creates a share link.
use super::team_page::{refused_server_answer, server_problem};
use super::*;
use crate::server_contract::{CreateShareOperationResult, OperationOutcome};

impl AuthHttpClient<'_> {
    /// `ReauthenticationRequired` is a 401, which created nothing. The answer has to belong to this
    /// Operation, because its link opens only with the key of this request.
    pub(crate) async fn create_share_link(
        &self,
        token: &str,
        item_id: &str,
        operation_id: &str,
        body: &[u8],
        cancellation: RequestCancellation,
    ) -> Result<TeamPageHttpAnswer<CreateShareOperationResult>, RuntimeError> {
        validate_identifier(item_id, "Item")?;
        let mut headers = self.headers(Some(token))?;
        for (name, value) in [
            ("Content-Type", "application/json"),
            ("Idempotency-Key", operation_id),
        ] {
            headers.push(HttpHeader {
                name: name.into(),
                value: value.into(),
            });
        }
        let answer = self
            .transport
            .execute(
                HttpDispatch::new(
                    HttpMethod::Post,
                    self.endpoint(&["api", "v1", "items", item_id, "share-links"])?
                        .into(),
                    headers,
                    body.to_vec(),
                    OPERATION_OUTCOME_RESPONSE_BYTES,
                ),
                cancellation,
            )
            .await?;
        match answer {
            HttpResponse::Completed {
                status: 200,
                headers,
                body,
            } => {
                require_json_content_type(&headers)?;
                match serde_json::from_slice(&body) {
                    Ok(OperationOutcome::CreateShare {
                        operation_id: answered,
                        result,
                    }) if answered == operation_id => Ok(TeamPageHttpAnswer::Present(result)),
                    _ => Err(RuntimeError::new(
                        RuntimeErrorCode::AuthenticationUnavailable,
                        "Share link response is invalid",
                    )),
                }
            }
            HttpResponse::Completed {
                status,
                headers,
                body,
            } => {
                let problem = server_problem(&headers, &body);
                if status == 401 && problem.is_some() {
                    return Ok(TeamPageHttpAnswer::ReauthenticationRequired(problem));
                }
                Err(refused_server_answer(
                    status,
                    problem,
                    "The share link was refused",
                ))
            }
            HttpResponse::Cancelled => Err(RuntimeError::new(
                RuntimeErrorCode::Cancelled,
                "Creating the share link was cancelled",
            )),
            HttpResponse::NetworkFailure => Err(RuntimeError::new(
                RuntimeErrorCode::ConnectionRequired,
                "A share link needs a connection to the Server",
            )),
            HttpResponse::ResponseTooLarge => Err(RuntimeError::new(
                RuntimeErrorCode::RetryableTransport,
                "The share link answer was too large",
            )),
        }
    }
}
