//! An import can stop between a successful upload and its acknowledgement. Only
//! a verified copy on this very Item can stand in for the file after a restart.
use super::attachment::{HeldFile, Upload};
use super::*;
use crate::protocol::ImportUpload;
use flate2::read::DeflateDecoder;
use sha2::{Digest, Sha256};
use std::io::Read;

const CHUNK: usize = 64 * 1024;

fn damaged() -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::SourceFailure, "invalid import file range")
}

impl HeldFile {
    fn hash(&self) -> [u8; 32] {
        let mut hash = Sha256::new();
        for part in self.parts().iter() {
            hash.update(part.as_slice());
        }
        hash.finalize().into()
    }
}

/// Read only one selected member. Neither compressed nor expanded bytes can exceed
/// the limits checked during preview, even if the host supplies a different source.
async fn hold(
    file: &mut Option<RequestFile>,
    length: u64,
    import: &ImportUpload,
) -> Result<HeldFile, RuntimeError> {
    let Some(RequestFile::Source(mut source)) = file.take() else {
        return Err(damaged());
    };
    let held = HeldFile::default();
    let mut compressed = Zeroizing::new(Vec::new());
    let mut left = length;
    loop {
        let chunk = source.read(CHUNK).await?;
        if chunk.is_empty() {
            break;
        }
        left = left.checked_sub(chunk.len() as u64).ok_or_else(damaged)?;
        if import.deflated {
            compressed.extend_from_slice(&chunk);
        } else {
            held.parts().push_back(chunk);
        }
    }
    if left != 0 {
        return Err(damaged());
    }
    if import.deflated {
        let mut decoder = DeflateDecoder::new(compressed.as_slice());
        let mut left = import.size as usize;
        loop {
            let mut chunk = Zeroizing::new(vec![0; CHUNK]);
            let n = decoder.read(&mut chunk).map_err(|_| damaged())?;
            if n == 0 {
                break;
            }
            left = left.checked_sub(n).ok_or_else(damaged)?;
            chunk.truncate(n);
            held.parts().push_back(chunk);
        }
        if left != 0 {
            return Err(damaged());
        }
    }
    Ok(held)
}

impl Runtime {
    pub(super) async fn upload_import_file(
        &self,
        mut upload: Upload,
        import: ImportUpload,
        file: &mut Option<RequestFile>,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        if import.size as usize > import_formats::MAX_FILE
            || upload.file_size > import_formats::MAX_ARCHIVE as u64
            || (!import.deflated && upload.file_size != u64::from(import.size))
        {
            return Err(damaged());
        }
        if import.retry || import.deflated {
            let held = hold(file, upload.file_size, &import).await?;
            upload.file_size = u64::from(import.size);
            if import.retry {
                // Metadata may have arrived at the Server while this Device was offline.
                self.fetch_now(&upload.account_id, &cancellation).await?;
                let session = self.session(&upload.account_id)?;
                let candidates = {
                    let shown = session.shown();
                    let item = shown
                        .items
                        .iter()
                        .find(|i| {
                            i.item_id == upload.item_id
                                && i.deleted_at.is_none()
                                && Some(&i.vault_id) == upload.vault_id.as_ref()
                        })
                        .ok_or_else(damaged)?;
                    item.attachments.clone()
                };
                let expected = held.hash();
                for candidate in candidates {
                    if candidate.name != upload.name
                        || candidate.file_size != import.size as i32
                        || import.claimed_ids.contains(&candidate.attachment_id)
                    {
                        continue;
                    }
                    let copy = HeldFile::default();
                    let mut target = Some(RequestFile::Target(Box::new(copy.clone())));
                    self.download_attachment(
                        upload.account_id.clone(),
                        candidate.attachment_id.clone(),
                        &mut target,
                        cancellation.clone(),
                    )
                    .await?;
                    if copy.hash() == expected {
                        return Ok(RuntimeResponse::AttachmentUploaded {
                            attachment_id: candidate.attachment_id.clone(),
                            replica_revision: self.require_snapshot(&upload.account_id)?.revision,
                        });
                    }
                }
            }
            *file = Some(RequestFile::Source(Box::new(held)));
        }
        self.upload_attachment(upload, file, cancellation).await
    }
}
