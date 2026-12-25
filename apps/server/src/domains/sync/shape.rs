//! Canonical field lists for the sync surface.

/// The vault a bootstrapped item belongs to, as bootstrap inlines it.
macro_rules! bootstrap_vault_summary_shape {
    ($emit:ident $args:tt, member = $member:ty) => {
        $crate::shapes::$emit! { $args {
            id: String,
            name: String,
            vault_type: $crate::db::enums::VaultType,
            icon: Option<String>,
            image_url: Option<String>,
            short_form: Option<String>,
            color: Option<$crate::db::enums::VaultColor>,
            encrypted_vault_key: String,
            role: $crate::db::enums::VaultRole,
            @schema(minimum = 1)
            key_version: i32,
            // Somebody lost access since the last new key.
            key_rotation_due: bool,
            // Everybody who is in the Vault, the reader too.
            members: Vec<$member> = each,
            // Who lost access while others stayed. Only for owners and admins, empty for everybody else.
            former_members: Vec<$crate::domains::vaults::FormerVaultMember>,
        } }
    };
}

/// The position in the event log a client has consumed up to.
macro_rules! sync_cursor_shape {
    ($emit:ident $args:tt) => {
        $crate::shapes::$emit! { $args {
            id: String,
        } }
    };
}

/// One sync event. `timestamp` is epoch milliseconds, which exceeds an IEEE 754 safe integer, so
/// the transport spells it as a decimal string.
macro_rules! sync_event_shape {
    ($emit:ident $args:tt, timestamp = $timestamp:ty) => {
        $crate::shapes::$emit! { $args {
            id: String,
            #[serde(rename = "type")]
            event_type: $crate::db::enums::SyncEventType,
            entity_id: String,
            entity_type: $crate::db::enums::SyncEntityType,
            vault_id: Option<String>,
            version: i32,
            client_id: Option<String>,
            user_id: String,
            metadata: Option<::serde_json::Value>,
            timestamp: $timestamp = into,
        } }
    };
}

/// A bounded page of sync events. `requires_full_refresh` reports a cursor the server can no
/// longer resolve, which is the client's signal to bootstrap again. With `was_restored` it never had that
/// event, because it was restored from a backup, and the client may have what the server has lost. The
/// `cursor` is before the whole log then, which says what has ended since the restore.
macro_rules! sync_changes_shape {
    ($emit:ident $args:tt, event = $event:ty) => {
        $crate::shapes::$emit! { $args {
            @schema(max_items = 500)
            events: Vec<$event> = each,
            cursor: SyncCursorResponse = into,
            has_more: bool,
            requires_full_refresh: bool,
            was_restored: bool,
        } }
    };
}

pub(crate) use {
    bootstrap_vault_summary_shape, sync_changes_shape, sync_cursor_shape, sync_event_shape,
};
