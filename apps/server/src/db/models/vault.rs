use sqlx::FromRow;

#[derive(Clone, Debug, FromRow)]
pub struct DbPendingAttachmentUploadRow {
    pub id: String,
    pub storage_key: String,
}
