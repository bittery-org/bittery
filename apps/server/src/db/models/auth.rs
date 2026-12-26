use sqlx::FromRow;
use time::OffsetDateTime;

#[derive(Clone, Debug, FromRow)]
pub struct DbVerificationCodeRow {
    pub id: String,
    pub email: String,
    pub created_at: OffsetDateTime,
}
