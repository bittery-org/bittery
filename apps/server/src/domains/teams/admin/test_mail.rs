use sqlx::query_scalar;

use super::authorize_team_admin;
use crate::{
    domains::auth::{
        email::{deliver_test_mail, TestMailOutcome},
        enforce_window_limit,
    },
    error::AppError,
    shared::{
        language::Language,
        rate_limit::{SCOPE_TEST_MAIL_USER, TEST_MAIL_LIMIT},
        transaction::database_error,
    },
    AppState,
};

/// Sends a mail to the admin's own address and to no other.
pub(crate) async fn send_test_mail(
    state: &AppState,
    user_id: &str,
    language: Language,
) -> Result<TestMailOutcome, AppError> {
    let team_id = authorize_team_admin(&state.db_pool, user_id).await?.team_id;
    // Whoever left the Team owns a personal one, and that does not make them run the Server.
    let email: String = query_scalar(
        "SELECT u.email FROM \"user\" u JOIN team t ON t.id = u.team_id WHERE u.id = $1 AND t.id = $2 AND t.type = 'organization'",
    )
    .bind(user_id)
    .bind(&team_id)
    .fetch_optional(&state.db_pool)
    .await
    .map_err(|error| database_error(error, "Failed to load the address for a test mail"))?
    .ok_or_else(|| AppError::forbidden("Only an admin of this server can send a test mail"))?;
    enforce_window_limit(
        state.rate_limiter.as_ref(),
        SCOPE_TEST_MAIL_USER,
        user_id,
        TEST_MAIL_LIMIT,
    )
    .await?;
    Ok(deliver_test_mail(&state.config, email, language).await)
}
