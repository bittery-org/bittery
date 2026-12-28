use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    db::{
        enums::{ItemCategory, OperationRejectionCode, VaultColor, VaultRole, VaultType},
        models::{DbBootstrapAttachmentRow, DbBootstrapItemRow},
    },
    shared::format_timestamp,
};

pub(crate) const VAULT_NAME_MIN_CHARS: usize = 1;
pub(crate) const VAULT_NAME_MAX_CHARS: usize = 200;
pub(crate) const VAULT_ICON_MAX_CHARS: usize = 128;
pub(crate) const VAULT_SHORT_FORM_MIN_CHARS: usize = 2;
pub(crate) const VAULT_SHORT_FORM_MAX_CHARS: usize = 5;

mod access;
mod attachments;
mod catalog;
pub(crate) mod departure;
mod favicon;
mod former_members;
pub(crate) mod http;
mod items;
pub(crate) mod key;
mod members;
mod room;
pub(crate) mod rotation;
pub(crate) mod travel_mode;

pub(crate) use attachments::{
    create_vault_attachment, create_vault_attachment_upload, delete_vault_attachment,
    get_attachment_download_url, list_vault_attachments_page, update_vault_attachment,
};
pub(crate) use catalog::{
    convert_vault_type, execute_create_vault_operation, execute_delete_vault_operation,
    execute_update_vault_operation, remove_vault_image, set_vault_image, ConfirmedContent,
    CreateVaultOperationInput, DeleteVaultOperationInput, UpdateVaultOperationInput,
};
pub(crate) use favicon::{
    fetch_and_store_favicon, get_fetched_favicon, renew_old_favicons, FaviconImage,
};
pub(crate) use former_members::{hide_former_member, FormerVaultMember};
pub(crate) use items::{
    apply_create_item, apply_move_item, apply_permanently_delete_item, apply_restore_item,
    apply_set_item_favorite, apply_trash_item, apply_update_item, execute_import_items_operation,
    get_vault_item, insert_item_audit_log,
};
pub(crate) use members::{
    add_vault_member, announce_changed_member, dismiss_waiting_member, remove_vault_member,
    update_vault_member_role, validate_vault_member_role,
};

#[cfg(test)]
use access::assert_item_write_access;
#[cfg(test)]
use attachments::{
    attachment_upload_lifetime, base64_encoded_length, encrypted_attachment_storage_size,
};
#[cfg(test)]
mod authority_order_tests;
#[cfg(test)]
mod key_version_tests;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod vault_mutation_tests;

pub(crate) struct CreateItemEffectInput {
    pub(crate) item_id: String,
    pub(crate) vault_id: String,
    pub(crate) vault_key_version: i32,
    pub(crate) category: ItemCategory,
    pub(crate) encrypted_data: String,
    pub(crate) encryption_iv: String,
    pub(crate) encryption_algorithm: String,
    pub(crate) ciphertext_limit: usize,
}

/// What one Item Operation did, decided inside its own transaction.
///
/// The two arms are the whole vocabulary: the effect landed at a known version, or the Server
/// proved one closed reason it never will. Anything else is an infrastructure failure and leaves
/// through `Err`, where it retains nothing.
pub(crate) enum ItemEffect {
    Applied {
        item_id: String,
        version: i32,
    },
    /// The Vault that refused it, if there is one. Its log says so.
    Rejected {
        vault_id: Option<String>,
        code: OperationRejectionCode,
    },
}

impl ItemEffect {
    /// Nothing that the User may know of is behind this ID, so no Vault has to log it.
    fn rejected(code: OperationRejectionCode) -> Self {
        Self::Rejected {
            vault_id: None,
            code,
        }
    }

    fn rejected_by(vault_id: &str, code: OperationRejectionCode) -> Self {
        Self::Rejected {
            vault_id: Some(vault_id.to_owned()),
            code,
        }
    }
}

pub(crate) struct UpdateItemEffectInput {
    pub(crate) item_id: String,
    pub(crate) vault_id: String,
    pub(crate) vault_key_version: i32,
    pub(crate) encrypted_data: Option<String>,
    pub(crate) encryption_iv: Option<String>,
    pub(crate) encryption_algorithm: Option<String>,
    pub(crate) expected_version: i32,
    pub(crate) ciphertext_limit: usize,
}

