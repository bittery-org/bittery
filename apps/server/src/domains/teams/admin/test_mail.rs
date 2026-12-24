use sqlx::query_scalar;

use super::authorize_server_admin;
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
    authorize_server_admin(&state.db_pool, user_id).await?;
    let email: String = query_scalar("SELECT email FROM \"user\" WHERE id = $1")
        .bind(user_id)
        .fetch_one(&state.db_pool)
        .await
        .map_err(|error| database_error(error, "Failed to load the address for a test mail"))?;
    enforce_window_limit(
        state.rate_limiter.as_ref(),
        SCOPE_TEST_MAIL_USER,
        user_id,
        TEST_MAIL_LIMIT,
    )
    .await?;
    Ok(deliver_test_mail(&state.config, email, language).await)
}
