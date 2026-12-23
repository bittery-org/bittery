use sqlx::FromRow;
use time::OffsetDateTime;

#[derive(Clone, Debug, FromRow)]
pub struct DbVerificationCodeRow {
    pub id: String,
    pub email: String,
    pub attempts: i32,
    pub max_attempts: i32,
    pub created_at: OffsetDateTime,
}