pub(crate) struct FavoriteItemEffectInput {
    pub(crate) item_id: String,
    pub(crate) favorite: bool,
}

/// The input shared by the three Item Operations that carry no body: trash, restore and
/// permanent delete.
pub(crate) struct ItemEffectInput {
    pub(crate) item_id: String,
    pub(crate) expected_version: i32,
}

pub(crate) struct MoveItemEffectInput {
    pub(crate) item_id: String,
    pub(crate) source_vault_id: String,
    pub(crate) target_vault_id: String,
    pub(crate) target_vault_key_version: i32,
    pub(crate) expected_version: i32,
    pub(crate) ciphertext_limit: usize,
    pub(crate) encrypted_data: String,
    pub(crate) encryption_iv: String,
    pub(crate) encryption_algorithm: String,
    pub(crate) attachments: Vec<MoveAttachmentEffectInput>,
}

pub(crate) struct MoveAttachmentEffectInput {
    pub(crate) attachment_id: String,
    pub(crate) expected_envelope_version: i32,
    pub(crate) encrypted_attachment_key: String,
    pub(crate) attachment_key_iv: String,
    pub(crate) attachment_key_algorithm: String,
    pub(crate) encrypted_name: String,
    pub(crate) encrypted_content_type: String,
    pub(crate) encryption_iv: String,
    pub(crate) encrypted_content_type_iv: String,
    pub(crate) encryption_algorithm: String,
}

#[derive(Debug, Clone)]
pub struct CreateAttachmentUploadInput {
    pub item_id: String,
    pub vault_id: String,
    pub vault_key_version: i32,
    pub content_type: String,
    pub file_size: i32,
}

