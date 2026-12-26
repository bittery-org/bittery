//! Canonical field lists for the vault surface.

/// A bare acknowledgement. Endpoints that have nothing to return still return a body.
macro_rules! success_shape {
    ($emit:ident $args:tt) => {
        $crate::shapes::$emit! { $args {
            success: bool,
        } }
    };
}

/// One item of a bulk import, as the client supplies it.
macro_rules! bulk_import_item_shape {
    ($emit:ident $args:tt) => {
        $crate::shapes::$emit! { $args {
            item_id: String,
            category: $crate::db::enums::ItemCategory,
            favorite: Option<bool>,
            @schema(max_length = 1048576)
            encrypted_data: String,
            encryption_iv: String,
            encryption_algorithm: String,
        } }
    };
}

/// The id of a freshly registered attachment.
macro_rules! create_attachment_shape {
    ($emit:ident $args:tt) => {
        $crate::shapes::$emit! { $args {
            attachment_id: String,
        } }
    };
}

/// One vault member and the role they hold in it.
macro_rules! vault_member_shape {
    ($emit:ident $args:tt) => {
        $crate::shapes::$emit! { $args {
            user_id: String,
            name: String,
            email: String,
            role: $crate::db::enums::VaultRole,
        } }
    };
}

/// A presigned attachment download, with the metadata needed to decrypt what it returns.
macro_rules! attachment_download_shape {
    ($emit:ident $args:tt) => {
        $crate::shapes::$emit! { $args {
            attachment_id: String,
            item_id: String,
            vault_id: String,
            blob_vault_id: String,
            storage_key: String,
            envelope_version: i32,
            uploaded_by: String,
            download_url: String,
            encrypted_name: String,
            encrypted_content_type: String,
            encryption_iv: String,
            encrypted_content_type_iv: String,
            encryption_algorithm: String,
            file_size: i32,
        } }
    };
}

pub(crate) use {
    attachment_download_shape, bulk_import_item_shape, create_attachment_shape, success_shape,
    vault_member_shape,
};
