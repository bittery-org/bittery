//! Pictures of Vaults and Teams, and the deletion of stored files that nothing uses any more.
//!
//! `stored_object_cleanup` lists files to delete. Database triggers add the file of every deleted
//! row and of every replaced picture. A picture is listed before it is uploaded and taken off by the
//! transaction that starts to use it, so a failure at any point leaves no file behind. Only the
//! scheduled job deletes, and nobody holds a connection or a lock while the storage service works.
use crate::{
    db::events::begin_sync_event_transaction, error::AppError,
    integrations::storage::ObjectStorage, shared::transaction::database_error,
};
use axum::body::Bytes;
use sqlx::{query, query_scalar, PgPool, Postgres, Transaction};

/// A file whose bytes start like one of the raster formats a browser never runs as a page. The
/// storage service is told this type, never what the client claims.
#[derive(Debug)]
pub(crate) struct Picture {
    content_type: &'static str,
    bytes: Bytes,
}

impl Picture {
    pub(crate) fn from_bytes(bytes: Bytes) -> Option<Self> {
        let content_type = match bytes.as_ref() {
            [0xff, 0xd8, 0xff, ..] => "image/jpeg",
            [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', ..] => "image/png",
            [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => "image/gif",
            [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
            file if is_avif(file) => "image/avif",
            _ => return None,
        };
        Some(Self {
            content_type,
            bytes,
        })
    }

    pub(crate) fn content_type(&self) -> &'static str {
        self.content_type
    }

    pub(crate) fn into_bytes(self) -> Bytes {
        self.bytes
    }
}

/// AVIF names itself in the first box: its length, `ftyp`, the main brand, a version and further
/// brands of four bytes each.
fn is_avif(file: &[u8]) -> bool {
    let Some((length, rest)) = file.split_first_chunk::<4>() else {
        return false;
    };
    let length = u32::from_be_bytes(*length) as usize;
    rest.starts_with(b"ftyp")
        && file
            .get(8..length)
            .is_some_and(|brands| brands.chunks(4).any(|b| b == b"avif" || b == b"avis"))
}

/// Stores a picture under a new name in `folder`. It is deleted again unless [`keep`] follows.
pub(crate) async fn upload(
    pool: &PgPool,
    storage: &dyn ObjectStorage,
    room: Room<'_>,
    folder: &str,
    picture: Picture,
) -> Result<String, AppError> {
    let key = format!("{folder}/{:032x}", rand::random::<u128>());
    let failed = |error| database_error(error, "Failed to announce a picture upload");
    let mut transaction = begin_sync_event_transaction(pool).await.map_err(failed)?;
    let size = i32::try_from(picture.bytes.len()).unwrap_or(i32::MAX);
    room.assert_fits(&mut transaction, size).await?;
    query("INSERT INTO stored_picture (object_key, uploaded_by, file_size) VALUES ($1, $2, $3)")
        .bind(&key)
        .bind(room.user_id)
        .bind(size)
        .execute(&mut *transaction)
        .await
        .map_err(failed)?;
    query("INSERT INTO stored_object_cleanup (object_key, due_at) VALUES ($1, now() + INTERVAL '1 hour')")
        .bind(&key)
        .execute(&mut *transaction)
        .await
        .map_err(failed)?;
    transaction.commit().await.map_err(failed)?;
    storage
        .put(&key, picture.content_type, picture.bytes)
        .await
        .map_err(|error| {
            tracing::error!(%error, "Picture upload failed");
            AppError::internal("The picture could not be stored")
        })?;
    Ok(key)
}

/// What one person may have stored on this Server.
#[derive(Clone, Copy)]
pub(crate) struct Room<'a> {
    pub(crate) user_id: &'a str,
    pub(crate) megabytes: u32,
}

impl Room<'_> {
    /// A file takes the room of whoever uploaded it, wherever its Item is by now, and so does a picture. It
    /// counts from the grant until the storage service has deleted it. The size of a file is the one that
    /// people see, before the encryption.
    ///
    /// The caller holds the Sync order, so two files never count at the same time.
    pub(crate) async fn assert_fits(
        self,
        transaction: &mut Transaction<'_, Postgres>,
        file_size: i32,
    ) -> Result<(), AppError> {
        // One statement, because a file goes from one of these to the next.
        let used: i64 = query_scalar(
            "SELECT COALESCE(SUM(file_size), 0) FROM (
                 SELECT file_size FROM item_attachment WHERE uploaded_by = $1
                 UNION ALL
                 SELECT file_size FROM pending_attachment_upload WHERE created_by = $1 AND consumed_at IS NULL
                 UNION ALL
                 SELECT file_size FROM stored_object_cleanup WHERE uploaded_by = $1
                 UNION ALL
                 SELECT file_size FROM stored_picture WHERE uploaded_by = $1
             ) AS own",
        )
        .bind(self.user_id)
        .fetch_one(&mut **transaction)
        .await
        .map_err(|error| database_error(error, "Failed to add up the files of a person"))?;
        if used + i64::from(file_size) > i64::from(self.megabytes) * 1024 * 1024 {
            return Err(AppError::file_limit_reached(self.megabytes));
        }
        Ok(())
    }
}

/// Takes an uploaded picture off the list, in the transaction that starts to use it.
pub(crate) async fn keep(
    transaction: &mut Transaction<'_, Postgres>,
    key: &str,
) -> Result<(), AppError> {
    let kept = query(
        "DELETE FROM stored_object_cleanup WHERE object_key = $1 AND last_attempted_at IS NULL",
    )
    .bind(key)
    .execute(&mut **transaction)
    .await
    .map_err(|error| database_error(error, "Failed to keep an uploaded picture"))?;
    if kept.rows_affected() == 1 {
        Ok(())
    } else {
        Err(AppError::internal("The uploaded picture expired"))
    }
}

/// Deletes what is due, never attempted files first. A refusal ends this pass; that file then waits
/// behind all others. An Attachment that still exists keeps its file whatever the list says.
pub(crate) async fn delete_unused(
    pool: &PgPool,
    storage: &dyn ObjectStorage,
) -> Result<u64, AppError> {
    let mut deleted = 0;
    while let Some(key) = query_scalar::<_, String>(
        "UPDATE stored_object_cleanup SET last_attempted_at = now() WHERE object_key = (
             SELECT object_key FROM stored_object_cleanup
             WHERE due_at <= now()
               AND NOT EXISTS (SELECT 1 FROM item_attachment WHERE storage_key = object_key)
             ORDER BY last_attempted_at NULLS FIRST, due_at LIMIT 1 FOR UPDATE SKIP LOCKED)
         RETURNING object_key",
    )
    .fetch_optional(pool)
    .await
    .map_err(|error| database_error(error, "Failed to select an unused file"))?
    {
        storage.delete(&key).await.map_err(|error| {
            tracing::warn!(%error, "An unused file could not be deleted yet");
            AppError::internal("Stored file deletion failed and will be repeated")
        })?;
        query("WITH picture AS (DELETE FROM stored_picture WHERE object_key = $1) DELETE FROM stored_object_cleanup WHERE object_key = $1")
            .bind(&key)
            .execute(pool)
            .await
            .map_err(|error| database_error(error, "Failed to finish a file deletion"))?;
        deleted += 1;
    }
    Ok(deleted)
}

#[cfg(test)]
#[path = "stored_objects_tests.rs"]
mod tests;