#[derive(Debug, Clone)]
pub struct CreateAttachmentInput {
    pub item_id: String,
    pub vault_id: String,
    pub vault_key_version: i32,
    pub attachment_id: String,
    pub storage_key: String,
    pub encrypted_attachment_key: String,
    pub attachment_key_iv: String,
    pub attachment_key_algorithm: String,
    pub envelope_version: i32,
    pub encrypted_name: String,
    pub encrypted_content_type: String,
    pub encryption_iv: String,
    pub encrypted_content_type_iv: String,
    pub encryption_algorithm: String,
    pub file_size: i32,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CreateAttachmentResponse {
    pub attachment_id: String,
}

#[derive(Debug, Clone)]
pub struct UpdateAttachmentInput {
    pub attachment_id: String,
    pub vault_id: String,
    pub vault_key_version: i32,
    pub encrypted_name: String,
    pub encryption_iv: String,
    pub encryption_algorithm: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateAttachmentUploadResponse {
    pub attachment_id: String,
    pub storage_key: String,
    pub upload_url: String,
}

#[derive(Debug, Clone)]
pub struct UpdateVaultMemberRoleInput {
    pub vault_id: String,
    pub user_id: String,
    pub role: VaultRole,
}

pub(crate) struct RemoveVaultMemberInput {
    pub vault_id: String,
    pub user_id: String,
}

#[derive(Debug, Clone)]
pub struct AddVaultMemberInput {
    pub vault_id: String,
    pub user_id: String,
    pub role: VaultRole,
    pub encrypted_vault_key: String,
    pub vault_key_version: i32,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct BulkImportItemInput {
    pub item_id: String,
    pub category: ItemCategory,
    pub favorite: Option<bool>,
    #[schema(max_length = 1048576)]
    pub encrypted_data: String,
    pub encryption_iv: String,
    pub encryption_algorithm: String,
}

/// One accepted Import batch, with the exact bytes its fingerprint is taken from.
pub struct ImportItemsOperationInput {
    pub operation_id: String,
    pub vault_id: String,
    pub vault_key_version: i32,
    pub raw_body: Vec<u8>,
    pub items: Vec<BulkImportItemInput>,
    pub ciphertext_limit: usize,
}

#[derive(Debug, Clone)]
pub struct CreateVaultInput {
    pub vault_id: Option<String>,
    pub name: String,
    pub vault_type: VaultType,
    pub encrypted_vault_key: String,
    pub icon: Option<String>,
    pub short_form: Option<String>,
    pub color: Option<VaultColor>,
}

#[derive(Debug, Clone)]
pub struct UpdateVaultInput {
    pub vault_id: String,
    pub name: Option<String>,
    pub icon: Option<Option<String>>,
    pub short_form: Option<Option<String>>,
    pub color: Option<Option<VaultColor>>,
}

#[derive(Debug, Clone)]
pub struct ConvertVaultTypeInput {
    pub vault_id: String,
    pub target_type: VaultType,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ItemResponseDto {
    pub id: String,
    pub vault_id: String,
    pub category: ItemCategory,
    pub favorite: bool,
    pub encrypted_data: String,
    pub encryption_iv: String,
    pub encryption_algorithm: String,
    pub version: i32,
    pub encryption_version: i32,
    pub encrypted_by_user_id: String,
    pub last_modified_by: String,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

impl From<DbBootstrapItemRow> for ItemResponseDto {
    fn from(row: DbBootstrapItemRow) -> Self {
        Self {
            id: row.id,
            vault_id: row.vault_id,
            category: row.category,
            favorite: row.favorite,
            encrypted_data: row.encrypted_data,
            encryption_iv: row.encryption_iv,
            encryption_algorithm: row.encryption_algorithm,
            version: row.version,
            encryption_version: row.encryption_version,
            encrypted_by_user_id: row.encrypted_by_user_id,
            last_modified_by: row.last_modified_by,
            created_at: format_timestamp(row.created_at),
            updated_at: format_timestamp(row.updated_at),
            deleted_at: row.deleted_at.map(format_timestamp),
        }
    }
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct VaultAttachmentResponse {
    pub id: String,
    pub item_id: String,
    pub vault_id: String,
    /// The Vault the file was uploaded in. Its content stays encrypted for that Vault.
    pub blob_vault_id: String,
    pub storage_key: String,
    pub encrypted_attachment_key: String,
    pub attachment_key_iv: String,
    pub attachment_key_algorithm: String,
    pub envelope_version: i32,
    pub encrypted_name: String,
    pub encrypted_content_type: String,
    pub encryption_iv: String,
    pub encrypted_content_type_iv: String,
    pub encryption_algorithm: String,
    pub file_size: i32,
    pub uploaded_by: String,
    pub created_at: String,
}

impl From<DbBootstrapAttachmentRow> for VaultAttachmentResponse {
    fn from(row: DbBootstrapAttachmentRow) -> Self {
        Self {
            id: row.id,
            item_id: row.item_id,
            vault_id: row.vault_id,
            blob_vault_id: row.blob_vault_id,
            storage_key: row.storage_key,
            encrypted_attachment_key: row.encrypted_attachment_key,
            attachment_key_iv: row.attachment_key_iv,
            attachment_key_algorithm: row.attachment_key_algorithm,
            envelope_version: row.envelope_version,
            encrypted_name: row.encrypted_name,
            encrypted_content_type: row.encrypted_content_type,
            encryption_iv: row.encryption_iv,
            encrypted_content_type_iv: row.encrypted_content_type_iv,
            encryption_algorithm: row.encryption_algorithm,
            file_size: row.file_size,
            uploaded_by: row.uploaded_by,
            created_at: format_timestamp(row.created_at),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct VaultMemberResponse {
    pub user_id: String,
    pub name: String,
    pub email: String,
    pub role: VaultRole,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AttachmentDownloadResponse {
    pub attachment_id: String,
    pub item_id: String,
    pub vault_id: String,
    pub blob_vault_id: String,
    pub storage_key: String,
    pub envelope_version: i32,
    pub uploaded_by: String,
    pub download_url: String,
    pub encrypted_name: String,
    pub encrypted_content_type: String,
    pub encryption_iv: String,
    pub encrypted_content_type_iv: String,
    pub encryption_algorithm: String,
    pub file_size: i32,
}
